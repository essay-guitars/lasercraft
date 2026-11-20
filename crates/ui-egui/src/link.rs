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

struct Job {
    streamer: grbl::Streamer,
}

pub struct Link {
    port: Option<Port>,
    job: Option<Job>,
    pub ports: Vec<String>,
    pub chosen: String,
    pub baud: f64,
    pub status: Option<grbl::Status>,
    pub jog_step: f64,
    pub jog_feed: f64,
    /// The Send button was pressed once; a second, explicit confirmation starts the laser job.
    pub armed: bool,
    pub message: String,
    pub failed: bool,
    /// The last line the machine sent, shown so the user can see that it answers.
    pub last_line: String,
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
            jog_step: 10.0,
            jog_feed: 1500.0,
            armed: false,
            message: String::new(),
            failed: false,
            last_line: String::new(),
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

    fn write(&self, bytes: &[u8]) {
        if let Some(port) = &self.port {
            port.write(bytes);
        }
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
    /// `frame` is the artwork outline, used for `Kind::Frame`.
    pub fn start(&mut self, kind: Kind, gcode: &str, frame: Option<([f64; 2], [f64; 2])>) {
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
                self.job = Some(Job { streamer });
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
                    self.say(true, reason);
                    return;
                }
            }
        }
        self.pump();
        let now = ctx.input(|i| i.time);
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
        let Some(s) = self.status else {
            self.shown = None;
            return None;
        };
        let target = [s.x, s.y];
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
        match &reply {
            grbl::Reply::Status(s) => {
                if self.status.is_none() {
                    self.say(false, "connected".to_owned());
                }
                self.status = Some(*s);
            }
            grbl::Reply::Welcome(text) => self.say(false, text.clone()),
            grbl::Reply::Error(code) if self.job.is_none() => {
                self.say(true, format!("error:{code}"));
            }
            grbl::Reply::Alarm(code) if self.job.is_none() => {
                self.say(true, format!("ALARM:{code}"));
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
                let byte = job.streamer.abort();
                self.job = None;
                self.write(&[byte]);
                self.say(true, format!("line {line}: {message}"));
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
