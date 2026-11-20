//! L3: the GRBL serial protocol, without any I/O. The caller moves bytes between this crate and a
//! serial port (native or WebSerial); everything here is a pure function of what was sent and received,
//! so it is tested against a simulated machine.
//!
//! Machine responses are never trusted: every parsed number is checked for being finite, and a
//! reply that does not parse is kept as text, not guessed at.

use std::collections::VecDeque;

/// GRBL's receive buffer is 128 bytes; one is kept free.
pub const RX_BUFFER: usize = 127;
/// GRBL refuses longer lines (80 characters including the end of line).
pub const MAX_LINE: usize = 79;

/// Real-time commands: GRBL acts on these bytes at once, outside the line buffer.
pub const FEED_HOLD: u8 = b'!';
pub const CYCLE_START: u8 = b'~';
pub const STATUS_QUERY: u8 = b'?';
/// Ctrl-X: soft reset. It stops motion and switches the laser off.
pub const SOFT_RESET: u8 = 0x18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Run,
    Hold,
    Jog,
    Alarm,
    Door,
    Check,
    Home,
    Sleep,
}

/// A status report: `<Idle|MPos:0.000,0.000,0.000|FS:0,0>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub state: State,
    /// Machine (`MPos`) or work (`WPos`) position, whichever the machine reports.
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub feed: f64,
    pub spindle: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Ok,
    Error(u8),
    Alarm(u8),
    Status(Status),
    /// `Grbl 1.1h ['$' for help]`, sent after a reset.
    Welcome(String),
    /// Anything else, kept as text (`[MSG:...]`, `$` settings, ...).
    Other(String),
}

pub fn parse_reply(line: &str) -> Reply {
    let line = line.trim();
    if line == "ok" {
        return Reply::Ok;
    }
    if let Some(code) = line.strip_prefix("error:") {
        if let Ok(n) = code.trim().parse() {
            return Reply::Error(n);
        }
    }
    if let Some(code) = line.strip_prefix("ALARM:") {
        if let Ok(n) = code.trim().parse() {
            return Reply::Alarm(n);
        }
    }
    if line.starts_with("Grbl ") {
        return Reply::Welcome(line.to_owned());
    }
    if let Some(status) = line
        .strip_prefix('<')
        .and_then(|l| l.strip_suffix('>'))
        .and_then(parse_status)
    {
        return Reply::Status(status);
    }
    Reply::Other(line.to_owned())
}

fn parse_status(body: &str) -> Option<Status> {
    let mut fields = body.split('|');
    let state = match fields.next()?.split(':').next()? {
        "Idle" => State::Idle,
        "Run" => State::Run,
        "Hold" => State::Hold,
        "Jog" => State::Jog,
        "Alarm" => State::Alarm,
        "Door" => State::Door,
        "Check" => State::Check,
        "Home" => State::Home,
        "Sleep" => State::Sleep,
        _ => return None,
    };
    let mut status = Status {
        state,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        feed: 0.0,
        spindle: 0.0,
    };
    for field in fields {
        let Some((key, value)) = field.split_once(':') else {
            continue;
        };
        // Fields like `Pn:XYZ` or `A:S` are text and ignored; the ones read here must be numbers.
        if !matches!(key, "MPos" | "WPos" | "FS" | "F") {
            continue;
        }
        let numbers: Vec<f64> = value
            .split(',')
            .map(|v| v.trim().parse::<f64>().ok().filter(|n| n.is_finite()))
            .collect::<Option<_>>()?;
        match (key, numbers.as_slice()) {
            ("MPos" | "WPos", [x, y, z, ..]) => (status.x, status.y, status.z) = (*x, *y, *z),
            ("FS", [f, s, ..]) => (status.feed, status.spindle) = (*f, *s),
            ("F", [f]) => status.feed = *f,
            _ => {}
        }
    }
    Some(status)
}

#[derive(Clone, Debug, PartialEq)]
pub enum StreamError {
    /// Line `n` (counting from 1) is longer than GRBL accepts.
    LineTooLong(usize),
    /// Line `n` is not plain ASCII.
    NotAscii(usize),
}

impl std::fmt::Display for StreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LineTooLong(n) => write!(f, "line {n} is longer than {MAX_LINE} characters"),
            Self::NotAscii(n) => write!(f, "line {n} contains a character that is not ASCII"),
        }
    }
}

impl std::error::Error for StreamError {}

#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    /// More lines to send or acknowledgements to wait for.
    Running,
    Paused,
    Finished,
    /// The machine refused a line or raised an alarm. Nothing more is sent.
    Failed {
        /// Line (counting from 1) the machine complained about; 0 for an alarm.
        line: usize,
        message: String,
    },
}

/// Sends a program line by line, counting characters so the machine's buffer never overflows.
/// Call `poll_send` for the bytes to write, `on_reply` for every line received.
#[derive(Debug)]
pub struct Streamer {
    lines: Vec<String>,
    next: usize,
    /// Length (with line end) of every line sent and not yet acknowledged.
    in_flight: VecDeque<usize>,
    acked: usize,
    paused: bool,
    failure: Option<(usize, String)>,
}

impl Streamer {
    /// Strips comments and blank lines and checks what GRBL would refuse anyway.
    pub fn new(gcode: &str) -> Result<Self, StreamError> {
        let mut lines = Vec::new();
        for (n, raw) in gcode.lines().enumerate() {
            let line = strip_comments(raw);
            if line.is_empty() {
                continue;
            }
            if !line.is_ascii() {
                return Err(StreamError::NotAscii(n + 1));
            }
            if line.len() > MAX_LINE {
                return Err(StreamError::LineTooLong(n + 1));
            }
            lines.push(line);
        }
        Ok(Self {
            lines,
            next: 0,
            in_flight: VecDeque::new(),
            acked: 0,
            paused: false,
            failure: None,
        })
    }

    pub fn total(&self) -> usize {
        self.lines.len()
    }

    /// Lines the machine has acknowledged.
    pub fn done(&self) -> usize {
        self.acked
    }

    /// Lines to write now, each ending in `\n`, as many as the buffer holds.
    pub fn poll_send(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        if self.paused || self.failure.is_some() {
            return out;
        }
        let mut used: usize = self.in_flight.iter().sum();
        while let Some(line) = self.lines.get(self.next) {
            let size = line.len() + 1;
            if used + size > RX_BUFFER {
                break;
            }
            used += size;
            self.in_flight.push_back(size);
            out.push(format!("{line}\n"));
            self.next += 1;
        }
        out
    }

    pub fn on_reply(&mut self, reply: &Reply) {
        match reply {
            Reply::Ok => {
                if self.in_flight.pop_front().is_some() {
                    self.acked += 1;
                }
            }
            Reply::Error(code) => {
                if self.in_flight.pop_front().is_some() {
                    self.acked += 1;
                    self.fail(self.acked, format!("error:{code}"));
                }
            }
            Reply::Alarm(code) => self.fail(0, format!("ALARM:{code}")),
            _ => {}
        }
    }

    fn fail(&mut self, line: usize, message: String) {
        if self.failure.is_none() {
            self.failure = Some((line, message));
        }
    }

    /// The byte to send for a feed hold; no new lines go out until `resume`.
    pub fn pause(&mut self) -> u8 {
        self.paused = true;
        FEED_HOLD
    }

    pub fn resume(&mut self) -> u8 {
        self.paused = false;
        CYCLE_START
    }

    /// Stop for good: the byte to send is a soft reset, which also switches the laser off.
    pub fn abort(&mut self) -> u8 {
        self.fail(0, "stopped".to_owned());
        self.in_flight.clear();
        SOFT_RESET
    }

    pub fn progress(&self) -> Progress {
        if let Some((line, message)) = &self.failure {
            Progress::Failed {
                line: *line,
                message: message.clone(),
            }
        } else if self.acked == self.lines.len() {
            Progress::Finished
        } else if self.paused {
            Progress::Paused
        } else {
            Progress::Running
        }
    }
}

fn strip_comments(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut depth = 0u32;
    for c in line.chars() {
        match c {
            ';' if depth == 0 => break,
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.trim().to_owned()
}

/// The same program with the laser kept off: `M3`/`M4` and every `S` word are dropped, so the machine
/// makes exactly the same moves and burns nothing. For checking position and fit.
pub fn dry_run(gcode: &str) -> String {
    let mut out = String::new();
    for line in gcode.lines() {
        let kept: Vec<&str> = line
            .split_whitespace()
            .filter(|w| !matches!(*w, "M3" | "M4") && !is_s_word(w))
            .collect();
        if !kept.is_empty() {
            out.push_str(&kept.join(" "));
            out.push('\n');
        }
    }
    out
}

fn is_s_word(word: &str) -> bool {
    word.strip_prefix('S')
        .is_some_and(|n| !n.is_empty() && n.parse::<f64>().is_ok())
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    NotFinite,
    /// Feed must be positive and at most 100000 mm/min.
    BadFeed(f64),
    /// A jog longer than 1000 mm in one command.
    TooFar(f64),
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFinite => write!(f, "a value is not a finite number"),
            Self::BadFeed(v) => write!(f, "feed {v} mm/min is out of range"),
            Self::TooFar(v) => write!(f, "{v} mm in one step is too far"),
        }
    }
}

impl std::error::Error for CommandError {}

/// A relative jog, `$J=`. GRBL runs it through its own safety checks (soft limits) and cancels it
/// on a jog-cancel (`0x85`), so it never needs a reset.
pub fn jog(dx: f64, dy: f64, feed_mm_min: f64) -> Result<String, CommandError> {
    if !(dx.is_finite() && dy.is_finite() && feed_mm_min.is_finite()) {
        return Err(CommandError::NotFinite);
    }
    if feed_mm_min <= 0.0 || feed_mm_min > 100_000.0 {
        return Err(CommandError::BadFeed(feed_mm_min));
    }
    let far = dx.abs().max(dy.abs());
    if far > 1000.0 {
        return Err(CommandError::TooFar(far));
    }
    Ok(format!("$J=G21G91X{dx:.3}Y{dy:.3}F{feed_mm_min:.0}"))
}

/// The jog-cancel real-time byte.
pub const JOG_CANCEL: u8 = 0x85;

/// Traces the rectangle with the laser off, and returns to its start.
pub fn frame(min: [f64; 2], max: [f64; 2], feed_mm_min: f64) -> Result<Vec<String>, CommandError> {
    if !min.iter().chain(&max).all(|v| v.is_finite()) || !feed_mm_min.is_finite() {
        return Err(CommandError::NotFinite);
    }
    if feed_mm_min <= 0.0 || feed_mm_min > 100_000.0 {
        return Err(CommandError::BadFeed(feed_mm_min));
    }
    let [x0, y0] = min;
    let [x1, y1] = max;
    Ok(vec![
        "G21 G90 M5".to_owned(),
        format!("G0 X{x0:.3} Y{y0:.3}"),
        format!("G1 X{x1:.3} Y{y0:.3} F{feed_mm_min:.0}"),
        format!("G1 X{x1:.3} Y{y1:.3}"),
        format!("G1 X{x0:.3} Y{y1:.3}"),
        format!("G1 X{x0:.3} Y{y0:.3}"),
        "M5".to_owned(),
    ])
}

#[cfg(test)]
mod tests {
    #[test]
    fn fluidnc_status_with_text_fields_still_parses() {
        let reply = parse_reply("<Idle|MPos:1.000,2.000,0.000|FS:0,0|Pn:XYZ|A:S|Ov:100,100,100>");
        assert!(
            matches!(reply, Reply::Status(s) if s.state == State::Idle && s.x == 1.0 && s.y == 2.0)
        );
    }

    use super::*;

    /// A stand-in for the machine: a 128-byte receive buffer that is emptied one line per step.
    struct Sim {
        buffer: VecDeque<String>,
        used: usize,
        peak: usize,
        executed: Vec<String>,
        fail_at: Option<usize>,
    }

    impl Sim {
        fn new() -> Self {
            Self {
                buffer: VecDeque::new(),
                used: 0,
                peak: 0,
                executed: Vec::new(),
                fail_at: None,
            }
        }

        fn receive(&mut self, line: String) {
            self.used += line.len();
            self.peak = self.peak.max(self.used);
            self.buffer.push_back(line);
        }

        fn step(&mut self) -> Option<Reply> {
            let line = self.buffer.pop_front()?;
            self.used -= line.len();
            self.executed.push(line.trim().to_owned());
            if self.fail_at == Some(self.executed.len()) {
                Some(Reply::Error(20))
            } else {
                Some(Reply::Ok)
            }
        }
    }

    fn program(n: usize) -> String {
        (0..n)
            .map(|i| format!("G1 X{i}.123 Y{}.456 F600\n", i * 2))
            .collect()
    }

    fn run(streamer: &mut Streamer, sim: &mut Sim) {
        for _ in 0..100_000 {
            for line in streamer.poll_send() {
                sim.receive(line);
            }
            match sim.step() {
                Some(reply) => streamer.on_reply(&reply),
                None => break,
            }
        }
    }

    #[test]
    fn a_long_program_never_overflows_the_machine_buffer() {
        let mut s = Streamer::new(&program(2000)).unwrap_or_else(|_| unreachable_streamer());
        let mut sim = Sim::new();
        run(&mut s, &mut sim);
        assert_eq!(s.progress(), Progress::Finished);
        assert_eq!(sim.executed.len(), 2000);
        assert!(sim.peak <= RX_BUFFER + 1, "{}", sim.peak);
        assert!(sim.peak > 60, "the buffer is actually used: {}", sim.peak);
    }

    fn unreachable_streamer() -> Streamer {
        Streamer {
            lines: Vec::new(),
            next: 0,
            in_flight: VecDeque::new(),
            acked: 0,
            paused: false,
            failure: Some((0, "test setup".into())),
        }
    }

    #[test]
    fn an_error_stops_everything_after_it() {
        let mut s = Streamer::new(&program(50)).unwrap_or_else(|_| unreachable_streamer());
        let mut sim = Sim::new();
        sim.fail_at = Some(3);
        run(&mut s, &mut sim);
        assert!(matches!(
            s.progress(),
            Progress::Failed { line: 3, ref message } if message == "error:20"
        ));
        // Lines already in the machine's buffer still run, but nothing new is sent after the error.
        assert!(sim.executed.len() < 50);
        assert!(s.poll_send().is_empty());
    }

    #[test]
    fn an_alarm_stops_the_stream() {
        let mut s = Streamer::new(&program(10)).unwrap_or_else(|_| unreachable_streamer());
        let _ = s.poll_send();
        s.on_reply(&Reply::Alarm(1));
        assert!(matches!(s.progress(), Progress::Failed { line: 0, .. }));
        assert!(s.poll_send().is_empty());
    }

    #[test]
    fn pausing_holds_back_new_lines_and_resuming_continues() {
        let mut s = Streamer::new(&program(100)).unwrap_or_else(|_| unreachable_streamer());
        let mut sim = Sim::new();
        for line in s.poll_send() {
            sim.receive(line);
        }
        assert_eq!(s.pause(), FEED_HOLD);
        assert_eq!(s.progress(), Progress::Paused);
        if let Some(reply) = sim.step() {
            s.on_reply(&reply);
        }
        assert!(s.poll_send().is_empty());
        assert_eq!(s.resume(), CYCLE_START);
        let more = s.poll_send();
        assert!(!more.is_empty());
        for line in more {
            sim.receive(line);
        }
        run(&mut s, &mut sim);
        assert_eq!(s.progress(), Progress::Finished);
    }

    #[test]
    fn abort_is_a_soft_reset_and_final() {
        let mut s = Streamer::new(&program(10)).unwrap_or_else(|_| unreachable_streamer());
        let _ = s.poll_send();
        assert_eq!(s.abort(), SOFT_RESET);
        assert!(s.poll_send().is_empty());
        assert!(matches!(s.progress(), Progress::Failed { .. }));
    }

    #[test]
    fn comments_and_blank_lines_are_not_sent_and_bad_lines_are_refused_up_front() {
        let s = Streamer::new("; hello\nG0 X1 (move) Y2\n\n  \nM5\n");
        assert_eq!(s.map(|s| s.total()), Ok(2));
        let long = format!("G1 {}", "X1 ".repeat(40));
        assert_eq!(
            Streamer::new(&long).map(|_| ()),
            Err(StreamError::LineTooLong(1))
        );
        assert_eq!(
            Streamer::new("G1 X1\nM5 ä").map(|_| ()),
            Err(StreamError::NotAscii(2))
        );
    }

    #[test]
    fn replies_parse_and_junk_stays_text() {
        assert_eq!(parse_reply("ok\r"), Reply::Ok);
        assert_eq!(parse_reply("error:9"), Reply::Error(9));
        assert_eq!(parse_reply("ALARM:2"), Reply::Alarm(2));
        assert!(matches!(
            parse_reply("Grbl 1.1h ['$' for help]"),
            Reply::Welcome(_)
        ));
        assert_eq!(
            parse_reply("<Hold:0|MPos:1.500,-2.000,0.000|FS:600,255>"),
            Reply::Status(Status {
                state: State::Hold,
                x: 1.5,
                y: -2.0,
                z: 0.0,
                feed: 600.0,
                spindle: 255.0
            })
        );
        for junk in [
            "<Idle|MPos:NaN,0,0>",
            "<Wobble|MPos:0,0,0>",
            "error:x",
            "[MSG:Reset]",
            "",
        ] {
            assert!(matches!(parse_reply(junk), Reply::Other(_)), "{junk}");
        }
    }

    #[test]
    fn a_dry_run_keeps_every_move_and_drops_all_power() {
        let code = "G21 G90 M5\nM4 S800\nG1 X10 Y0 F600\nG1 X10 Y10 S400\nM5\n";
        assert_eq!(
            dry_run(code),
            "G21 G90 M5\nG1 X10 Y0 F600\nG1 X10 Y10\nM5\n"
        );
    }

    #[test]
    fn jog_and_frame_are_validated() {
        assert_eq!(
            jog(5.0, -2.5, 1000.0),
            Ok("$J=G21G91X5.000Y-2.500F1000".to_owned())
        );
        assert_eq!(jog(f64::NAN, 0.0, 100.0), Err(CommandError::NotFinite));
        assert_eq!(jog(1.0, 0.0, 0.0), Err(CommandError::BadFeed(0.0)));
        assert_eq!(jog(5000.0, 0.0, 100.0), Err(CommandError::TooFar(5000.0)));
        let f = frame([0.0, 0.0], [10.0, 20.0], 3000.0).unwrap_or_default();
        assert_eq!(f.len(), 7);
        assert!(f
            .iter()
            .all(|l| !l.contains('S') && !l.contains("M3") && !l.contains("M4")));
        assert_eq!(f.last().map(String::as_str), Some("M5"));
        assert!(frame([0.0, f64::INFINITY], [1.0, 1.0], 100.0).is_err());
    }
}
