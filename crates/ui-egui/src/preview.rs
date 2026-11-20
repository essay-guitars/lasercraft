//! The live preview of the operation being set up: its toolpath is computed off the UI thread
//! (inline on the web, which has no threads) shortly after the last change.

use crate::program::Draft;
use doc::{Document, Operation};
use std::sync::mpsc::{channel, Receiver};
use toolpath::Move;

/// Wait this long after the last change before computing, so dragging a field does not queue work.
const SETTLE_SECONDS: f64 = 0.25;

type Job = (u64, Result<Vec<Move>, String>);

#[derive(Default)]
pub struct Preview {
    pub on: bool,
    /// The computed moves of the current draft.
    pub moves: Vec<Move>,
    pub error: Option<String>,
    key: Option<(Operation, u64)>,
    changed_at: f64,
    dirty: bool,
    generation: u64,
    rx: Option<Receiver<Job>>,
}

impl Preview {
    /// True while a result is outstanding.
    pub fn busy(&self) -> bool {
        self.dirty || self.rx.is_some()
    }

    fn clear(&mut self) {
        self.moves.clear();
        self.error = None;
        self.key = None;
        self.dirty = false;
        self.rx = None;
    }

    /// Follow the draft: restart the computation when it, or the document, changed.
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        draft: Option<&Draft>,
        document: &Document,
        revision: u64,
    ) {
        let Some(draft) = draft.filter(|_| self.on) else {
            self.clear();
            return;
        };
        let now = ctx.input(|i| i.time);
        let key = (draft.op.clone(), revision);
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key);
            self.changed_at = now;
            self.dirty = true;
            self.generation += 1;
            self.rx = None;
        }
        if self.dirty {
            if now - self.changed_at < SETTLE_SECONDS {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
                return;
            }
            self.dirty = false;
            self.rx = Some(start(self.generation, draft.op.clone(), document.clone()));
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok((generation, result)) if generation == self.generation => {
                    self.rx = None;
                    match result {
                        Ok(moves) => {
                            self.moves = moves;
                            self.error = None;
                        }
                        Err(e) => {
                            self.moves.clear();
                            self.error = Some(e);
                        }
                    }
                }
                Ok(_) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.rx = None,
            }
        }
    }
}

fn compute(op: &Operation, document: &Document) -> Result<Vec<Move>, String> {
    io::operation_toolpath(op, document).map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn start(generation: u64, op: Operation, document: Document) -> Receiver<Job> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send((generation, compute(&op, &document)));
    });
    rx
}

#[cfg(target_arch = "wasm32")]
fn start(generation: u64, op: Operation, document: Document) -> Receiver<Job> {
    let (tx, rx) = channel();
    let _ = tx.send((generation, compute(&op, &document)));
    rx
}
