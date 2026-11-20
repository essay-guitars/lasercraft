//! The user's own operation presets: saved parameter sets that a tool's dialog can load. A preset
//! is a template; it is not part of any document.

use doc::Operation;

pub struct Entry {
    pub name: String,
    pub op: Operation,
}

#[derive(Default)]
pub struct Library {
    pub entries: Vec<Entry>,
    /// The presets changed since the host last took them.
    changed: bool,
}

impl Library {
    /// Keep `op` under `name`, replacing the preset that already has that name. What the operation
    /// was set up for (its shapes) is not part of a preset.
    pub fn save_as(&mut self, name: &str, op: &Operation) {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return;
        }
        let op = Operation {
            items: Vec::new(),
            ..op.clone()
        };
        match self.entries.iter_mut().find(|e| e.name == name) {
            Some(e) => e.op = op,
            None => self.entries.push(Entry { name, op }),
        }
        self.changed = true;
    }

    pub fn delete(&mut self, index: usize) {
        if index < self.entries.len() {
            self.entries.remove(index);
            self.changed = true;
        }
    }

    /// The presets as files, once after every change.
    pub fn take_changed(&mut self) -> Option<Vec<String>> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        Some(
            self.entries
                .iter()
                .filter_map(|e| {
                    project::preset_to_string(&project::Preset {
                        name: e.name.clone(),
                        operations: vec![e.op.clone()],
                    })
                    .ok()
                })
                .collect(),
        )
    }

    /// Add the presets the host stored; files that do not read are skipped.
    pub fn load(&mut self, texts: &[String]) {
        for text in texts {
            if let Ok(p) = project::preset_from_str(text) {
                if let Some(op) = p.operations.into_iter().next() {
                    self.entries.push(Entry { name: p.name, op });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_saved_replaced_reloaded_and_deleted() {
        let mut lib = Library::default();
        let op = Operation {
            power_percent: 42.0,
            items: vec![3],
            ..Operation::default()
        };
        lib.save_as(" mine ", &op);
        lib.save_as(
            "mine",
            &Operation {
                power_percent: 50.0,
                ..op.clone()
            },
        );
        lib.save_as("  ", &op);
        assert_eq!(lib.entries.len(), 1);
        assert_eq!(lib.entries[0].op.power_percent, 50.0);
        assert!(lib.entries[0].op.items.is_empty());

        let saved = lib.take_changed().unwrap_or_default();
        assert_eq!(saved.len(), 1);
        assert!(lib.take_changed().is_none());
        let mut fresh = Library::default();
        fresh.load(&saved);
        assert_eq!(fresh.entries[0].name, "mine");
        assert_eq!(fresh.entries[0].op.power_percent, 50.0);

        lib.delete(0);
        assert!(lib.entries.is_empty());
    }
}
