//! The Program workspace: the tools that add laser operations, the dialog that sets their
//! parameters, and the list of the operations the job will run.

use crate::library::Library;
use crate::state::{ids_arg, State};
use doc::{Dither, Operation, OperationKind};
use theme::Tokens;
use ui_kit as kit;
use ui_text::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Draw,
    Fill,
    Cut,
    Raster,
}

impl Tool {
    pub const ALL: [Self; 4] = [Self::Draw, Self::Fill, Self::Cut, Self::Raster];

    pub fn title(self) -> &'static str {
        match self {
            Self::Draw => t("tool.draw"),
            Self::Fill => t("tool.fill"),
            Self::Cut => t("tool.cut"),
            Self::Raster => t("tool.raster"),
        }
    }

    fn icon(self) -> kit::Icon {
        match self {
            Self::Draw => kit::Icon::Draw,
            Self::Fill => kit::Icon::Fill,
            Self::Cut => kit::Icon::Cut,
            Self::Raster => kit::Icon::Raster,
        }
    }

    /// The parameters a new operation of this tool starts with.
    pub fn operation(self) -> Operation {
        let (kind, power, feed, passes) = match self {
            Self::Draw => (OperationKind::Cut, 15.0, 1500.0, 1),
            Self::Fill => (OperationKind::Fill, 30.0, 3000.0, 1),
            Self::Cut => (OperationKind::Cut, 100.0, 200.0, 3),
            Self::Raster => (OperationKind::Raster, 30.0, 3000.0, 1),
        };
        let overscan_mm = if kind == OperationKind::Raster {
            5.0
        } else {
            0.0
        };
        Operation {
            kind,
            power_percent: power,
            feed_mm_min: feed,
            passes,
            // Room for the head to reach speed before the first pixel of a line.
            overscan_mm,
            name: self.title().to_owned(),
            ..Operation::default()
        }
    }

    fn of(op: &Operation) -> Self {
        if op.kind == OperationKind::Fill {
            Self::Fill
        } else if op.kind == OperationKind::Raster {
            Self::Raster
        } else if op.name == Self::Draw.title() {
            Self::Draw
        } else {
            Self::Cut
        }
    }
}

/// An operation being set up: a new one, or an existing one (`edit`) being changed.
#[derive(Clone, Debug)]
pub struct Draft {
    pub tool: Tool,
    pub edit: Option<usize>,
    pub op: Operation,
    /// The name being typed while a save asks for one; `None` when it does not.
    pub preset_name: Option<String>,
    /// The colour as typed; the operation takes it once it reads as `#rrggbb`.
    pub colour_text: String,
}

impl State {
    pub fn open_tool(&mut self, tool: Tool) {
        let op = Operation {
            colour: self.session.document.next_operation_colour(),
            ..tool.operation()
        };
        self.draft = Some(Draft {
            tool,
            edit: None,
            colour_text: doc::hex_colour(op.colour),
            op,
            preset_name: None,
        });
    }

    pub fn edit_operation(&mut self, index: usize) {
        let Some(op) = self.session.document.operations.get(index) else {
            return;
        };
        let op = op.clone();
        self.selected = op.items.clone();
        self.draft = Some(Draft {
            tool: Tool::of(&op),
            edit: Some(index),
            colour_text: doc::hex_colour(op.colour),
            op,
            preset_name: None,
        });
    }

    /// Turn the draft into an operation of the document (or change the one it edits).
    fn commit_draft(&mut self) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        let op = &draft.op;
        let index = match draft.edit {
            Some(i) => i,
            None => {
                let line = format!("{} {} {}", op.power_percent, op.feed_mm_min, op.passes);
                let added = if op.kind == OperationKind::Raster {
                    self.run("op.raster", Some(&format!("{line} {}", op.spacing_mm)))
                } else if op.kind == OperationKind::Fill {
                    self.run(
                        "op.fill",
                        Some(&format!("{line} {} {}", op.spacing_mm, op.angle_deg)),
                    )
                } else {
                    self.run("op.cut", Some(&line))
                };
                if added.is_none() {
                    self.draft = Some(draft);
                    return;
                }
                self.session.document.operations.len() - 1
            }
        };
        let mut sets = vec![
            ("power", op.power_percent.to_string()),
            ("feed", op.feed_mm_min.to_string()),
            ("passes", op.passes.to_string()),
            ("items", ids_arg(&op.items)),
            ("name", op.name.clone()),
            ("colour", doc::hex_colour(op.colour)),
            (
                "preset",
                if op.preset.is_empty() {
                    "-".to_owned()
                } else {
                    op.preset.clone()
                },
            ),
        ];
        if op.kind == OperationKind::Fill {
            sets.push(("spacing", op.spacing_mm.to_string()));
            sets.push(("angle", op.angle_deg.to_string()));
            sets.push((
                "direction",
                if op.bidirectional {
                    "bidirectional"
                } else {
                    "unidirectional"
                }
                .to_owned(),
            ));
        }
        if op.kind == OperationKind::Raster {
            sets.push(("spacing", op.spacing_mm.to_string()));
            sets.push(("overscan", op.overscan_mm.to_string()));
            sets.push(("contrast", op.contrast.to_string()));
            sets.push(("brightness", op.brightness.to_string()));
            sets.push((
                "dither",
                match op.dither {
                    Dither::Threshold(level) => format!("threshold {level}"),
                    Dither::FloydSteinberg => "floyd".to_owned(),
                    Dither::Grayscale => "grayscale".to_owned(),
                },
            ));
        }
        for (field, value) in sets {
            let value = if value.is_empty() {
                "-".to_owned()
            } else {
                value
            };
            if self
                .run("op.set", Some(&format!("{index} {field} {value}")))
                .is_none()
            {
                break;
            }
        }
        self.op_row = Some(index);
    }
}

/// What an operation is called in lists: its name, or its tool's when it has none.
pub fn op_name(op: &Operation) -> String {
    if op.name.is_empty() {
        Tool::of(op).title().to_owned()
    } else {
        op.name.clone()
    }
}

/// The ribbon card beside the workspace switcher; a click on a tool opens the operation dialog.
pub fn ribbon(ctx: &egui::Context, bounds: egui::Rect, state: &mut State, tokens: &Tokens) {
    let tools: Vec<(kit::Icon, &str)> = Tool::ALL
        .iter()
        .map(|tool| (tool.icon(), tool.title()))
        .collect();
    let active = state
        .draft
        .as_ref()
        .and_then(|d| Tool::ALL.iter().position(|tool| *tool == d.tool));
    kit::ribbon_card(ctx, bounds, tokens, |ui| {
        ui.horizontal(|ui| {
            if let Some(n) = kit::ribbon_section(ui, t("program.create"), &tools, active, tokens) {
                state.open_tool(Tool::ALL[n]);
            }
            kit::ribbon_separator(ui, tokens);
        });
    });
}

/// The parameters of the operation being set up. Cancel drops the draft, OK applies it.
pub fn dialog(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    // The shapes of the operation follow what is selected while the dialog is open.
    let raster = state.draft.as_ref().is_some_and(|d| d.tool == Tool::Raster);
    let document = &state.session.document;
    let ids: Vec<u32> = state
        .selected
        .iter()
        .copied()
        .filter(|id| {
            if raster {
                document.image(*id).is_some()
            } else {
                document.item(*id).is_some()
            }
        })
        .collect();
    let library = &mut state.library;
    let Some(draft) = state.draft.as_mut() else {
        return;
    };
    draft.op.items = ids;
    let title = draft.tool.title();
    let count = draft.op.items.len();
    let shown = if count == 0 {
        t("op.select").to_owned()
    } else {
        format!(
            "{count} {}",
            if raster {
                t("op.images")
            } else {
                t("op.shapes")
            }
        )
    };
    let verdict = kit::card_dialog(
        ui,
        title,
        count > 0,
        (t("dialog.cancel"), t("dialog.apply")),
        tokens,
        |ui| {
            presets(ui, draft, library, tokens);
            ui.separator();
            kit::value_field(ui, t("op.select"), &shown, count == 0, tokens);
            if kit::colour_in(ui, t("op.colour"), &mut draft.colour_text) {
                if let Some(c) = doc::parse_hex_colour(&draft.colour_text) {
                    draft.op.colour = c;
                }
            }
            let op = &mut draft.op;
            kit::number_in(
                ui,
                t("op.power"),
                &mut op.power_percent,
                1.0,
                1.0..=100.0,
                " %",
            );
            kit::number_in(
                ui,
                t("op.speed"),
                &mut op.feed_mm_min,
                10.0,
                1.0..=3000.0,
                " mm/min",
            );
            let mut passes = f64::from(op.passes);
            if kit::number_in(ui, t("op.passes"), &mut passes, 0.2, 1.0..=100.0, "") {
                op.passes = passes.round() as u32;
            }
            if op.kind == OperationKind::Raster {
                kit::number_in(
                    ui,
                    t("op.spacing"),
                    &mut op.spacing_mm,
                    0.01,
                    0.01..=10.0,
                    " mm",
                );
                let mut mode = match op.dither {
                    Dither::Threshold(_) => 0,
                    Dither::FloydSteinberg => 1,
                    Dither::Grayscale => 2,
                };
                let options = [
                    t("op.dither.threshold"),
                    t("op.dither.floyd"),
                    t("op.dither.grayscale"),
                ];
                if kit::choice(ui, t("op.dither"), &mut mode, &options) {
                    op.dither = match mode {
                        0 => Dither::Threshold(128),
                        1 => Dither::FloydSteinberg,
                        _ => Dither::Grayscale,
                    };
                }
                if let Dither::Threshold(level) = &mut op.dither {
                    let mut value = f64::from(*level);
                    if kit::number_in(ui, t("op.level"), &mut value, 1.0, 0.0..=255.0, "") {
                        *level = value.round() as u8;
                    }
                }
                if !matches!(op.dither, Dither::Threshold(_)) {
                    kit::number_in(
                        ui,
                        t("op.contrast"),
                        &mut op.contrast,
                        1.0,
                        -100.0..=100.0,
                        " %",
                    );
                    kit::number_in(
                        ui,
                        t("op.brightness"),
                        &mut op.brightness,
                        1.0,
                        -100.0..=100.0,
                        " %",
                    );
                }
                kit::number_in(
                    ui,
                    t("op.overscan"),
                    &mut op.overscan_mm,
                    0.5,
                    0.0..=50.0,
                    " mm",
                );
            }
            if op.kind == OperationKind::Fill {
                kit::number_in(
                    ui,
                    t("op.spacing"),
                    &mut op.spacing_mm,
                    0.01,
                    0.01..=10.0,
                    " mm",
                );
                kit::number_in(
                    ui,
                    t("op.angle"),
                    &mut op.angle_deg,
                    1.0,
                    -360.0..=360.0,
                    "°",
                );
                let mut pattern = usize::from(op.bidirectional);
                let options = [t("op.pattern.lines"), t("op.pattern.zigzag")];
                if kit::choice(ui, t("op.pattern"), &mut pattern, &options) {
                    op.bidirectional = pattern == 1;
                }
            }
        },
    );
    match verdict {
        kit::Verdict::Ok => state.commit_draft(),
        kit::Verdict::Cancel => state.draft = None,
        kit::Verdict::Open => {}
    }
}

/// The operations of the job in the order they run, the Operations panel's content. A double
/// click changes one; the buttons in the footer move or delete the chosen one.
pub fn operations(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let rows: Vec<(String, String, String, [u8; 3])> = state
        .session
        .document
        .operations
        .iter()
        .map(|op| {
            let name = op_name(op);
            let preset = if op.preset.is_empty() {
                t("preset.default").to_owned()
            } else {
                op.preset.clone()
            };
            let params = format!(
                "{} % · {} mm/min · {}×",
                op.power_percent, op.feed_mm_min, op.passes
            );
            (name, preset, params, op.colour)
        })
        .collect();
    if rows.is_empty() {
        ui.weak(t("op.empty"));
    }
    operation_rows(ui, state, &rows, tokens);
}

/// The Operations panel's footer: move the chosen operation up or down, or delete it.
pub fn operations_footer(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let count = state.session.document.operations.len();
    let row = state.op_row.filter(|r| *r < count);
    ui.horizontal(|ui| {
        let up = row.is_some_and(|r| r > 0);
        if kit::icon_button(ui, kit::Icon::ChevronUp, up, t("op.up"), tokens).clicked() {
            if let Some(r) = row {
                state.run("op.move", Some(&format!("{r} up")));
                state.op_row = Some(r - 1);
            }
        }
        let down = row.is_some_and(|r| r + 1 < count);
        if kit::icon_button(ui, kit::Icon::ChevronDown, down, t("op.down"), tokens).clicked() {
            if let Some(r) = row {
                state.run("op.move", Some(&format!("{r} down")));
                state.op_row = Some(r + 1);
            }
        }
        let gone = row.is_some();
        if kit::icon_button(ui, kit::Icon::Close, gone, t("op.delete"), tokens).clicked() {
            if let Some(r) = row {
                state.run("op.remove", Some(&r.to_string()));
                state.op_row = None;
            }
        }
    });
}

/// The rows of the operations list; a click chooses one, a double click opens it.
fn operation_rows(
    ui: &mut egui::Ui,
    state: &mut State,
    rows: &[(String, String, String, [u8; 3])],
    tokens: &Tokens,
) {
    for (i, (name, detail, params, colour)) in rows.iter().enumerate() {
        let on = state.op_row == Some(i);
        let hit = kit::tree_row(ui, on, tokens, |ui| {
            kit::op_swatch(ui, *colour);
            ui.label(kit::tree_label(name, on, tokens));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(detail)
                        .color(tokens.text_weak)
                        .size(12.0),
                );
            });
        });
        hit.clone().on_hover_text(params);
        if hit.double_clicked() {
            state.op_row = Some(i);
            state.edit_operation(i);
        } else if hit.clicked() {
            state.op_row = Some(i);
        }
    }
}

/// The saved presets that belong to `tool`, as indices into the library.
fn presets_of(library: &Library, tool: Tool) -> Vec<usize> {
    (0..library.entries.len())
        .filter(|i| Tool::of(&library.entries[*i].op) == tool)
        .collect()
}

/// The preset row of the dialog: a choice (the tool's defaults or a saved set) with Load, Save and
/// Delete. Save asks for the name.
fn presets(ui: &mut egui::Ui, draft: &mut Draft, library: &mut Library, tokens: &Tokens) {
    let mine = presets_of(library, draft.tool);
    let mut names = vec![t("preset.default")];
    names.extend(mine.iter().map(|i| library.entries[*i].name.as_str()));
    let mut shown = mine
        .iter()
        .position(|i| library.entries[*i].name == draft.op.preset)
        .map_or(0, |n| n + 1);
    let picked = kit::choice(ui, t("preset.title"), &mut shown, &names);
    let saved = shown.checked_sub(1).and_then(|n| mine.get(n)).copied();
    if picked {
        let (source, preset) = match saved {
            Some(i) => (
                library.entries[i].op.clone(),
                library.entries[i].name.clone(),
            ),
            None => (draft.tool.operation(), String::new()),
        };
        draft.op = Operation {
            items: std::mem::take(&mut draft.op.items),
            layer: draft.op.layer,
            name: draft.op.name.clone(),
            colour: draft.op.colour,
            preset,
            ..source
        };
    }
    let size = egui::vec2(((ui.available_width() - 8.0) / 2.0).max(60.0), 28.0);
    if let Some(name) = &mut draft.preset_name {
        kit::text_in(ui, t("preset.name"), name);
        let ready = !name.trim().is_empty();
        let mut done = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            done = kit::button(ui, t("preset.save"), ready, size, tokens).clicked();
            cancel = kit::button(ui, t("dialog.cancel"), true, size, tokens).clicked();
        });
        if done {
            let name = name.trim().to_owned();
            library.save_as(
                &name,
                &Operation {
                    name: draft.tool.title().to_owned(),
                    ..draft.op.clone()
                },
            );
            draft.op.preset = name;
        }
        if done || cancel {
            draft.preset_name = None;
        }
        return;
    }
    ui.horizontal(|ui| {
        if kit::button(ui, t("preset.save"), true, size, tokens).clicked() {
            draft.preset_name =
                Some(saved.map_or(String::new(), |i| library.entries[i].name.clone()));
        }
        if kit::button(ui, t("preset.delete"), saved.is_some(), size, tokens).clicked() {
            if let Some(i) = saved {
                library.delete(i);
                draft.op.preset.clear();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raster_operation_takes_its_images_and_parameters() {
        let mut s = State::default();
        s.open("p.pgm", b"P2 2 1 255 0 255");
        let id = s.session.document.images[0].id;
        s.open_tool(Tool::Raster);
        if let Some(d) = s.draft.as_mut() {
            d.op.items = vec![id];
            d.op.dither = Dither::Grayscale;
            d.op.overscan_mm = 2.0;
        }
        s.commit_draft();
        let ops = &s.session.document.operations;
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].kind, OperationKind::Raster);
        assert_eq!(ops[0].items, vec![id]);
        assert_eq!(ops[0].dither, Dither::Grayscale);
        assert!((ops[0].overscan_mm - 2.0).abs() < 1e-9);
        assert_eq!(Tool::of(&ops[0]), Tool::Raster);
    }
}
