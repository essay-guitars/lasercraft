//! The connection to a GRBL machine: the open port, its last status and the job being streamed.
//! Nothing here starts a job by itself; every job begins with a call from a button the user pressed.

use serial::{Event, Port};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The real program: the laser fires.
    Send,
    /// The program without laser on and power words.
    DryRun,
    /// The outline of the artwork, laser off.
    Frame,
}

/// Who wrote a terminal line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Sent to the machine.
    Sent,
    /// Received from the machine.
    Received,
    /// An error or alarm, from the machine or the link.
    Error,
}

/// The most lines the terminal keeps.
const LOG_MAX: usize = 400;

struct Job {
    streamer: grbl::Streamer,
    kind: Kind,
    /// The estimated run time of the program, when there is one.
    estimate: Option<f64>,
    /// For every operation: the program line (from 0) where it begins, and its name.
    ops: Vec<(usize, String)>,
    /// Seconds the job has been running, pauses left out.
    elapsed: f64,
    /// App time of the last update, to measure `elapsed`.
    last: Option<f64>,
}

pub struct Link {
    port: Option<Port>,
    job: Option<Job>,
    pub ports: Vec<String>,
    pub chosen: String,
    pub baud: f64,
    pub status: Option<grbl::Status>,
    /// The last work coordinate offset the machine reported (work = machine - offset).
    wco: [f64; 3],
    pub jog_step: f64,
    pub jog_feed: f64,
    /// The Send button was pressed once; a second, explicit confirmation starts the laser job.
    pub armed: bool,
    pub message: String,
    pub failed: bool,
    /// The last line the machine sent, shown so the user can see that it answers.
    pub last_line: String,
    /// What went over the wire, newest last; status reports are left out.
    pub log: std::collections::VecDeque<(Dir, String)>,
    /// The command being typed in the terminal.
    pub command: String,
    last_query: f64,
    /// Where the laser cursor is drawn: the reported position, eased between status reports.
    shown: Option<[f64; 2]>,
    /// A browser port is being chosen and opened.
    opening: Option<std::sync::mpsc::Receiver<Result<Port, String>>>,
}

impl Default for Link {
    fn default() -> Self {
        let ports = serial::list_ports();
        Self {
            chosen: ports.first().cloned().unwrap_or_default(),
            ports,
            port: None,
            job: None,
            baud: 115_200.0,
            status: None,
            wco: [0.0; 3],
            jog_step: 10.0,
            jog_feed: 1500.0,
            armed: false,
            message: String::new(),
            failed: false,
            last_line: String::new(),
            log: std::collections::VecDeque::new(),
            command: String::new(),
            last_query: 0.0,
            shown: None,
            opening: None,
        }
    }
}

impl Link {
    pub fn connected(&self) -> bool {
        self.port.is_some()
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Lines acknowledged and total of the running job.
    pub fn progress(&self) -> Option<(usize, usize)> {
        self.job
            .as_ref()
            .map(|j| (j.streamer.done(), j.streamer.total()))
    }

    /// The operation the machine works on: its number (from 1), how many there are, its name.
    pub fn operation(&self) -> Option<(usize, usize, &str)> {
        let job = self.job.as_ref().filter(|j| j.kind != Kind::Frame)?;
        let line = job.streamer.source_line()?;
        let at = job
            .ops
            .iter()
            .rposition(|(start, _)| *start <= line)
            .unwrap_or(0);
        let (_, name) = job.ops.get(at)?;
        Some((at + 1, job.ops.len(), name.as_str()))
    }

    /// Time left of the running program: its estimate minus the time it has run, pauses left
    /// out. `None` for a frame, without an estimate or without a job.
    pub fn remaining(&self) -> Option<f64> {
        let job = self.job.as_ref().filter(|j| j.kind != Kind::Frame)?;
        job.estimate.map(|e| (e - job.elapsed).max(0.0))
    }

    pub fn paused(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(|j| j.streamer.progress() == grbl::Progress::Paused)
    }

    /// Jogs and new jobs only start while the machine is idle.
    pub fn idle(&self) -> bool {
        self.connected()
            && !self.busy()
            && self
                .status
                .is_some_and(|s| matches!(s.state, grbl::State::Idle | grbl::State::Jog))
    }

    pub fn refresh(&mut self) {
        self.ports = serial::list_ports();
        if !self.ports.contains(&self.chosen) {
            self.chosen = self.ports.first().cloned().unwrap_or_default();
        }
    }

    pub fn connect(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        let baud = self.baud.clamp(1200.0, 1_000_000.0) as u32;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let wake = ctx.clone();
            let result = serial::open(&self.chosen, baud, move || wake.request_repaint());
            self.opened(result);
            // The status polling runs inside frames, so make sure one follows.
            ctx.request_repaint();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            self.opening = Some(rx);
            serial::open_picker(
                baud,
                move || ctx.request_repaint(),
                move |result| {
                    let _ = tx.send(result);
                },
            );
        }
    }

    fn opened(&mut self, result: Result<Port, String>) {
        match result {
            Ok(port) => {
                self.port = Some(port);
                self.status = None;
                self.wco = [0.0; 3];
                self.last_line.clear();
                self.say(false, "connected, waiting for the machine".to_owned());
            }
            Err(e) => self.say(true, e),
        }
    }

    pub fn disconnect(&mut self) {
        self.stop();
        self.port = None;
        self.status = None;
        self.armed = false;
    }

    fn say(&mut self, failed: bool, message: String) {
        self.failed = failed;
        self.message = message;
    }

    fn write(&mut self, bytes: &[u8]) {
        let Some(port) = &self.port else {
            return;
        };
        port.write(bytes);
        let shown = match bytes {
            [grbl::STATUS_QUERY] => return,
            [grbl::SOFT_RESET] => "[reset]".to_owned(),
            [grbl::FEED_HOLD] => "[hold]".to_owned(),
            [grbl::CYCLE_START] => "[resume]".to_owned(),
            [grbl::JOG_CANCEL] => "[jog cancel]".to_owned(),
            _ => String::from_utf8_lossy(bytes).trim_end().to_owned(),
        };
        self.note(Dir::Sent, shown);
    }

    /// One line into the terminal log, the oldest dropped beyond [`LOG_MAX`].
    fn note(&mut self, dir: Dir, text: String) {
        if self.log.len() >= LOG_MAX {
            self.log.pop_front();
        }
        self.log.push_back((dir, text.chars().take(200).collect()));
    }

    /// Sends one line typed by the user, as it is. Only between jobs: a job's line count must not
    /// be disturbed. Refused when it is not a single printable ASCII line GRBL would take.
    pub fn send_line(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        if !self.connected() {
            return self.say(true, "not connected".to_owned());
        }
        if self.busy() {
            return self.say(true, "a job is running".to_owned());
        }
        if !line.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
            return self.say(true, "only plain ASCII can be sent".to_owned());
        }
        if line.len() > grbl::MAX_LINE {
            return self.say(true, format!("longer than {} characters", grbl::MAX_LINE));
        }
        self.write(format!("{line}\n").as_bytes());
    }

    /// Homing moves the machine to its limit switches, so it only runs on a press of its button.
    pub fn home(&mut self) {
        self.simple("$H");
    }

    /// Clears an alarm (`$X`) after the user has checked why it was raised.
    pub fn unlock(&mut self) {
        self.simple("$X");
    }

    fn simple(&mut self, line: &str) {
        if self.connected() && !self.busy() {
            self.write(format!("{line}\n").as_bytes());
        }
    }

    /// The laser position in work coordinates, the frame G-code and the canvas use.
    pub fn position(&self) -> Option<[f64; 2]> {
        self.status.map(|s| {
            let [x, y, _] = s.work(self.wco);
            [x, y]
        })
    }

    /// The work origin's distance from the machine origin; zero until the user sets an origin.
    pub fn offset(&self) -> [f64; 2] {
        [self.wco[0], self.wco[1]]
    }

    /// The laser's current position becomes `at` in work coordinates: the artwork point `at`
    /// will be burnt where the laser stands now. Only while idle, on a press of its button.
    pub fn set_origin(&mut self, at: [f64; 2]) {
        if !self.idle() {
            return;
        }
        match grbl::set_origin(at[0], at[1]) {
            Ok(line) => {
                self.write(format!("{line}\n").as_bytes());
                self.say(false, "origin set at the laser position".to_owned());
            }
            Err(e) => self.say(true, e.to_string()),
        }
    }

    /// Travels with the laser off to `at` in work coordinates (the user origin, for one), as a
    /// jog, so Stop cancels it. Only while idle, on a press of its button.
    pub fn go_to(&mut self, at: [f64; 2]) {
        if !self.idle() {
            return;
        }
        match grbl::jog_to(at[0], at[1], self.jog_feed) {
            Ok(line) => self.write(format!("{line}\n").as_bytes()),
            Err(e) => self.say(true, e.to_string()),
        }
    }

    /// Work and machine coordinates agree again.
    pub fn clear_origin(&mut self) {
        if self.connected() && !self.busy() {
            self.write(format!("{}\n", grbl::CLEAR_ORIGIN).as_bytes());
            self.say(false, "origin reset to the machine origin".to_owned());
        }
    }

    pub fn jog(&mut self, dx: f64, dy: f64) {
        if !self.idle() {
            return;
        }
        match grbl::jog(dx, dy, self.jog_feed) {
            Ok(line) => self.write(format!("{line}\n").as_bytes()),
            Err(e) => self.say(true, e.to_string()),
        }
    }

    /// Stop everything: a soft reset halts motion and switches the laser off.
    pub fn stop(&mut self) {
        self.armed = false;
        if let Some(mut job) = self.job.take() {
            self.write(&[job.streamer.abort()]);
            self.say(false, "stopped".to_owned());
        } else if self.connected() {
            self.write(&[grbl::JOG_CANCEL]);
        }
    }

    pub fn hold(&mut self) {
        if let Some(job) = &mut self.job {
            let byte = if job.streamer.progress() == grbl::Progress::Paused {
                job.streamer.resume()
            } else {
                job.streamer.pause()
            };
            self.write(&[byte]);
        }
    }

    /// The program for `kind` is streamed from now on. `gcode` is what the user sees on screen;
    /// `frame` is the artwork outline, used for `Kind::Frame`; `estimate` the program's run time;
    /// `ops` the first line and name of every operation in `gcode`.
    pub fn start(
        &mut self,
        kind: Kind,
        gcode: &str,
        frame: Option<([f64; 2], [f64; 2])>,
        estimate: Option<f64>,
        ops: Vec<(usize, String)>,
    ) {
        self.armed = false;
        if !self.idle() {
            return self.say(true, "machine is not idle".to_owned());
        }
        let program = match kind {
            Kind::Send => Ok(gcode.to_owned()),
            Kind::DryRun => Ok(grbl::dry_run(gcode)),
            Kind::Frame => match frame {
                Some((min, max)) => grbl::frame(min, max, self.jog_feed.max(1.0))
                    .map(|lines| lines.join("\n"))
                    .map_err(|e| e.to_string()),
                None => Err("nothing to frame".to_owned()),
            },
        };
        match program.and_then(|p| grbl::Streamer::new(&p).map_err(|e| e.to_string())) {
            Ok(streamer) => {
                self.job = Some(Job {
                    streamer,
                    kind,
                    estimate: estimate.filter(|e| e.is_finite() && *e >= 0.0),
                    ops,
                    elapsed: 0.0,
                    last: None,
                });
                self.say(false, String::new());
            }
            Err(e) => self.say(true, e),
        }
    }

    /// Once per frame: read what arrived, feed the streamer, write what it releases, ask for status.
    pub fn update(&mut self, ctx: &egui::Context) {
        if let Some(result) = self.opening.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.opening = None;
            self.opened(result);
        }
        let Some(port) = &self.port else {
            return;
        };
        let events = port.poll();
        for event in events {
            match event {
                Event::Line(line) => self.on_line(&line),
                Event::Closed(reason) => {
                    self.job = None;
                    self.port = None;
                    self.status = None;
                    self.note(Dir::Error, format!("connection closed: {reason}"));
                    self.say(true, reason);
                    return;
                }
            }
        }
        self.pump();
        let now = ctx.input(|i| i.time);
        if let Some(job) = &mut self.job {
            let running = job.streamer.progress() == grbl::Progress::Running;
            if let (true, Some(last)) = (running, job.last) {
                job.elapsed += (now - last).clamp(0.0, 1.0);
            }
            job.last = Some(now);
        }
        let period = if self.moving() { 0.1 } else { 0.25 };
        if now - self.last_query >= period {
            self.last_query = now;
            self.write(&[grbl::STATUS_QUERY]);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis((period * 1000.0) as u64));
    }

    /// The machine is running a job or a jog, so its position changes quickly.
    fn moving(&self) -> bool {
        self.job.is_some()
            || self
                .status
                .is_some_and(|s| matches!(s.state, grbl::State::Run | grbl::State::Jog))
    }

    /// The laser cursor position (machine frame, mm), eased towards the last reported position.
    /// `None` while there is no status. Asks for repaints while it is still gliding.
    pub fn cursor(&mut self, ctx: &egui::Context, dt: f64) -> Option<[f64; 2]> {
        let Some(target) = self.position() else {
            self.shown = None;
            return None;
        };
        let shown = self.shown.get_or_insert(target);
        let k = 1.0 - (-dt * 18.0).exp();
        let (dx, dy) = (target[0] - shown[0], target[1] - shown[1]);
        if dx.hypot(dy) > 0.01 {
            shown[0] += dx * k;
            shown[1] += dy * k;
            ctx.request_repaint();
        } else {
            *shown = target;
        }
        Some(*shown)
    }

    fn on_line(&mut self, line: &str) {
        // A reset makes the chip print boot noise before its first real line; drop the noise.
        let line = match line.rfind('<') {
            Some(at) if line.ends_with('>') => &line[at..],
            _ => line,
        };
        let reply = grbl::parse_reply(line);
        let readable = line
            .chars()
            .all(|c| !c.is_control() && c != char::REPLACEMENT_CHARACTER);
        if readable && !matches!(reply, grbl::Reply::Status(_)) {
            self.last_line = line.chars().take(120).collect();
        }
        // During a job every line is answered by an `ok`; those would drown the rest.
        let quiet = matches!(reply, grbl::Reply::Ok) && self.job.is_some();
        match &reply {
            grbl::Reply::Status(_) => {}
            _ if quiet => {}
            grbl::Reply::Error(_) | grbl::Reply::Alarm(_) => {
                self.note(Dir::Error, grbl::explain(line));
            }
            _ if readable => self.note(Dir::Received, line.to_owned()),
            _ => self.note(Dir::Received, format!("[{} unreadable bytes]", line.len())),
        }
        match &reply {
            grbl::Reply::Status(s) => {
                if self.status.is_none() {
                    self.say(false, "connected".to_owned());
                }
                if let Some(wco) = s.wco {
                    self.wco = wco;
                }
                self.status = Some(*s);
            }
            grbl::Reply::Welcome(text) => self.say(false, text.clone()),
            grbl::Reply::Error(code) if self.job.is_none() => {
                self.say(true, grbl::explain(&format!("error:{code}")));
            }
            grbl::Reply::Alarm(code) => {
                // An alarm is news even during a job: the job fails on it below.
                self.say(true, grbl::explain(&format!("ALARM:{code}")));
            }
            _ => {}
        }
        if let Some(job) = &mut self.job {
            job.streamer.on_reply(&reply);
        }
    }

    fn pump(&mut self) {
        let Some(job) = &mut self.job else {
            return;
        };
        match job.streamer.progress() {
            grbl::Progress::Finished => {
                self.job = None;
                self.say(false, "job sent".to_owned());
            }
            grbl::Progress::Failed { line, message } => {
                let sent = job.streamer.line(line).map(str::to_owned);
                let byte = job.streamer.abort();
                self.job = None;
                self.write(&[byte]);
                let why = grbl::explain(&message);
                let text = match sent {
                    Some(code) => format!("line {line} `{code}`: {why}"),
                    None => why,
                };
                self.note(Dir::Error, format!("job stopped: {text}"));
                self.say(true, text);
            }
            grbl::Progress::Paused => {}
            grbl::Progress::Running => {
                let lines = job.streamer.poll_send();
                for line in lines {
                    self.write(line.as_bytes());
                }
            }
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offline() -> Link {
        Link {
            port: None,
            job: None,
            ports: Vec::new(),
            chosen: String::new(),
            baud: 115_200.0,
            status: None,
            wco: [0.0; 3],
            jog_step: 1.0,
            jog_feed: 100.0,
            armed: false,
            message: String::new(),
            failed: false,
            last_line: String::new(),
            log: std::collections::VecDeque::new(),
            command: String::new(),
            last_query: 0.0,
            shown: None,
            opening: None,
        }
    }

    #[test]
    fn the_terminal_log_explains_errors_skips_status_and_stays_bounded() {
        let mut link = offline();
        link.on_line("<Idle|MPos:0.000,0.000,0.000|FS:0,0>");
        link.on_line("ok");
        link.on_line("error:20");
        link.on_line("ALARM:2");
        let log: Vec<_> = link.log.iter().cloned().collect();
        assert_eq!(log.len(), 3, "{log:?}");
        assert_eq!(log[0], (Dir::Received, "ok".to_owned()));
        assert_eq!(log[1].0, Dir::Error);
        assert!(log[1].1.contains("unsupported"), "{log:?}");
        assert!(link.failed && link.message.contains("soft limit"));
        for _ in 0..LOG_MAX * 2 {
            link.on_line("[MSG:hello]");
        }
        assert_eq!(link.log.len(), LOG_MAX);
    }

    #[test]
    fn typed_lines_are_refused_while_offline_or_malformed() {
        let mut link = offline();
        link.send_line("   ");
        assert!(link.log.is_empty() && !link.failed);
        link.send_line("$$");
        assert!(link.failed && link.log.is_empty());
    }
}
