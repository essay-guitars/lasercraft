//! The one container type. Every panel, dialog and bar of the app is drawn through here, in the
//! theme's colours; feature code never builds a raw `egui::Window` or `egui::Frame`.

use theme::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dock {
    Left,
    Right,
    Top,
    Bottom,
}

fn frame(tokens: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(tokens.panel)
        .inner_margin(egui::Margin::same(8))
}

/// A panel docked to one edge of `ui`, with the theme's fill.
pub fn dock<R>(
    ui: &mut egui::Ui,
    id: &str,
    side: Dock,
    tokens: &Tokens,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let panel = match side {
        Dock::Left => egui::Panel::left(id.to_owned()),
        Dock::Right => egui::Panel::right(id.to_owned()),
        Dock::Top => egui::Panel::top(id.to_owned()),
        Dock::Bottom => egui::Panel::bottom(id.to_owned()),
    };
    let panel = match side {
        Dock::Left | Dock::Right => panel.resizable(true).default_size(260.0),
        Dock::Top | Dock::Bottom => panel,
    };
    panel.frame(frame(tokens)).show(ui, add).inner
}

/// The area left over, with the canvas colour and no margin.
pub fn centre<R>(ui: &mut egui::Ui, tokens: &Tokens, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(tokens.canvas))
        .show(ui, add)
        .inner
}

/// Where a panel sits: docked in the left or right column over the canvas, or floating free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Left,
    Right,
    Floating,
}

/// What the user can change about a panel through its header.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelState {
    pub open: bool,
    pub collapsed: bool,
    /// The panel fills all the height its column (or the stage) has left.
    pub maximized: bool,
    pub place: Place,
    /// The height of the panel body when the user set one; `None` fits the content.
    pub height: Option<f32>,
    /// The width while floating.
    pub width: f32,
}

impl PanelState {
    pub const fn new(place: Place) -> Self {
        Self {
            open: true,
            collapsed: false,
            maximized: false,
            place,
            height: None,
            width: 280.0,
        }
    }
}

/// The words of a panel header menu.
#[derive(Clone, Copy, Debug)]
pub struct PanelText<'a> {
    pub collapse: &'a str,
    pub expand: &'a str,
    pub left: &'a str,
    pub right: &'a str,
    pub floating: &'a str,
    pub close: &'a str,
    pub more: &'a str,
    pub maximize: &'a str,
    pub restore: &'a str,
    pub resize: &'a str,
}

const GAP: f32 = 10.0;
const MARGIN: f32 = 10.0;
/// The narrowest a column or floating panel can be made.
pub const MIN_WIDTH: f32 = 200.0;
const MIN_BODY: f32 = 60.0;

/// A thin drag strip along an edge; it shows a blue bar while hovered or dragged. Returns how far
/// the pointer moved it this frame.
fn edge_handle(
    ui: &mut egui::Ui,
    salt: &str,
    rect: egui::Rect,
    vertical: bool,
    tokens: &Tokens,
    tip: &str,
) -> egui::Response {
    let response = ui.interact(rect, egui::Id::unique(salt), egui::Sense::click_and_drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(if vertical {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        });
        let bar = if vertical {
            egui::Rect::from_center_size(rect.center(), egui::vec2(4.0, rect.height()))
        } else {
            egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 4.0))
        };
        ui.painter().rect_filled(bar, 2.0, tokens.accent);
    }
    response.on_hover_text(tip)
}

/// A column of panel cards over the canvas, `GAP` points from the edges of `bounds`. All cards in it
/// are `width` wide; its inner edge can be dragged to change that.
#[allow(clippy::too_many_arguments)]
pub fn column<R>(
    ctx: &egui::Context,
    id: &str,
    bounds: egui::Rect,
    side: Dock,
    width: &mut f32,
    tokens: &Tokens,
    tip: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let inner = bounds.shrink(GAP);
    let (pos, pivot) = match side {
        Dock::Right => (inner.right_top(), egui::Align2::RIGHT_TOP),
        _ => (inner.left_top(), egui::Align2::LEFT_TOP),
    };
    let w = (*width).clamp(MIN_WIDTH, (bounds.width() * 0.6).max(MIN_WIDTH));
    let mut moved = 0.0;
    let out = egui::Area::new(egui::Id::unique(id))
        .order(egui::Order::Middle)
        .fixed_pos(pos)
        .pivot(pivot)
        .movable(false)
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.set_max_height(inner.height());
            ui.spacing_mut().item_spacing.y = GAP;
            // As tall as the content needs; scrolls when the screen is shorter.
            let out = egui::ScrollArea::vertical()
                .max_height(inner.height())
                .auto_shrink([false, true])
                .show(ui, add)
                .inner;
            let rect = ui.min_rect();
            let x = if side == Dock::Right {
                rect.left()
            } else {
                rect.right()
            };
            let strip = egui::Rect::from_min_max(
                egui::pos2(x - 4.0, rect.top() + 12.0),
                egui::pos2(x + 4.0, rect.bottom() - 12.0),
            );
            moved = edge_handle(ui, &format!("{id}-edge"), strip, true, tokens, tip)
                .drag_delta()
                .x;
            out
        })
        .inner;
    *width = (w + if side == Dock::Right { -moved } else { moved })
        .clamp(MIN_WIDTH, (bounds.width() * 0.6).max(MIN_WIDTH));
    out
}

/// A panel torn off the columns: it can be dragged anywhere inside `bounds` and widened at its
/// right edge. A maximized one sits in the top left corner and fills the height.
#[allow(clippy::too_many_arguments)]
pub fn float<R>(
    ctx: &egui::Context,
    id: &str,
    bounds: egui::Rect,
    width: &mut f32,
    maximized: bool,
    tokens: &Tokens,
    tip: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let w = (*width).clamp(MIN_WIDTH, bounds.width().max(MIN_WIDTH));
    let mut moved = 0.0;
    let area = egui::Area::new(egui::Id::unique(id))
        .order(egui::Order::Middle)
        .constrain_to(bounds);
    let area = if maximized {
        area.movable(false)
            .fixed_pos(bounds.left_top() + egui::vec2(GAP, GAP))
    } else {
        area.movable(true)
            .default_pos(bounds.center() - egui::vec2(w / 2.0, bounds.height() / 4.0))
    };
    let out = area
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.set_max_height(bounds.height() - 2.0 * GAP);
            let out = add(ui);
            let rect = ui.min_rect();
            let strip = egui::Rect::from_min_max(
                egui::pos2(rect.right() - 4.0, rect.top() + 12.0),
                egui::pos2(rect.right() + 4.0, rect.bottom() - 12.0),
            );
            moved = edge_handle(ui, &format!("{id}-edge"), strip, true, tokens, tip)
                .drag_delta()
                .x;
            out
        })
        .inner;
    *width = (w + moved).clamp(MIN_WIDTH, bounds.width().max(MIN_WIDTH));
    out
}

/// One panel card in the style of solidcraft's workspace panels: rounded, outlined and shadowed,
/// with a header (grip, title, a menu to collapse, maximize, dock, float or close, and a collapse
/// arrow). The body scrolls when it is taller than the room left; its bottom edge can be dragged to
/// set a height (double-click returns to fitting the content).
pub fn panel<R>(
    ui: &mut egui::Ui,
    title: &str,
    state: &mut PanelState,
    text: &PanelText,
    tokens: &Tokens,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let room = ui.available_height();
    let shadow = egui::Shadow {
        offset: [0, 3],
        blur: 14,
        spread: 0,
        color: egui::Color32::from_black_alpha(if tokens.dark { 120 } else { 50 }),
    };
    let card = egui::Frame::new()
        .fill(tokens.panel)
        .stroke(egui::Stroke::new(1.0, tokens.grid_major))
        .corner_radius(4.0)
        .shadow(shadow)
        .inner_margin(egui::Margin::same(MARGIN as i8));
    let mut body_height = 0.0;
    let shown = card.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            grip(ui, tokens);
            ui.add(egui::Label::new(bold(title).size(13.0)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (arrow, tip) = if state.collapsed {
                    (Icon::ChevronDown, text.expand)
                } else {
                    (Icon::ChevronUp, text.collapse)
                };
                if icon_button(ui, arrow, true, tip, tokens).clicked() {
                    state.collapsed = !state.collapsed;
                }
                let more = icon_button(ui, Icon::More, true, text.more, tokens);
                egui::Popup::menu(&more).show(|ui| header_menu(ui, state, text));
            });
        });
        if state.collapsed {
            return None;
        }
        ui.separator();
        let used = ui.min_rect().height();
        let most = (room - used - 2.0 * MARGIN - 6.0).max(MIN_BODY);
        let fixed = if state.maximized {
            Some(most)
        } else {
            state.height.map(|h| h.clamp(MIN_BODY, most))
        };
        let scroll = egui::ScrollArea::vertical();
        let scroll = match fixed {
            Some(h) => scroll
                .max_height(h)
                .min_scrolled_height(h)
                .auto_shrink([false, false]),
            None => scroll.max_height(most).auto_shrink([false, true]),
        };
        let out = scroll.show(ui, add);
        body_height = out.inner_rect.height();
        Some(out.inner)
    });
    if !state.collapsed {
        let card_rect = shown.response.rect;
        let strip = egui::Rect::from_min_max(
            egui::pos2(card_rect.left() + 14.0, card_rect.bottom() - 4.0),
            egui::pos2(card_rect.right() - 14.0, card_rect.bottom() + 4.0),
        );
        let handle = edge_handle(
            ui,
            &format!("{title}-height"),
            strip,
            false,
            tokens,
            text.resize,
        );
        if handle.double_clicked() {
            state.height = None;
            state.maximized = false;
        } else if handle.dragged() {
            state.height = Some((body_height + handle.drag_delta().y).max(MIN_BODY));
            state.maximized = false;
        }
    }
    shown.inner
}

fn header_menu(ui: &mut egui::Ui, state: &mut PanelState, text: &PanelText) {
    let label = if state.collapsed {
        text.expand
    } else {
        text.collapse
    };
    if ui.button(label).clicked() {
        state.collapsed = !state.collapsed;
        ui.close();
    }
    let label = if state.maximized {
        text.restore
    } else {
        text.maximize
    };
    if ui.button(label).clicked() {
        state.maximized = !state.maximized;
        state.collapsed = false;
        ui.close();
    }
    ui.separator();
    for (place, name) in [
        (Place::Left, text.left),
        (Place::Right, text.right),
        (Place::Floating, text.floating),
    ] {
        if state.place != place && ui.button(name).clicked() {
            state.place = place;
            ui.close();
        }
    }
    ui.separator();
    if ui.button(text.close).clicked() {
        state.open = false;
        ui.close();
    }
}

/// The six dots that show a panel can be moved.
fn grip(ui: &mut egui::Ui, tokens: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 20.0), egui::Sense::hover());
    for col in 0..2 {
        for row in 0..3 {
            let at = rect.center() + egui::vec2(-3.0 + 6.0 * col as f32, -6.0 + 6.0 * row as f32);
            ui.painter().circle_filled(at, 1.4, tokens.text_weak);
        }
    }
}

/// A modal-style window in the middle of the screen. Returns what `add` returns while it is shown.
pub fn dialog<R>(
    ctx: &egui::Context,
    title: &str,
    tokens: &Tokens,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    egui::Window::new(title)
        .frame(frame(tokens).corner_radius(6.0))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, add)
        .and_then(|r| r.inner)
}

/// One entry of the workspace switcher.
pub struct WorkspaceEntry<'a> {
    pub title: &'a str,
    pub detail: &'a str,
}

/// Height of the switcher card; panels below it start under this.
pub const SWITCHER_HEIGHT: f32 = 84.0;
pub const SWITCHER_WIDTH: f32 = 140.0;
const SWITCHER_LIST_WIDTH: f32 = 400.0;

/// The workspace switcher: a card floating at the top left of `bounds` that names the current
/// workspace and opens a list of all. Returns the entry the user picked.
pub fn workspace_switcher(
    ctx: &egui::Context,
    bounds: egui::Rect,
    label: &str,
    heading: &str,
    current: usize,
    entries: &[WorkspaceEntry],
    tokens: &Tokens,
) -> Option<usize> {
    let open_id = egui::Id::unique("workspace-switcher-open");
    let mut open = ctx.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let origin = bounds.min + egui::vec2(GAP, GAP);
    let card = egui::Frame::new()
        .fill(tokens.panel)
        .stroke(egui::Stroke::new(1.0, tokens.grid_major))
        .corner_radius(4.0);
    let mut picked = None;
    let mut inside = false;

    let head = egui::Area::new(egui::Id::unique("workspace-switcher"))
        .order(egui::Order::Middle)
        .fixed_pos(origin)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(SWITCHER_WIDTH, SWITCHER_HEIGHT),
                egui::Sense::click(),
            );
            let fill = if response.hovered() || open {
                tokens.grid
            } else {
                tokens.panel
            };
            ui.painter().rect(
                rect,
                4.0,
                fill,
                egui::Stroke::new(1.0, tokens.grid_major),
                egui::StrokeKind::Inside,
            );
            let bar = egui::Rect::from_min_size(
                rect.min + egui::vec2(14.0, 0.0),
                egui::vec2(rect.width() - 28.0, 3.0),
            );
            ui.painter().rect_filled(bar, 1.5, tokens.accent);
            let title = entries.get(current).map_or("", |e| e.title);
            ui.painter().text(
                rect.center() - egui::vec2(0.0, 9.0),
                egui::Align2::CENTER_CENTER,
                title,
                egui::FontId::new(16.0, bold_family()),
                tokens.text,
            );
            let sub = ui.painter().text(
                rect.center() + egui::vec2(-7.0, 15.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(12.5),
                tokens.text_weak,
            );
            draw_icon(
                ui.painter(),
                egui::Rect::from_center_size(
                    egui::pos2(sub.right() + 10.0, sub.center().y),
                    egui::vec2(12.0, 12.0),
                ),
                Icon::ChevronDown,
                egui::Stroke::new(1.4, tokens.text_weak),
            );
            response
        });
    inside |= head.response.contains_pointer();
    if head.inner.clicked() {
        open = !open;
    }

    if open {
        let list = egui::Area::new(egui::Id::unique("workspace-switcher-list"))
            .order(egui::Order::Foreground)
            .fixed_pos(origin + egui::vec2(0.0, SWITCHER_HEIGHT + 6.0))
            .show(ctx, |ui| {
                card.inner_margin(egui::Margin::same(MARGIN as i8))
                    .show(ui, |ui| {
                        ui.set_width(SWITCHER_LIST_WIDTH);
                        ui.label(
                            bold(heading.to_uppercase())
                                .size(12.0)
                                .color(tokens.text_weak),
                        );
                        ui.add_space(6.0);
                        for (n, e) in entries.iter().enumerate() {
                            let on = n == current;
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 64.0),
                                egui::Sense::click(),
                            );
                            if on {
                                ui.painter().rect_filled(
                                    rect,
                                    8.0,
                                    tokens.accent.gamma_multiply(0.25),
                                );
                            } else if response.hovered() {
                                ui.painter().rect_filled(rect, 8.0, tokens.grid);
                            }
                            let bar = egui::Rect::from_min_size(
                                rect.min + egui::vec2(4.0, 8.0),
                                egui::vec2(4.0, rect.height() - 16.0),
                            );
                            ui.painter().rect_filled(
                                bar,
                                2.0,
                                if on { tokens.accent } else { tokens.text_weak },
                            );
                            ui.painter().text(
                                rect.min + egui::vec2(20.0, 20.0),
                                egui::Align2::LEFT_CENTER,
                                e.title,
                                egui::FontId::new(15.0, bold_family()),
                                tokens.text,
                            );
                            ui.painter().text(
                                rect.min + egui::vec2(20.0, 44.0),
                                egui::Align2::LEFT_CENTER,
                                e.detail,
                                egui::FontId::proportional(13.0),
                                tokens.text_weak,
                            );
                            if response.clicked() {
                                picked = Some(n);
                            }
                        }
                    });
            });
        inside |= list.response.contains_pointer();
        if picked.is_some()
            || ctx.input(|i| i.pointer.any_click() && !inside || i.key_pressed(egui::Key::Escape))
        {
            open = false;
        }
    }
    ctx.data_mut(|d| d.insert_temp(open_id, open));
    picked
}

/// A titled group inside a panel.
pub fn section<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.add_space(4.0);
    ui.label(bold(title));
    ui.separator();
    add(ui)
}

/// A labelled number field; true when the value changed.
pub fn number(ui: &mut egui::Ui, label: &str, value: &mut f64, speed: f64) -> bool {
    number_in(ui, label, value, speed, f64::MIN..=f64::MAX, "")
}

/// The width of the value column in a parameter row.
fn field_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() * 0.58).max(FIELD_WIDTH)
}

/// A labelled number field limited to `range`, with a unit `suffix`; true when it changed.
pub fn number_in(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    speed: f64,
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
) -> bool {
    let width = field_width(ui);
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            field_style(ui);
            ui.add_sized(
                [width, 28.0],
                egui::DragValue::new(value)
                    .speed(speed)
                    .range(range)
                    .suffix(suffix),
            )
            .changed()
        })
        .inner
    })
    .inner
}

/// A labelled drop-down; true when another entry was picked.
pub fn choice(ui: &mut egui::Ui, label: &str, current: &mut usize, options: &[&str]) -> bool {
    let width = field_width(ui);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            field_style(ui);
            egui::ComboBox::from_id_salt(label)
                .width(width - 18.0)
                .truncate()
                .selected_text(options.get(*current).copied().unwrap_or(""))
                .show_ui(ui, |ui| {
                    for (n, o) in options.iter().enumerate() {
                        changed |= ui.selectable_value(current, n, *o).changed();
                    }
                });
        });
    });
    changed
}

/// A labelled one-line text field.
pub fn text_in(ui: &mut egui::Ui, label: &str, text: &mut String) -> bool {
    let width = field_width(ui);
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            field_style(ui);
            ui.add_sized([width, 28.0], egui::TextEdit::singleline(text))
                .changed()
        })
        .inner
    })
    .inner
}

/// A labelled read-only field showing `text`; with `hint` set its border asks for attention.
pub fn value_field(ui: &mut egui::Ui, label: &str, text: &str, hint: bool, tokens: &Tokens) {
    let width = field_width(ui);
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 28.0), egui::Sense::hover());
            let border = if hint {
                tokens.accent
            } else {
                tokens.grid_major
            };
            ui.painter().rect(
                rect,
                8.0,
                tokens.panel,
                egui::Stroke::new(if hint { 1.5 } else { 1.0 }, border),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.left_center() + egui::vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                text,
                egui::FontId::monospace(14.0),
                tokens.text,
            );
        });
    });
}

/// What a dialog's buttons said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Open,
    Cancel,
    Ok,
}

/// A push button: dark with a quiet border, an accent border while hovered, dimmed when off.
pub fn button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    size: egui::Vec2,
    tokens: &Tokens,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hot = enabled && response.hovered();
    let stroke = if hot {
        egui::Stroke::new(1.5, tokens.accent)
    } else {
        egui::Stroke::new(1.0, tokens.grid_major)
    };
    let fill = if hot {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        ui.visuals().extreme_bg_color
    };
    ui.painter()
        .rect(rect, 8.0, fill, stroke, egui::StrokeKind::Inside);
    let ink = if enabled {
        tokens.text
    } else {
        tokens.text_weak
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.0),
        ink,
    );
    response
}

/// A thin progress bar with its percentage to the right.
pub fn progress(ui: &mut egui::Ui, share: f32, tokens: &Tokens) {
    let share = share.clamp(0.0, 1.0);
    ui.horizontal(|ui| {
        let text = format!("{:.0} %", share * 100.0);
        let width = (ui.available_width() - 48.0).max(20.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::hover());
        let track = egui::Rect::from_center_size(rect.center(), egui::vec2(width, 6.0));
        ui.painter().rect_filled(track, 3.0, tokens.grid_major);
        let mut fill = track;
        fill.set_width(track.width() * share);
        ui.painter().rect_filled(fill, 3.0, tokens.accent);
        ui.label(egui::RichText::new(text).color(tokens.text_weak).size(12.0));
    });
}

/// A thin bar of unknown length: a segment sweeps along it, the `label` stands at the right.
pub fn busy(ui: &mut egui::Ui, time: f64, label: &str, tokens: &Tokens) {
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 90.0).max(20.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::hover());
        let track = egui::Rect::from_center_size(rect.center(), egui::vec2(width, 6.0));
        ui.painter().rect_filled(track, 3.0, tokens.grid_major);
        let run = track.width() * 0.3;
        let sweep = ((time * 0.9).fract() as f32) * (track.width() + run) - run;
        let from = (track.left() + sweep).max(track.left());
        let to = (track.left() + sweep + run).min(track.right());
        if to > from {
            let seg = egui::Rect::from_min_max(
                egui::pos2(from, track.top()),
                egui::pos2(to, track.bottom()),
            );
            ui.painter().rect_filled(seg, 3.0, tokens.accent);
        }
        ui.label(
            egui::RichText::new(label)
                .color(tokens.text_weak)
                .size(12.0),
        );
        ui.ctx().request_repaint();
    });
}

/// A card with a title and a close mark around `body`. True when the mark was clicked.
pub fn card_panel(
    ui: &mut egui::Ui,
    title: &str,
    close_tip: &str,
    tokens: &Tokens,
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut closed = false;
    egui::Frame::new()
        .fill(tokens.panel)
        .stroke(egui::Stroke::new(1.0, tokens.grid_major))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::same(MARGIN as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold(title).size(15.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    closed = icon_button(ui, Icon::Close, true, close_tip, tokens).clicked();
                });
            });
            ui.separator();
            ui.spacing_mut().item_spacing.y = 10.0;
            body(ui);
        });
    closed
}

/// A card with a title and a close mark, a body, and Cancel / OK below.
pub fn card_dialog(
    ui: &mut egui::Ui,
    title: &str,
    ok_enabled: bool,
    labels: (&str, &str),
    tokens: &Tokens,
    body: impl FnOnce(&mut egui::Ui),
) -> Verdict {
    let mut verdict = Verdict::Open;
    egui::Frame::new()
        .fill(tokens.panel)
        .stroke(egui::Stroke::new(1.0, tokens.grid_major))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::same(MARGIN as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold(title).size(15.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, true, labels.0, tokens).clicked() {
                        verdict = Verdict::Cancel;
                    }
                });
            });
            ui.separator();
            ui.spacing_mut().item_spacing.y = 10.0;
            body(ui);
            ui.add_space(4.0);
            let line = ui.cursor().min.y;
            let full = ui.max_rect();
            ui.painter().hline(
                (full.min.x - MARGIN)..=(full.max.x + MARGIN),
                line,
                egui::Stroke::new(1.0, tokens.grid_major),
            );
            ui.add_space(8.0);
            let size = egui::vec2(88.0, 32.0);
            let row = egui::vec2(ui.available_width(), size.y);
            ui.allocate_ui_with_layout(
                row,
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if button(ui, labels.1, ok_enabled, size, tokens).clicked() {
                        verdict = Verdict::Ok;
                    }
                    if button(ui, labels.0, true, size, tokens).clicked() {
                        verdict = Verdict::Cancel;
                    }
                },
            );
        });
    verdict
}

/// The floating ribbon card beside the workspace switcher, reaching to the right edge of
/// `bounds`. Sections go inside, left-aligned; the rest stays empty.
pub fn ribbon_card(
    ctx: &egui::Context,
    bounds: egui::Rect,
    tokens: &Tokens,
    add: impl FnOnce(&mut egui::Ui),
) {
    let origin = bounds.min + egui::vec2(GAP * 2.0 + SWITCHER_WIDTH, GAP);
    egui::Area::new(egui::Id::unique("ribbon"))
        .order(egui::Order::Middle)
        .fixed_pos(origin)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(tokens.panel)
                .stroke(egui::Stroke::new(1.0, tokens.grid_major))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width((bounds.right() - GAP - origin.x - 18.0).max(0.0));
                    ui.set_height(SWITCHER_HEIGHT - 14.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    add(ui);
                });
        });
}

/// One ribbon section: big icon buttons with a caption below. Returns the tool clicked.
pub fn ribbon_section(
    ui: &mut egui::Ui,
    caption: &str,
    tools: &[(Icon, &str)],
    active: Option<usize>,
    tokens: &Tokens,
) -> Option<usize> {
    ribbon_section_enabled(ui, caption, tools, &[], active, tokens)
}

/// Like [`ribbon_section`]; a tool whose entry in `enabled` is false is dimmed and inert.
pub fn ribbon_section_enabled(
    ui: &mut egui::Ui,
    caption: &str,
    tools: &[(Icon, &str)],
    enabled: &[bool],
    active: Option<usize>,
    tokens: &Tokens,
) -> Option<usize> {
    let mut picked = None;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (n, (icon, name)) in tools.iter().enumerate() {
                let usable = enabled.get(n).copied().unwrap_or(true);
                let sense = if usable {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                };
                let (rect, response) = ui.allocate_exact_size(egui::vec2(72.0, 48.0), sense);
                let on = active == Some(n) && usable;
                if on {
                    ui.painter()
                        .rect_filled(rect, 6.0, tokens.accent.gamma_multiply(0.3));
                    ui.painter().rect_stroke(
                        rect,
                        6.0,
                        egui::Stroke::new(1.0, tokens.accent),
                        egui::StrokeKind::Inside,
                    );
                } else if usable && response.hovered() {
                    ui.painter().rect_filled(rect, 6.0, tokens.grid);
                }
                let colour = if !usable {
                    tokens.text_weak.gamma_multiply(0.5)
                } else if on {
                    tokens.accent
                } else {
                    tokens.text
                };
                let mark = egui::Rect::from_center_size(
                    rect.center_top() + egui::vec2(0.0, 18.0),
                    egui::vec2(22.0, 22.0),
                );
                draw_icon(ui.painter(), mark, *icon, egui::Stroke::new(1.6, colour));
                ui.painter().text(
                    rect.center_bottom() - egui::vec2(0.0, 9.0),
                    egui::Align2::CENTER_CENTER,
                    name,
                    egui::FontId::proportional(13.0),
                    colour,
                );
                if response.clicked() {
                    picked = Some(n);
                }
            }
        });
        // The caption is centred under the tools; the section stays only as wide as they are.
        let width = tools.len() as f32 * 76.0 - 4.0;
        ui.allocate_ui_with_layout(
            egui::vec2(width, 16.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(caption)
                        .color(tokens.text_weak)
                        .size(12.5),
                );
            },
        );
    });
    picked
}

/// A vertical line between ribbon sections, as tall as the ribbon.
pub fn ribbon_separator(ui: &mut egui::Ui, tokens: &Tokens) {
    let height = ui.max_rect().height().max(ui.min_rect().height());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, height), egui::Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        egui::Stroke::new(1.0, tokens.grid_major),
    );
}

/// One full-width row of a tree: a hover fill, and for the selected row a blue fill and bar.
/// `add` draws the content (toggle, swatch, label); the row's response senses clicks.
pub fn tree_row(
    ui: &mut egui::Ui,
    selected: bool,
    tokens: &Tokens,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 28.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 6.0, tokens.accent.gamma_multiply(0.35));
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height()));
        painter.rect_filled(bar, 1.5, tokens.accent);
    } else if response.hovered() {
        painter.rect_filled(rect, 6.0, tokens.grid);
    }
    let inner = rect.shrink2(egui::vec2(8.0, 0.0));
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    // A label that can be selected as text would swallow the click meant for the row.
    row.style_mut().interaction.selectable_labels = false;
    add(&mut row);
    response
}

/// The eye at the end of a tree row: closed while `hidden`. True when it was clicked.
pub fn eye_toggle(ui: &mut egui::Ui, hidden: bool, tip: &str, tokens: &Tokens) -> bool {
    let icon = if hidden { Icon::EyeOff } else { Icon::Eye };
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        icon_button(ui, icon, true, tip, tokens).clicked()
    })
    .inner
}

/// A tree row's name: bold and in the accent colour when selected.
pub fn tree_label(text: &str, selected: bool, tokens: &Tokens) -> egui::RichText {
    if selected {
        bold(text).color(tokens.accent)
    } else {
        egui::RichText::new(text)
    }
}

const FIELD_WIDTH: f32 = 120.0;

/// An input field: dark, rounded, a quiet border, and an accent border while hovered or focused.
fn field_style(ui: &mut egui::Ui) {
    let (fill, accent, border) = {
        let v = ui.visuals();
        (
            v.extreme_bg_color,
            v.selection.bg_fill,
            v.widgets.noninteractive.bg_stroke.color,
        )
    };
    let radius = egui::CornerRadius::same(8);
    let quiet = egui::Stroke::new(1.0, border);
    let loud = egui::Stroke::new(1.5, accent);
    let style = ui.style_mut();
    style.override_font_id = Some(egui::FontId::monospace(14.0));
    let v = &mut style.visuals;
    v.selection.stroke = loud;
    for (w, stroke) in [
        (&mut v.widgets.inactive, quiet),
        (&mut v.widgets.hovered, loud),
        (&mut v.widgets.active, loud),
    ] {
        w.weak_bg_fill = fill;
        w.bg_fill = fill;
        w.bg_stroke = stroke;
        w.corner_radius = radius;
    }
}

const MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

/// Text in the bold face.
pub fn bold(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).family(bold_family())
}

/// Medium weight for all normal text, a semibold face for `bold`.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter-medium".into(),
        std::sync::Arc::new(egui::FontData::from_static(MEDIUM)),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        std::sync::Arc::new(egui::FontData::from_static(SEMIBOLD)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "inter-medium".into());
    fonts
        .families
        .insert(bold_family(), vec!["inter-semibold".into()]);
    ctx.set_fonts(fonts);
}

/// The disclosure arrow of a tree node: a chevron `›` that turns down when open.
pub fn tree_chevron(ui: &mut egui::Ui, openness: f32, response: &egui::Response) {
    let c = response.rect.center();
    let r = 3.5;
    let turn = openness * std::f32::consts::FRAC_PI_2;
    let (s, k) = turn.sin_cos();
    let point = |x: f32, y: f32| c + egui::vec2(x * k - y * s, x * s + y * k);
    let stroke = egui::Stroke::new(1.6, ui.visuals().text_color());
    let a = point(-r * 0.5, -r);
    let b = point(r * 0.5, 0.0);
    let d = point(-r * 0.5, r);
    ui.painter().line_segment([a, b], stroke);
    ui.painter().line_segment([b, d], stroke);
}

/// An SVG colour text as an egui colour.
pub fn colour32(text: &str) -> Option<egui::Color32> {
    parse_colour(text).map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
}

/// An SVG colour text (`#rgb`, `#rrggbb`, `rgb(r,g,b)` or a common colour name) as RGB.
pub fn parse_colour(text: &str) -> Option<[u8; 3]> {
    let text = text.trim().to_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        let digit = |i: usize| u8::from_str_radix(hex.get(i..=i)?, 16).ok();
        let pair = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        return match hex.len() {
            3 | 4 => Some([digit(0)? * 17, digit(1)? * 17, digit(2)? * 17]),
            6 | 8 => Some([pair(0)?, pair(2)?, pair(4)?]),
            _ => None,
        };
    }
    if let Some(args) = text.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let mut parts = args
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty());
        let mut channel = || -> Option<u8> {
            let p = parts.next()?;
            let v = match p.strip_suffix('%') {
                Some(pc) => pc.parse::<f32>().ok()? * 2.55,
                None => p.parse::<f32>().ok()?,
            };
            Some(v.round().clamp(0.0, 255.0) as u8)
        };
        return Some([channel()?, channel()?, channel()?]);
    }
    let named: [(&str, [u8; 3]); 17] = [
        ("black", [0, 0, 0]),
        ("white", [255, 255, 255]),
        ("red", [255, 0, 0]),
        ("lime", [0, 255, 0]),
        ("green", [0, 128, 0]),
        ("blue", [0, 0, 255]),
        ("yellow", [255, 255, 0]),
        ("cyan", [0, 255, 255]),
        ("aqua", [0, 255, 255]),
        ("magenta", [255, 0, 255]),
        ("fuchsia", [255, 0, 255]),
        ("orange", [255, 165, 0]),
        ("purple", [128, 0, 128]),
        ("gray", [128, 128, 128]),
        ("grey", [128, 128, 128]),
        ("brown", [165, 42, 42]),
        ("pink", [255, 192, 203]),
    ];
    named.iter().find(|(n, _)| *n == text).map(|(_, c)| *c)
}

/// A small rounded colour field for an SVG colour text; an empty outline when there is no colour
/// or it is not a plain one (a gradient, `currentColor`).
pub fn swatch(ui: &mut egui::Ui, colour: &str, tokens: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    if let Some([r, g, b]) = parse_colour(colour) {
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::from_rgb(r, g, b));
    }
    ui.painter().rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, tokens.text_weak),
        egui::StrokeKind::Inside,
    );
}

/// The marks the kit draws itself, so no icon font or image file is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Save,
    Undo,
    Redo,
    Close,
    Plus,
    Draw,
    Fill,
    Cut,
    Raster,
    Eye,
    EyeOff,
    ChevronUp,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Plug,
    Jog,
    Play,
    Pause,
    Run,
    More,
}

/// A square icon button: a hover fill, the mark in the text colour (dimmed when disabled).
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    enabled: bool,
    tip: &str,
    tokens: &Tokens,
) -> egui::Response {
    let side = 28.0;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), sense);
    if response.hovered() && enabled {
        ui.painter().rect_filled(rect, 6.0, tokens.grid_major);
    }
    let ink = if enabled {
        tokens.text
    } else {
        tokens.text_weak
    };
    draw_icon(
        ui.painter(),
        rect.shrink(7.0),
        icon,
        egui::Stroke::new(1.6, ink),
    );
    response.on_hover_text(tip)
}

fn draw_icon(painter: &egui::Painter, r: egui::Rect, icon: Icon, stroke: egui::Stroke) {
    let c = r.center();
    let h = r.width() / 2.0;
    match icon {
        Icon::Close => {
            let k = h * 0.7;
            painter.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], stroke);
            painter.line_segment([c + egui::vec2(-k, k), c + egui::vec2(k, -k)], stroke);
        }
        Icon::ChevronUp | Icon::ChevronDown => {
            let k = if icon == Icon::ChevronUp { -1.0 } else { 1.0 };
            let (w, d) = (h * 0.9, h * 0.4);
            let tip = c + egui::vec2(0.0, d * k);
            painter.line_segment([tip, c + egui::vec2(-w, -d * k)], stroke);
            painter.line_segment([tip, c + egui::vec2(w, -d * k)], stroke);
        }
        Icon::ChevronLeft | Icon::ChevronRight => {
            let k = if icon == Icon::ChevronLeft { -1.0 } else { 1.0 };
            let (w, d) = (h * 0.9, h * 0.4);
            let tip = c + egui::vec2(d * k, 0.0);
            painter.line_segment([tip, c + egui::vec2(-d * k, -w)], stroke);
            painter.line_segment([tip, c + egui::vec2(-d * k, w)], stroke);
        }
        Icon::Plug => {
            let body = egui::Rect::from_center_size(
                c + egui::vec2(0.0, h * 0.2),
                egui::vec2(h * 1.3, h * 0.9),
            );
            painter.rect_stroke(body, 2.0, stroke, egui::StrokeKind::Inside);
            for dx in [-h * 0.3, h * 0.3] {
                painter.line_segment(
                    [
                        body.center_top() + egui::vec2(dx, 0.0),
                        body.center_top() + egui::vec2(dx, -h * 0.6),
                    ],
                    stroke,
                );
            }
            painter.line_segment(
                [
                    body.center_bottom(),
                    body.center_bottom() + egui::vec2(0.0, h * 0.5),
                ],
                stroke,
            );
        }
        Icon::Jog => {
            painter.line_segment([c - egui::vec2(h, 0.0), c + egui::vec2(h, 0.0)], stroke);
            painter.line_segment([c - egui::vec2(0.0, h), c + egui::vec2(0.0, h)], stroke);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let tip = c + egui::vec2(dx, dy) * h;
                let back = c + egui::vec2(dx, dy) * (h - 4.0);
                let side = egui::vec2(dy, dx) * 3.0;
                painter.line_segment([tip, back + side], stroke);
                painter.line_segment([tip, back - side], stroke);
            }
        }
        Icon::Play => {
            let pts = vec![
                c + egui::vec2(-h * 0.6, -h * 0.8),
                c + egui::vec2(h * 0.8, 0.0),
                c + egui::vec2(-h * 0.6, h * 0.8),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        Icon::Pause => {
            for dx in [-h * 0.4, h * 0.4] {
                painter.line_segment(
                    [c + egui::vec2(dx, -h * 0.8), c + egui::vec2(dx, h * 0.8)],
                    stroke,
                );
            }
        }
        Icon::Run => {
            painter.circle_stroke(c, h, stroke);
            painter.circle_filled(c, h * 0.35, stroke.color);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let d = egui::vec2(dx, dy);
                painter.line_segment([c + d * h * 0.7, c + d * h * 1.2], stroke);
            }
        }
        Icon::More => {
            for dx in [-h * 0.8, 0.0, h * 0.8] {
                painter.circle_filled(c + egui::vec2(dx, 0.0), 1.6, stroke.color);
            }
        }
        Icon::Draw => {
            let pts: Vec<egui::Pos2> = (0..=16)
                .map(|i| {
                    let x = -1.0 + 2.0 * i as f32 / 16.0;
                    c + egui::vec2(x * h, (x * 3.0).sin() * h * 0.5)
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Fill => {
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            for k in 1..4 {
                let y = r.top() + r.height() * k as f32 / 4.0;
                painter.line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], stroke);
            }
        }
        Icon::Cut => {
            let n = 14;
            for i in (0..n).step_by(2) {
                let a0 = std::f32::consts::TAU * i as f32 / n as f32;
                let a1 = std::f32::consts::TAU * (i as f32 + 1.0) / n as f32;
                let arc: Vec<egui::Pos2> = (0..=3)
                    .map(|j| {
                        let a = a0 + (a1 - a0) * j as f32 / 3.0;
                        c + egui::vec2(a.cos(), a.sin()) * h
                    })
                    .collect();
                painter.add(egui::Shape::line(arc, stroke));
            }
        }
        Icon::Eye | Icon::EyeOff => {
            let w = h * 1.1;
            let upper: Vec<egui::Pos2> = (0..=10)
                .map(|i| {
                    let x = -1.0 + 0.2 * i as f32;
                    c + egui::vec2(x * w, -(1.0 - x * x) * h * 0.6)
                })
                .collect();
            let lower: Vec<egui::Pos2> = upper
                .iter()
                .map(|p| egui::pos2(p.x, 2.0 * c.y - p.y))
                .collect();
            painter.add(egui::Shape::line(upper, stroke));
            painter.add(egui::Shape::line(lower, stroke));
            if icon == Icon::Eye {
                painter.circle_stroke(c, h * 0.3, stroke);
            } else {
                painter.line_segment([c + egui::vec2(-w, h), c + egui::vec2(w, -h)], stroke);
            }
        }
        Icon::Raster => {
            let n = 4;
            for row in 0..n {
                for col in 0..n {
                    if (row + col) % 2 == 0 {
                        let cell = r.width() / n as f32;
                        let min = r.min + egui::vec2(col as f32 * cell, row as f32 * cell);
                        painter.rect_filled(
                            egui::Rect::from_min_size(min, egui::vec2(cell, cell)),
                            0.0,
                            stroke.color,
                        );
                    }
                }
            }
        }
        Icon::Plus => {
            painter.line_segment([c - egui::vec2(h, 0.0), c + egui::vec2(h, 0.0)], stroke);
            painter.line_segment([c - egui::vec2(0.0, h), c + egui::vec2(0.0, h)], stroke);
        }
        Icon::Save => {
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            let label = egui::Rect::from_min_max(
                egui::pos2(r.left() + h * 0.5, r.top()),
                egui::pos2(r.right() - h * 0.5, r.top() + h * 0.8),
            );
            painter.rect_stroke(label, 0.0, stroke, egui::StrokeKind::Inside);
            let disk = egui::Rect::from_min_max(
                egui::pos2(r.left() + h * 0.4, r.bottom() - h * 0.9),
                egui::pos2(r.right() - h * 0.4, r.bottom()),
            );
            painter.rect_stroke(disk, 0.0, stroke, egui::StrokeKind::Inside);
        }
        Icon::Undo | Icon::Redo => {
            // An arc open towards the arrow, with an arrow head at its end.
            let dir = if icon == Icon::Undo { -1.0 } else { 1.0 };
            let radius = h * 0.85;
            let centre = c + egui::vec2(0.0, h * 0.15);
            let point = |deg: f32| {
                let a = deg.to_radians();
                centre + egui::vec2(dir * a.cos(), -a.sin()) * radius
            };
            let arc: Vec<egui::Pos2> = (0..=12)
                .map(|i| point(150.0 - 210.0 * i as f32 / 12.0))
                .collect();
            painter.add(egui::Shape::line(arc, stroke));
            let tip = point(150.0);
            let tail = point(115.0);
            let along = (tip - tail).normalized();
            let side = egui::vec2(-along.y, along.x);
            painter.line_segment([tip, tip - along * h * 0.7 + side * h * 0.5], stroke);
            painter.line_segment([tip, tip - along * h * 0.7 - side * h * 0.5], stroke);
        }
    }
}

/// The app icon, drawn in `ui-kit/assets/icon.svg` and shipped as `icon.png` (rendered from that SVG).
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// The app icon as RGBA pixels with its width and height, for the window and the dock.
pub fn app_icon() -> Option<(Vec<u8>, u32, u32)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(ICON_PNG))
        .read_info()
        .ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some((buf, info.width, info.height))
}

/// The app icon at `side` points, with softly rounded corners.
pub fn brand(ui: &mut egui::Ui, side: f32) {
    let ctx = ui.ctx().clone();
    let key = egui::Id::unique("ui-kit-brand");
    let texture = match ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        Some(t) => t,
        None => {
            let Some((pixels, w, h)) = app_icon() else {
                return;
            };
            let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
            let t = ctx.load_texture("brand", image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(key, t.clone()));
            t
        }
    };
    ui.add(egui::Image::new((texture.id(), egui::vec2(side, side))).corner_radius(side * 0.2));
}

#[cfg(test)]
mod tests {
    use super::parse_colour;

    #[test]
    fn svg_colour_texts_are_read() {
        assert_eq!(parse_colour("#f80"), Some([255, 136, 0]));
        assert_eq!(parse_colour("#1e90ff"), Some([30, 144, 255]));
        assert_eq!(parse_colour("rgb(10, 20, 30)"), Some([10, 20, 30]));
        assert_eq!(parse_colour("Red"), Some([255, 0, 0]));
        assert_eq!(parse_colour(""), None);
        assert_eq!(parse_colour("url(#g)"), None);
        assert_eq!(parse_colour("#12"), None);
    }
}
