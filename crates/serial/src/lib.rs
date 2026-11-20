//! L4: the serial port. A background thread owns the port; the caller writes bytes and polls for
//! received lines, so no UI thread ever blocks on the device. In the browser this crate has no
//! ports yet (WebSerial is a separate transport), so the same code compiles everywhere.

use std::sync::mpsc::Receiver;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{channel, Sender};

/// Longest line kept; the rest of an overlong line is dropped, so a device cannot flood memory.
pub const MAX_LINE: usize = 4096;

#[derive(Debug, PartialEq)]
pub enum Event {
    Line(String),
    /// The port went away or failed; nothing more will arrive.
    Closed(String),
}

#[cfg(not(target_arch = "wasm32"))]
enum Command {
    Write(Vec<u8>),
    Close,
}

pub struct Port {
    #[cfg(not(target_arch = "wasm32"))]
    commands: Sender<Command>,
    #[cfg(target_arch = "wasm32")]
    web: web::Handles,
    events: Receiver<Event>,
}

/// The browser asks the user which port to use, so there is no list to choose from.
pub const BROWSER: bool = cfg!(target_arch = "wasm32");

impl Port {
    pub fn write(&self, bytes: &[u8]) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.commands.send(Command::Write(bytes.to_vec()));
        #[cfg(target_arch = "wasm32")]
        self.web.write(bytes);
    }

    /// Everything received since the last call.
    pub fn poll(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.commands.send(Command::Close);
        #[cfg(target_arch = "wasm32")]
        self.web.close();
    }
}

/// Splits received bytes into lines. Lines longer than `MAX_LINE` are dropped.
#[derive(Default)]
pub struct LineSplitter {
    line: Vec<u8>,
    overflow: bool,
}

impl LineSplitter {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for &b in bytes {
            match b {
                b'\n' => {
                    if !self.overflow && !self.line.is_empty() {
                        out.push(String::from_utf8_lossy(&self.line).into_owned());
                    }
                    self.line.clear();
                    self.overflow = false;
                }
                b'\r' => {}
                _ if self.line.len() >= MAX_LINE => self.overflow = true,
                _ => self.line.push(b),
            }
        }
        out
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn list_ports() -> Vec<String> {
    serialport::available_ports()
        .map(|ports| {
            ports
                .into_iter()
                .map(|p| p.port_name)
                // macOS lists each port as `tty.` and `cu.`; `cu.` is the right one.
                .filter(|n| !n.contains("/tty."))
                .collect()
        })
        .unwrap_or_default()
}

/// Open `name` at `baud`. `wake` runs after every event, so a UI can repaint.
#[cfg(not(target_arch = "wasm32"))]
pub fn open(name: &str, baud: u32, wake: impl Fn() + Send + 'static) -> Result<Port, String> {
    use std::io::{Read, Write};
    use std::sync::mpsc::TryRecvError;
    use std::time::Duration;

    let mut port = serialport::new(name, baud)
        .timeout(Duration::from_millis(20))
        .open()
        .map_err(|e| format!("{name}: {e}"))?;
    let (commands, command_rx) = channel::<Command>();
    let (event_tx, events) = channel();
    std::thread::spawn(move || {
        let mut splitter = LineSplitter::default();
        let mut buf = [0u8; 512];
        let closed = |message: String| {
            let _ = event_tx.send(Event::Closed(message));
            wake();
        };
        loop {
            loop {
                match command_rx.try_recv() {
                    Ok(Command::Write(bytes)) => {
                        if let Err(e) = port.write_all(&bytes).and_then(|()| port.flush()) {
                            return closed(e.to_string());
                        }
                    }
                    Ok(Command::Close) | Err(TryRecvError::Disconnected) => return,
                    Err(TryRecvError::Empty) => break,
                }
            }
            match port.read(&mut buf) {
                Ok(n) => {
                    for line in splitter.push(&buf[..n]) {
                        let _ = event_tx.send(Event::Line(line));
                        wake();
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => return closed(e.to_string()),
            }
        }
    });
    Ok(Port { commands, events })
}

#[cfg(target_arch = "wasm32")]
pub fn list_ports() -> Vec<String> {
    Vec::new()
}

#[cfg(target_arch = "wasm32")]
pub use web::open_picker;

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{Event, LineSplitter, Port};
    use std::sync::mpsc::channel;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::{spawn_local, JsFuture};
    use web_sys::{
        ReadableStreamDefaultReader, SerialOptions, SerialPort, WritableStreamDefaultWriter,
    };

    pub struct Handles {
        port: SerialPort,
        reader: ReadableStreamDefaultReader,
        writer: WritableStreamDefaultWriter,
    }

    impl Handles {
        pub fn write(&self, bytes: &[u8]) {
            let chunk = js_sys::Uint8Array::from(bytes);
            let promise = self.writer.write_with_chunk(&chunk);
            spawn_local(async move {
                let _ = JsFuture::from(promise).await;
            });
        }

        pub fn close(&self) {
            let (port, reader, writer) =
                (self.port.clone(), self.reader.clone(), self.writer.clone());
            spawn_local(async move {
                let _ = JsFuture::from(reader.cancel()).await;
                reader.release_lock();
                let _ = JsFuture::from(writer.close()).await;
                let _ = JsFuture::from(port.close()).await;
            });
        }
    }

    fn message(e: JsValue) -> String {
        e.as_string()
            .or_else(|| {
                js_sys::Reflect::get(&e, &"message".into())
                    .ok()
                    .and_then(|m| m.as_string())
            })
            .unwrap_or_else(|| "serial error".to_owned())
    }

    /// Ask the user for a port (call from a click) and open it; `done` gets the result.
    pub fn open_picker(
        baud: u32,
        wake: impl Fn() + 'static,
        done: impl FnOnce(Result<Port, String>) + 'static,
    ) {
        spawn_local(async move { done(open(baud, wake).await) });
    }

    async fn open(baud: u32, wake: impl Fn() + 'static) -> Result<Port, String> {
        let navigator = web_sys::window().ok_or("no window")?.navigator();
        if !js_sys::Reflect::has(&navigator, &"serial".into()).unwrap_or(false) {
            return Err("this browser has no WebSerial (use Chrome or Edge)".to_owned());
        }
        let port: SerialPort = JsFuture::from(navigator.serial().request_port())
            .await
            .map_err(message)?
            .unchecked_into();
        JsFuture::from(port.open(&SerialOptions::new(baud)))
            .await
            .map_err(message)?;
        let writer = port.writable().get_writer().map_err(message)?;
        let reader: ReadableStreamDefaultReader = port.readable().get_reader().unchecked_into();
        let (tx, events) = channel();
        let read = reader.clone();
        spawn_local(async move {
            let mut splitter = LineSplitter::default();
            let reason = loop {
                let chunk = match JsFuture::from(read.read()).await {
                    Ok(chunk) => chunk,
                    Err(e) => break message(e),
                };
                let finished = js_sys::Reflect::get(&chunk, &"done".into())
                    .ok()
                    .and_then(|d| d.as_bool())
                    .unwrap_or(true);
                if finished {
                    break "closed".to_owned();
                }
                if let Ok(value) = js_sys::Reflect::get(&chunk, &"value".into()) {
                    let bytes = js_sys::Uint8Array::new(&value).to_vec();
                    for line in splitter.push(&bytes) {
                        let _ = tx.send(Event::Line(line));
                    }
                    wake();
                }
            };
            let _ = tx.send(Event::Closed(reason));
            wake();
        });
        Ok(Port {
            web: Handles {
                port,
                reader,
                writer,
            },
            events,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_become_lines_across_chunks_and_line_ends() {
        let mut s = LineSplitter::default();
        assert_eq!(s.push(b"ok\r\nerr"), vec!["ok"]);
        assert_eq!(s.push(b"or:9\r\n\r\n<Idle>\n"), vec!["error:9", "<Idle>"]);
    }

    #[test]
    fn an_endless_line_is_dropped_not_stored() {
        let mut s = LineSplitter::default();
        assert!(s.push(&vec![b'x'; MAX_LINE * 3]).is_empty());
        assert!(s.line.len() <= MAX_LINE);
        assert_eq!(s.push(b"\nok\n"), vec!["ok"]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_missing_port_is_an_error() {
        assert!(open("/dev/does-not-exist", 115_200, || {}).is_err());
    }
}
