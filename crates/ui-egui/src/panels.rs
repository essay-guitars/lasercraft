use crate::state::{ids_arg, State};
use theme::Tokens;
use ui_kit as kit;
use ui_text::t;

/// What the toolbar asks the app to do beyond a document command.
pub enum Action {
    New,
    SetDark(bool),
    ToggleLanguage,
    Open,
    SaveProject,
    SaveProjectAs,
    ExportGcode,
    ExportGcodeHere,
    OpenRecent(std::path::PathBuf),
    ClearRecent,
}

/// "Open recent": the projects opened or saved last, by name, with the path as a tip.
fn recent_menu(ui: &mut egui::Ui, recent: &[std::path::PathBuf]) -> Option<Action> {
    let mut action = None;
    ui.menu_button(t("file.recent"), |ui| {
        if recent.is_empty() {
            ui.weak(t("file.recent_none"));
            return;
        }
        for path in recent {
            let name = path
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let tip = path.display().to_string();
            if ui.button(name).on_hover_text(tip).clicked() {
                action = Some(Action::OpenRecent(path.clone()));
                ui.close();
            }
        }
        ui.separator();
        if ui.button(t("file.recent_clear")).clicked() {
            action = Some(Action::ClearRecent);
            ui.close();
        }
    });
    action
}

pub fn toolbar(
    ui: &mut egui::Ui,
    state: &mut State,
    recent: &[std::path::PathBuf],
    tokens: &Tokens,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal(|ui| {
        kit::brand(ui, 22.0);
        ui.strong(t("app.title"));
        ui.separator();
        kit::bar_menu(ui, t("menu.file"), tokens, |ui| {
            for (key, a) in [
                ("file.new", Action::New),
                ("file.open", Action::Open),
                ("file.save_project", Action::SaveProject),
                ("file.save_project_as", Action::SaveProjectAs),
                ("file.export_gcode", Action::ExportGcode),
                ("file.export_gcode_here", Action::ExportGcodeHere),
            ] {
                let open = matches!(a, Action::Open);
                if ui.button(t(key)).clicked() {
                    action = Some(a);
                    ui.close();
                }
                // The web has no paths to come back to.
                if open && !cfg!(target_arch = "wasm32") {
                    if let Some(a) = recent_menu(ui, recent) {
                        action = Some(a);
                    }
                }
            }
            ui.separator();
            if ui.button(t("doc.clear")).clicked() {
                state.run("doc.clear", None);
                ui.close();
            }
        });
        kit::bar_menu(ui, t("menu.view"), tokens, |ui| {
            for p in crate::layout::PanelId::ALL {
                let mut st = state.panels.get(p);
                if ui.checkbox(&mut st.open, p.title()).changed() {
                    state.panels.set(p, st);
                }
            }
        });
        if kit::icon_button(ui, kit::Icon::Save, true, t("file.save_project"), tokens).clicked() {
            action = Some(Action::SaveProject);
        }
        let (can_undo, can_redo) = (state.session.can_undo(), state.session.can_redo());
        if kit::icon_button(ui, kit::Icon::Undo, can_undo, t("edit.undo"), tokens).clicked() {
            state.run("edit.undo", None);
        }
        if kit::icon_button(ui, kit::Icon::Redo, can_redo, t("edit.redo"), tokens).clicked() {
            state.run("edit.redo", None);
        }
        ui.separator();
        let names = state.tab_names(t("doc.untitled"));
        let active = state.active_tab();
        let (mut switch, mut close) = (None, None);
        let spacing = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, name) in names.iter().enumerate() {
            // A line parts two neighbours that are both unselected.
            let divider = i > 0 && i != active && i - 1 != active;
            let tab = kit::doc_tab(ui, name, i == active, divider, t("tab.close"), tokens);
            if tab.close {
                close = Some(i);
            } else if tab.select {
                switch = Some(i);
            }
        }
        ui.spacing_mut().item_spacing.x = spacing;
        if kit::icon_button(ui, kit::Icon::Plus, true, t("file.new"), tokens).clicked() {
            action = Some(Action::New);
        }
        if let Some(i) = close {
            state.close_tab(i);
        } else if let Some(i) = switch {
            state.switch_to(i);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if state.dark {
                t("theme.light")
            } else {
                t("theme.dark")
            };
            if kit::bar_button(ui, label, tokens) {
                action = Some(Action::SetDark(!state.dark));
            }
            if kit::bar_button(ui, t("language.other"), tokens) {
                action = Some(Action::ToggleLanguage);
            }
            if kit::bar_button(ui, t("canvas.fit"), tokens) {
                state.fit_next_frame = true;
            }
        });
    });
    action
}

/// The document tree: the document, and its items below it. Selecting a node selects the item, and
/// the numeric details of the selection follow.
pub fn browser(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    // The tree shows its levels by indent alone, without the line egui draws beside each.
    ui.visuals_mut().indent_has_left_vline = false;
    let document = &state.session.document;
    let mut rows: Vec<Row> = document
        .items
        .iter()
        .map(|i| {
            let colour = document
                .palette
                .iter()
                .find(|e| e.layer == i.layer)
                .map(|e| e.colour.clone())
                .unwrap_or_default();
            Row {
                id: i.id,
                label: i.name.clone(),
                colour,
                group: i.group.clone(),
                source: i.source.clone(),
            }
        })
        .collect();
    rows.extend(document.images.iter().map(|i| Row {
        id: i.id,
        label: t("doc.image").to_owned(),
        colour: String::new(),
        group: Vec::new(),
        source: i.source.clone(),
    }));
    rows.sort_by_key(|r| r.id);
    if rows.is_empty() {
        ui.weak(t("doc.empty"));
        return;
    }
    // One root node per import, in the order they were made.
    let mut roots: Vec<(String, Vec<Row>)> = Vec::new();
    for row in rows {
        match roots.iter_mut().find(|(s, _)| *s == row.source) {
            Some((_, list)) => list.push(row),
            None => roots.push((row.source.clone(), vec![row])),
        }
    }
    let project = state.name.clone();
    let project = if project.is_empty() {
        t("doc.untitled").to_owned()
    } else {
        project
    };
    let all: Vec<u32> = roots
        .iter()
        .flat_map(|(_, list)| list.iter().map(|r| r.id))
        .collect();
    branch(
        ui,
        state,
        tokens,
        "project",
        &project,
        &all,
        true,
        |ui, state| {
            for (source, list) in &roots {
                let name = if source.is_empty() {
                    t("doc.imported")
                } else {
                    source
                };
                let ids: Vec<u32> = list.iter().map(|r| r.id).collect();
                let open = state.tree_fold == 0;
                branch(ui, state, tokens, source, name, &ids, open, |ui, state| {
                    tree(ui, state, tokens, list, 0)
                });
            }
        },
    );
}

/// A node of the tree that folds, selects all it holds and has an eye for all of it. Each fold
/// of the tree (see `State::tree_fold`) starts every node afresh, `open` or closed.
#[allow(clippy::too_many_arguments)]
fn branch(
    ui: &mut egui::Ui,
    state: &mut State,
    tokens: &Tokens,
    key: &str,
    label: &str,
    ids: &[u32],
    open: bool,
    body: impl FnOnce(&mut egui::Ui, &mut State),
) {
    let id = ui.make_persistent_id(("branch", key, state.tree_fold));
    let mut node =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open);
    let all = ids.iter().all(|i| state.selected.contains(i));
    let hidden = ids
        .iter()
        .all(|i| state.session.document.hidden.contains(i));
    let (mut toggled, mut eye) = (false, false);
    let hit = kit::tree_row(ui, all, tokens, |ui| {
        toggled = node.show_toggle_button(ui, kit::tree_chevron).clicked();
        ui.label(kit::tree_label(label, all, tokens));
        eye = kit::eye_toggle(ui, hidden, t("view.toggle"), tokens);
    });
    if eye {
        state.set_hidden(ids, !hidden);
    } else if hit.clicked() && !toggled {
        let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        state.select_many(ids, extend);
    }
    node.show_body_indented(&hit, ui, |ui| body(ui, state));
}

/// One line of the document tree.
struct Row {
    id: u32,
    label: String,
    colour: String,
    /// The SVG groups around it, outermost first.
    group: Vec<String>,
    /// The import it belongs to.
    source: String,
}

/// The rows below `depth` groups: consecutive rows in the same group share one node.
fn tree(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens, rows: &[Row], depth: usize) {
    let mut i = 0;
    while i < rows.len() {
        let row = &rows[i];
        let Some(group) = row.group.get(depth) else {
            let on = state.selected.contains(&row.id);
            let hidden = state.session.document.hidden.contains(&row.id);
            let mut eye = false;
            let hit = kit::tree_row(ui, on, tokens, |ui| {
                kit::swatch(ui, &row.colour);
                ui.label(kit::tree_label(&row.label, on, tokens));
                eye = kit::eye_toggle(ui, hidden, t("view.toggle"), tokens);
            });
            if eye {
                state.set_hidden(&[row.id], !hidden);
            } else if hit.clicked() {
                let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                state.select(row.id, extend);
            }
            i += 1;
            continue;
        };
        let end = rows[i..]
            .iter()
            .position(|r| r.group.get(depth) != Some(group))
            .map_or(rows.len(), |n| i + n);
        let key = format!("{}/{}", rows[i].id, rows[i].group[..=depth].join("/"));
        let ids: Vec<u32> = rows[i..end].iter().map(|r| r.id).collect();
        let open = state.tree_fold == 0;
        branch(ui, state, tokens, &key, group, &ids, open, |ui, state| {
            tree(ui, state, tokens, &rows[i..end], depth + 1)
        });
        i = end;
    }
}

/// The numeric transform of the selection. Every change is an `item.*` command.
pub fn items(ui: &mut egui::Ui, state: &mut State) {
    if state.selected.len() > 1 {
        group(ui, state);
        return;
    }
    if state
        .single()
        .is_some_and(|id| state.session.document.image(id).is_some())
    {
        image(ui, state);
        return;
    }
    let Some(item) = state
        .single()
        .and_then(|id| state.session.document.item(id))
    else {
        return;
    };
    let (id, layer) = (item.id, item.layer);
    let (Some((lo, hi)), Some((w, h))) = (item.bounds(), item.size()) else {
        return;
    };
    let frame = Frame::new(&state.session.document.machine, [lo.x, lo.y], [hi.x, hi.y]);
    let rotation = item.transform.rotation_deg;
    {
        if let Some([x, y]) = frame.fields(ui) {
            state.run("item.place", Some(&format!("{id} {x} {y}")));
        }
        let (mut nw, mut nh) = (w.abs(), h.abs());
        let sized_w = kit::number(ui, t("item.width"), &mut nw, 0.5);
        let sized_h = kit::number(ui, t("item.height"), &mut nh, 0.5);
        if sized_w || sized_h {
            state.run("item.size", Some(&format!("{id} {nw} {nh}")));
        }
        let mut rot = rotation;
        if kit::number(ui, t("item.rotation"), &mut rot, 1.0) {
            state.run("item.rotate", Some(&format!("{id} {rot}")));
        }
        let mut l = f64::from(layer);
        if kit::number(ui, t("item.layer"), &mut l, 0.1) {
            state.run("item.layer", Some(&format!("{id} {}", l.round().max(0.0))));
        }
        ui.horizontal(|ui| {
            if ui.button(t("item.flip_x")).clicked() {
                state.run("item.flip", Some(&format!("{id} x")));
            }
            if ui.button(t("item.flip_y")).clicked() {
                state.run("item.flip", Some(&format!("{id} y")));
            }
        });
        ui.horizontal(|ui| {
            if ui.button(t("item.duplicate")).clicked()
                && state.run("item.duplicate", Some(&id.to_string())).is_some()
            {
                state.selected = state
                    .session
                    .document
                    .items
                    .last()
                    .map(|i| i.id)
                    .into_iter()
                    .collect();
            }
            if ui.button(t("item.delete")).clicked() {
                state.run("item.delete", Some(&id.to_string()));
            }
        });
    }
}

/// The numeric placement of the image: its height follows its width.
fn image(ui: &mut egui::Ui, state: &mut State) {
    let Some(img) = state
        .single()
        .and_then(|id| state.session.document.image(id))
    else {
        return;
    };
    let (lo, hi) = img.bounds();
    let frame = Frame::new(&state.session.document.machine, lo, hi);
    let (width, rotation) = (img.width_mm, img.rotation_deg);
    let id = img.id;
    {
        if let Some([x, y]) = frame.fields(ui) {
            state.run("item.place", Some(&format!("{id} {x} {y}")));
        }
        let mut w = width;
        if kit::number(ui, t("item.width"), &mut w, 0.5) {
            state.run("item.size", Some(&format!("{id} {w} {w}")));
        }
        let mut rot = rotation;
        if kit::number(ui, t("item.rotation"), &mut rot, 1.0) {
            state.run("item.rotate", Some(&format!("{id} {rot}")));
        }
        if ui.button(t("item.delete")).clicked() {
            state.run("item.delete", Some(&id.to_string()));
        }
    }
}

/// The panel for several selected items: where the group is, and deleting it. Every change is a
/// `group.*` command.
fn group(ui: &mut egui::Ui, state: &mut State) {
    let Some((lo, hi)) = state.selection_bounds() else {
        return;
    };
    let frame = Frame::new(&state.session.document.machine, lo, hi);
    let ids = ids_arg(&state.selected);
    {
        ui.label(format!("{} {}", state.selected.len(), t("group.selected")));
        if let Some([x, y]) = frame.fields(ui) {
            state.run(
                "group.move",
                Some(&format!("{ids} {} {}", x - lo[0], y - lo[1])),
            );
        }
        if ui.button(t("item.delete")).clicked() {
            state.run("group.delete", Some(&ids));
        }
    }
}

pub fn status(ui: &mut egui::Ui, state: &State, tokens: &Tokens) {
    let (text, color) = if state.status.is_empty() {
        (t("status.ready"), tokens.text_weak)
    } else if state.failed {
        (state.status.as_str(), tokens.danger)
    } else {
        (state.status.as_str(), tokens.text)
    };
    ui.colored_label(color, text);
}

/// The dpi question of an SVG import. Returns whether the user confirmed (true) or cancelled (false).
pub fn dpi_dialog(ctx: &egui::Context, state: &mut State, tokens: &Tokens) -> Option<bool> {
    let pending = state.pending.as_ref()?;
    let (name, mut dpi) = (pending.name.clone(), pending.dpi);
    let (w, h) = (pending.width_mm, pending.height_mm);
    let mut answer = None;
    let mut changed = false;
    kit::dialog(ctx, t("dialog.import_svg"), tokens, |ui| {
        ui.strong(&name);
        ui.label(t("dpi.explain"));
        ui.horizontal(|ui| {
            ui.label(t("dpi.label"));
            changed = ui
                .add(
                    egui::DragValue::new(&mut dpi)
                        .range(1.0..=10_000.0)
                        .speed(1.0),
                )
                .changed();
            for preset in [72.0, 90.0, 96.0] {
                if ui.button(format!("{preset}")).clicked() {
                    dpi = preset;
                    changed = true;
                }
            }
        });
        ui.weak(t("dpi.presets"));
        ui.label(format!("{}: {w:.2} × {h:.2} mm", t("dpi.result")));
        ui.horizontal(|ui| {
            if ui.button(t("dialog.ok")).clicked() {
                answer = Some(true);
            }
            if ui.button(t("dialog.cancel")).clicked() {
                answer = Some(false);
            }
        });
    });
    if changed {
        state.set_pending_dpi(dpi);
    }
    answer
}

/// A box on the work area as the user sees it: X/Y are measured from the user origin. `fields`
/// returns the machine lower-left corner the box should move to after an edit.
struct Frame {
    origin: doc::Origin,
    work: [f64; 2],
    size: [f64; 2],
    user: [f64; 2],
}

impl Frame {
    fn new(machine: &doc::Machine, lo: [f64; 2], hi: [f64; 2]) -> Self {
        let work = [machine.width_mm, machine.height_mm];
        Self {
            origin: machine.origin,
            work,
            size: [hi[0] - lo[0], hi[1] - lo[1]],
            user: machine.origin.user_of_box(lo, hi, work[0], work[1]),
        }
    }

    fn fields(&self, ui: &mut egui::Ui) -> Option<[f64; 2]> {
        let [mut x, mut y] = self.user;
        let moved_x = kit::number(ui, t("item.x"), &mut x, 0.5);
        let moved_y = kit::number(ui, t("item.y"), &mut y, 0.5);
        (moved_x || moved_y).then(|| {
            self.origin
                .box_lower_left([x, y], self.size, self.work[0], self.work[1])
        })
    }
}
