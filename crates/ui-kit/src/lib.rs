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

/// The app bar along the top edge, in the bar colour. It is dark in either theme, so what it
/// holds is drawn with the dark theme's colours; `add` gets those tokens.
pub fn top_bar<R>(
    ui: &mut egui::Ui,
    id: &str,
    tokens: &Tokens,
    add: impl FnOnce(&mut egui::Ui, &Tokens) -> R,
) -> R {
    let bar = Tokens {
        panel: tokens.bar,
        window: tokens.bar,
        ..Tokens::dark()
    };
    egui::Panel::top(id.to_owned())
        .frame(frame(&bar))
        .show(ui, |ui| {
            ui.style_mut().visuals = theme::visuals(&bar);
            add(ui, &bar)
        })
        .inner
}

/// An app bar button in the look of a document tab: unselected at rest (the label in the weak
/// text colour, no field), selected while `hot` (a rounded field, the label bold in the text
/// colour), never outlined. The width is the bold label's, so nothing moves.
fn bar_look<'a>(ui: &egui::Ui, label: &str, hot: bool, tokens: &Tokens) -> egui::Button<'a> {
    let bold = egui::FontId::new(14.0, bold_family());
    let width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), bold.clone(), tokens.text)
        .size()
        .x;
    let (text, fill) = if hot {
        (
            egui::RichText::new(label).font(bold).color(tokens.text),
            tokens.grid,
        )
    } else {
        (
            egui::RichText::new(label)
                .size(14.0)
                .color(tokens.text_weak),
            egui::Color32::TRANSPARENT,
        )
    };
    egui::Button::new(text)
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .corner_radius(8.0)
        .min_size(egui::vec2(width + 24.0, 30.0))
}

/// Whether the bar item was hovered (or open) last frame: its look is chosen before it exists.
fn bar_hot(ui: &egui::Ui, label: &str) -> (egui::Id, bool) {
    let key = egui::Id::unique(("ui-kit-bar-item", label));
    (key, ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false))
}

fn remember_hot(ui: &egui::Ui, key: egui::Id, was: bool, now: bool) {
    if now != was {
        ui.data_mut(|d| d.insert_temp(key, now));
        ui.ctx().request_repaint();
    }
}

/// A menu in the app bar, in the look of a document tab (see [`bar_button`]); selected while
/// hovered or open.
pub fn bar_menu<R>(
    ui: &mut egui::Ui,
    title: &str,
    tokens: &Tokens,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let (key, hot) = bar_hot(ui, title);
    let button = bar_look(ui, title, hot, tokens);
    let (response, inner) = egui::containers::menu::MenuButton::from_button(button).ui(ui, add);
    remember_hot(ui, key, hot, response.hovered() || inner.is_some());
    inner.map(|i| i.inner)
}

/// A button in the app bar in the look of a document tab: unselected at rest, selected while
/// hovered, never outlined. True when clicked.
pub fn bar_button(ui: &mut egui::Ui, label: &str, tokens: &Tokens) -> bool {
    let (key, hot) = bar_hot(ui, label);
    let response = ui.add(bar_look(ui, label, hot, tokens));
    remember_hot(ui, key, hot, response.hovered());
    response.clicked()
}

/// What happened to a document tab this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabClick {
    pub select: bool,
    pub close: bool,
}

/// A document tab in the app bar. Unselected: the name in the weak text colour on the bar.
/// Hovered or selected: a rounded field behind it, the name in the text colour (bold when
/// selected) and its close button, which gets a field of its own under the pointer.
/// `divider` draws a thin line before the tab.
pub fn doc_tab(
    ui: &mut egui::Ui,
    name: &str,
    selected: bool,
    divider: bool,
    close_tip: &str,
    tokens: &Tokens,
) -> TabClick {
    const HEIGHT: f32 = 30.0;
    const PAD: f32 = 12.0;
    const CLOSE: f32 = 20.0;
    let font = if selected {
        egui::FontId::new(14.0, bold_family())
    } else {
        egui::FontId::proportional(14.0)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font, tokens.text);
    if divider {
        let (line, _) = ui.allocate_exact_size(egui::vec2(1.0, HEIGHT), egui::Sense::hover());
        ui.painter().vline(
            line.center().x,
            line.y_range().shrink(7.0),
            egui::Stroke::new(1.0, tokens.grid_major),
        );
    }
    // Room for the close button is always kept, so tabs do not jump when it appears.
    let width = PAD + galley.size().x + 6.0 + CLOSE + PAD * 0.5;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::click());
    let close_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - PAD * 0.5 - CLOSE / 2.0, rect.center().y),
        egui::vec2(CLOSE, CLOSE),
    );
    let close = ui
        .interact(close_rect, response.id.with("close"), egui::Sense::click())
        .on_hover_text(close_tip);
    let hovered = response.hovered() || close.hovered();
    let painter = ui.painter();
    if selected || hovered {
        painter.rect_filled(rect, 8.0, tokens.grid);
    }
    let ink = if selected || hovered {
        tokens.text
    } else {
        tokens.text_weak
    };
    let text_pos = egui::pos2(rect.left() + PAD, rect.center().y - galley.size().y / 2.0);
    painter.galley_with_override_text_color(text_pos, galley, ink);
    if selected || hovered {
        if close.hovered() {
            painter.rect_filled(close_rect, 5.0, tokens.grid_major);
        }
        let c = close_rect.center();
        let h = 4.5;
        let stroke = egui::Stroke::new(1.5, ink);
        painter.line_segment([c + egui::vec2(-h, -h), c + egui::vec2(h, h)], stroke);
        painter.line_segment([c + egui::vec2(-h, h), c + egui::vec2(h, -h)], stroke);
    }
    TabClick {
        select: response.clicked() && !close.hovered(),
        close: close.clicked(),
    }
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

/// One card of a column as it was drawn last frame.
#[derive(Clone, Debug, PartialEq)]
struct Rec {
    key: String,
    /// The content height that shows all of it.
    natural: f32,
    /// The content height it had.
    content: f32,
    /// Header, footer, margins and lines: the card without its content.
    chrome: f32,
    maximized: bool,
    collapsed: bool,
    rect: egui::Rect,
}

/// The smallest content height a splitter leaves a card.
const MIN_SPLIT: f32 = 24.0;

/// The panel manager of a column: what its cards measured last frame, and the content heights the
/// user gave them with the splitters between them.
#[derive(Clone, Debug, Default, PartialEq)]
struct Manager {
    recs: Vec<Rec>,
    /// The gaps, and anything in the column that is not a card.
    rigid: f32,
    /// How tall the column was.
    used: f32,
    user: Vec<(String, f32)>,
}

impl Manager {
    fn user(&self, key: &str) -> Option<f32> {
        self.user.iter().find(|(k, _)| k == key).map(|(_, h)| *h)
    }

    fn set_user(&mut self, key: &str, height: Option<f32>) {
        self.user.retain(|(k, _)| k != key);
        if let Some(h) = height {
            self.user.push((key.to_owned(), h));
        }
    }

    /// The content height of each open card in a column `height` tall: each its whole content
    /// (or the height the user gave it) while that fits, otherwise the room shared out evenly.
    fn caps(&self, height: f32) -> Vec<(String, f32)> {
        let open: Vec<&Rec> = self.recs.iter().filter(|r| !r.collapsed).collect();
        let chrome: f32 = self.recs.iter().map(|r| r.chrome).sum();
        let wants: Vec<f32> = open
            .iter()
            .map(|r| {
                if r.maximized {
                    f32::INFINITY
                } else {
                    self.user(&r.key).unwrap_or(r.natural)
                }
            })
            .collect();
        let caps = share(height - self.rigid - chrome, &wants);
        open.iter()
            .zip(caps)
            .map(|(r, cap)| (r.key.clone(), cap))
            .collect()
    }

    /// Drag the splitter below card `i` by `dy`. Growing takes the free room at the bottom of the
    /// column first, then the card `next` below; shrinking gives the room to `next` when the user
    /// had set its height, otherwise it lets the column share it out.
    fn drag(&mut self, i: usize, next: Option<usize>, dy: f32, spare: f32) {
        let a = self.recs[i].content;
        let mut change = dy.max(MIN_SPLIT.min(a) - a);
        if change > 0.0 {
            let from_spare = change.min(spare.max(0.0));
            let mut from_next = 0.0;
            if let Some(j) = next {
                let b = self.recs[j].content;
                from_next = (change - from_spare).min((b - MIN_SPLIT).max(0.0));
                if from_next > 0.0 {
                    self.recs[j].content = b - from_next;
                    let key = self.recs[j].key.clone();
                    self.set_user(&key, Some(b - from_next));
                }
            }
            change = from_spare + from_next;
        } else if let Some(j) = next {
            let key = self.recs[j].key.clone();
            if let Some(b) = self.user(&key) {
                self.recs[j].content -= change;
                self.set_user(&key, Some(b - change));
            }
        }
        self.recs[i].content = a + change;
        let key = self.recs[i].key.clone();
        self.set_user(&key, Some(a + change));
    }
}

/// The column being laid out: the content height each card gets, and what the cards measure.
#[derive(Clone, Debug, Default)]
struct Now {
    caps: Vec<(String, f32)>,
    recs: Vec<Rec>,
}

fn column_now_key() -> egui::Id {
    egui::Id::unique("ui-kit-column-now")
}

/// Share `free` height among contents that want `wants`: none gets more than it wants, and when
/// the room is short the rest is split evenly.
fn share(free: f32, wants: &[f32]) -> Vec<f32> {
    let mut order: Vec<usize> = (0..wants.len()).collect();
    order.sort_by(|a, b| wants[*a].total_cmp(&wants[*b]));
    let mut out = vec![0.0; wants.len()];
    let mut left = free.max(0.0);
    for (k, i) in order.iter().enumerate() {
        let even = left / (wants.len() - k) as f32;
        out[*i] = wants[*i].min(even);
        left -= out[*i];
    }
    out
}

/// Rounded to half a point, so a column that has settled stops asking for frames.
fn round(v: f32) -> f32 {
    if v.is_finite() {
        (v * 2.0).round() / 2.0
    } else {
        v
    }
}

/// Whether `ui` is inside a column (and its manager lays the cards out).
fn in_column(ui: &egui::Ui) -> bool {
    ui.data(|d| d.get_temp::<Option<Now>>(column_now_key()))
        .flatten()
        .is_some()
}

/// Inside a column: the content height of the card `key`.
fn column_cap(ui: &egui::Ui, key: &str) -> Option<f32> {
    ui.data(|d| d.get_temp::<Option<Now>>(column_now_key()))
        .flatten()
        .and_then(|now| now.caps.iter().find(|(k, _)| k == key).map(|(_, cap)| *cap))
}

/// Inside a column: tell its manager what a card measured.
fn column_measure(ui: &egui::Ui, rec: Rec) {
    ui.data_mut(|d| {
        if let Some(now) = d
            .get_temp_mut_or_default::<Option<Now>>(column_now_key())
            .as_mut()
        {
            now.recs.push(rec);
        }
    });
}

/// The splitters in the gaps below the open cards of a column: dragging one moves height between
/// the card above and the one below (or the free room); a double click lets both fit again.
fn splitters(
    ui: &mut egui::Ui,
    id: &str,
    manager: &mut Manager,
    height: f32,
    tokens: &Tokens,
    tip: &str,
) {
    let open: Vec<usize> = (0..manager.recs.len())
        .filter(|i| !manager.recs[*i].collapsed)
        .collect();
    let spare = height - manager.used;
    for (n, i) in open.iter().enumerate() {
        let rect = manager.recs[*i].rect;
        let strip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 14.0, rect.bottom() + 1.0),
            egui::pos2(rect.right() - 14.0, rect.bottom() + GAP - 1.0),
        );
        let key = manager.recs[*i].key.clone();
        let handle = edge_handle(ui, &format!("{id}-split-{key}"), strip, false, tokens, tip);
        let next = open.get(n + 1).copied();
        if handle.double_clicked() {
            manager.set_user(&key, None);
            if let Some(j) = next {
                let below = manager.recs[j].key.clone();
                manager.set_user(&below, None);
            }
        } else if handle.dragged() {
            manager.drag(*i, next, handle.drag_delta().y, spare);
        }
    }
}

/// A column of panel cards over the canvas, `GAP` points from the edges of `bounds`. All cards in it
/// are `width` wide; its inner edge can be dragged to change that. It never scrolls: its panels
/// share its height, each fits its content while there is room, and the bodies scroll instead.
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
            // The manager lays the cards out by what they measured last frame.
            let key = egui::Id::unique(("ui-kit-column", id));
            let mut manager: Manager = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            let before = manager.clone();
            splitters(ui, id, &mut manager, inner.height(), tokens, tip);
            let caps = manager.caps(inner.height());
            let now_key = column_now_key();
            ui.data_mut(|d| {
                d.insert_temp(
                    now_key,
                    Some(Now {
                        caps,
                        recs: Vec::new(),
                    }),
                );
            });
            let top = ui.cursor().top();
            let out = add(ui);
            let used = ui.min_rect().bottom() - top;
            let now = ui
                .data_mut(|d| d.remove_temp::<Option<Now>>(now_key))
                .flatten()
                .unwrap_or_default();
            let cards: f32 = now.recs.iter().map(|r| r.rect.height()).sum();
            manager.rigid = round(used - cards);
            manager.used = round(used);
            manager.recs = now.recs;
            let keys: Vec<String> = manager.recs.iter().map(|r| r.key.clone()).collect();
            manager.user.retain(|(k, _)| keys.contains(k));
            if manager != before {
                ui.ctx().request_repaint();
            }
            ui.data_mut(|d| d.insert_temp(key, manager));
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

fn panel_body_key() -> egui::Id {
    egui::Id::unique("ui-kit-panel-body")
}

/// Inside a panel's content: its height when it has one (in a column, resized or maximized),
/// `None` while it fits what it holds. Content that fills the panel sizes itself from this.
pub fn panel_body_height(ui: &egui::Ui) -> Option<f32> {
    ui.data(|d| d.get_temp::<Option<f32>>(panel_body_key()))
        .flatten()
}

fn panel_natural_key() -> egui::Id {
    egui::Id::unique("ui-kit-panel-natural")
}

/// Inside a panel's content: content that fills the height it is given (a log) says how tall it
/// would like to be. Other content is measured.
pub fn panel_natural(ui: &egui::Ui, height: f32) {
    ui.data_mut(|d| d.insert_temp(panel_natural_key(), Some(height)));
}

/// The part of a panel its `add` is asked to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The middle; it scrolls when the panel is shorter.
    Content,
    /// A fixed strip at the bottom (for buttons); nothing drawn, no footer.
    Footer,
}

/// How a card is laid out.
struct Card<'a> {
    key: &'a str,
    collapsed: bool,
    maximized: bool,
    /// The content height the user set on a floating card.
    height: Option<f32>,
    shadow: bool,
}

/// A card: header at the top, the content, the footer at the bottom. In a column its manager gives
/// the content its height; elsewhere it fits the room left, or takes the height the user set. The
/// content scrolls when it is taller. Returns the card's rectangle and its content height.
fn card(
    ui: &mut egui::Ui,
    s: &Card,
    tokens: &Tokens,
    header: impl FnOnce(&mut egui::Ui),
    add: &mut dyn FnMut(&mut egui::Ui, Part),
) -> (egui::Rect, f32) {
    let room = ui.available_height();
    let docked = in_column(ui);
    let cap = column_cap(ui, s.key);
    let footer_key = egui::Id::unique(("ui-kit-footer", s.key));
    let footer_last: f32 = ui.data(|d| d.get_temp(footer_key)).unwrap_or(0.0);
    let mut card = egui::Frame::new()
        .fill(tokens.panel)
        .stroke(egui::Stroke::new(1.0, tokens.grid_major))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::same(MARGIN as i8));
    if s.shadow {
        card = card.shadow(egui::Shadow {
            offset: [0, 3],
            blur: 14,
            spread: 0,
            color: egui::Color32::from_black_alpha(if tokens.dark { 120 } else { 50 }),
        });
    }
    let (mut content, mut natural) = (0.0, 0.0);
    let shown = card.show(ui, |ui| {
        ui.set_width(ui.available_width());
        header(ui);
        if s.collapsed {
            return;
        }
        ui.separator();
        let head = ui.min_rect().height();
        let most = (room - head - footer_last - 2.0 * MARGIN - 6.0).max(MIN_BODY);
        let exact = match cap {
            Some(c) => Some(c),
            None if s.maximized => Some(most),
            // A card new to the column fits until its manager has measured it.
            None if docked => None,
            None => s.height.map(|h| h.max(MIN_BODY).min(most)),
        };
        let scroll = egui::ScrollArea::vertical().id_salt(("ui-kit-content", s.key));
        let scroll = match exact {
            Some(h) => scroll
                .max_height(h)
                .min_scrolled_height(h)
                .auto_shrink([false, false]),
            None => scroll.max_height(most).auto_shrink([false, true]),
        };
        ui.data_mut(|d| {
            d.insert_temp(panel_body_key(), exact);
            d.insert_temp::<Option<f32>>(panel_natural_key(), None);
        });
        let out = scroll.show(ui, |ui| add(ui, Part::Content));
        let wish = ui.data_mut(|d| {
            d.insert_temp::<Option<f32>>(panel_body_key(), None);
            d.remove_temp::<Option<f32>>(panel_natural_key()).flatten()
        });
        content = out.inner_rect.height();
        natural = wish.unwrap_or(out.content_size.y);

        // The footer, below a line across the card.
        let top = ui.cursor().top();
        if footer_last > 0.0 {
            ui.add_space(8.0);
        }
        let drawn = ui.scope(|ui| add(ui, Part::Footer)).response.rect;
        let footer = if drawn.height() > 0.5 {
            let full = ui.max_rect();
            ui.painter().hline(
                (full.min.x - MARGIN)..=(full.max.x + MARGIN),
                drawn.top() - 6.0,
                egui::Stroke::new(1.0, tokens.grid_major),
            );
            ui.cursor().top() - top
        } else {
            0.0
        };
        if (footer - footer_last).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(footer_key, footer));
            ui.ctx().request_repaint();
        }
    });
    let rect = shown.response.rect;
    column_measure(
        ui,
        Rec {
            key: s.key.to_owned(),
            natural: round(natural),
            content: round(content),
            chrome: round(rect.height() - content),
            maximized: s.maximized,
            collapsed: s.collapsed,
            rect,
        },
    );
    (rect, content)
}

/// One panel card in the style of solidcraft's workspace panels: rounded, outlined and shadowed,
/// with a header (grip, title, a menu to collapse, maximize, dock, float or close, and a collapse
/// arrow), the content and a footer, both drawn by `add`. In a column its manager sizes it; a
/// floating one can be given a height at its bottom edge (double-click fits the content again).
pub fn panel(
    ui: &mut egui::Ui,
    title: &str,
    state: &mut PanelState,
    text: &PanelText,
    tokens: &Tokens,
    mut add: impl FnMut(&mut egui::Ui, Part),
) {
    let docked = in_column(ui);
    let s = Card {
        key: title,
        collapsed: state.collapsed,
        maximized: state.maximized,
        height: state.height,
        shadow: true,
    };
    let header = |ui: &mut egui::Ui| {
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
    };
    let (card, content) = card(ui, &s, tokens, header, &mut add);
    if docked || state.collapsed {
        return;
    }
    let strip = egui::Rect::from_min_max(
        egui::pos2(card.left() + 14.0, card.bottom() - 4.0),
        egui::pos2(card.right() - 14.0, card.bottom() + 4.0),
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
        state.height = Some((content + handle.drag_delta().y).max(MIN_BODY));
        state.maximized = false;
    }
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

/// The height of a ribbon tool: icon, then the caption with 4 pt of padding above and below.
const RIBBON_CELL: f32 = 56.0;
/// The ribbon card's padding: left and right, top and bottom.
const RIBBON_PAD: egui::Vec2 = egui::vec2(8.0, 6.0);
/// The height of a ribbon section's caption line below its tools.
const RIBBON_CAPTION: f32 = 16.0;
/// The ribbon card's height: its padding, the tools, the gap and the section caption.
pub const RIBBON_HEIGHT: f32 = 2.0 * RIBBON_PAD.y + RIBBON_CELL + 2.0 + RIBBON_CAPTION;
/// The switcher card is as tall as the ribbon beside it.
pub const SWITCHER_HEIGHT: f32 = RIBBON_HEIGHT;
pub const SWITCHER_WIDTH: f32 = 140.0;
/// Between the switcher (or ribbon) and the panels below: the gap beside them.
pub const TOP_GAP: f32 = GAP;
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
                        // Wide enough for the longest title or description, never narrower.
                        let painter = ui.painter();
                        let text = entries
                            .iter()
                            .flat_map(|e| {
                                [
                                    painter.layout_no_wrap(
                                        e.title.to_owned(),
                                        egui::FontId::new(15.0, bold_family()),
                                        tokens.text,
                                    ),
                                    painter.layout_no_wrap(
                                        e.detail.to_owned(),
                                        egui::FontId::proportional(13.0),
                                        tokens.text_weak,
                                    ),
                                ]
                            })
                            .map(|g| g.size().x)
                            .fold(0.0_f32, f32::max);
                        // 20 pt before the text (bar and indent), 16 pt after it.
                        ui.set_width(SWITCHER_LIST_WIDTH.max(text + 36.0));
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
            // As tall as the other fields (a button takes its height from this).
            ui.spacing_mut().interact_size.y = 28.0;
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

/// An RGB triple as a colour.
pub fn rgb(c: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(c[0], c[1], c[2])
}

/// The outline of a colour swatch: the dark ink of the icon set, in every theme.
const SWATCH_OUTLINE: egui::Color32 = egui::Color32::from_rgb(0x1f, 0x20, 0x21);

/// A small square of `rgb` with a fine dark outline, as wide as a line of text is high.
pub fn op_swatch(ui: &mut egui::Ui, rgb: [u8; 3]) -> egui::Response {
    let side = 14.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    paint_swatch(ui.painter(), rect, rgb);
    response
}

fn paint_swatch(painter: &egui::Painter, rect: egui::Rect, rgb: [u8; 3]) {
    let fill = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    painter.rect_filled(rect, 3.0, fill);
    swatch_outline(painter, rect);
}

/// Centred on the edge, so no fill shows outside the line where the corners are anti-aliased.
fn swatch_outline(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(1.5, SWATCH_OUTLINE),
        egui::StrokeKind::Middle,
    );
}

/// A colour typed as `#rrggbb`, with a swatch of what it reads as beside it (none while the
/// text is not a colour yet). True when the text changed.
pub fn colour_in(ui: &mut egui::Ui, label: &str, text: &mut String) -> bool {
    let width = field_width(ui);
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let side = 28.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
            if let Some(rgb) = hex_rgb(text) {
                paint_swatch(ui.painter(), rect.shrink(2.0), rgb);
            } else {
                ui.painter().rect_stroke(
                    rect.shrink(2.0),
                    3.0,
                    egui::Stroke::new(1.5, ui.visuals().weak_text_color()),
                    egui::StrokeKind::Middle,
                );
            }
            field_style(ui);
            let field = (width - side - ui.spacing().item_spacing.x).max(60.0);
            let edit = egui::TextEdit::singleline(text)
                .font(egui::TextStyle::Monospace)
                .char_limit(7)
                .align(egui::Align2::CENTER_CENTER);
            ui.add_sized([field, 28.0], edit).changed()
        })
        .inner
    })
    .inner
}

/// `#rrggbb` (the `#` may be left out) as RGB.
fn hex_rgb(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim();
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// A one-line input the full width of the card, in a fixed-width font, for typed commands.
/// True when Enter was pressed in it; the focus stays so the next command can follow.
pub fn command_in(ui: &mut egui::Ui, text: &mut String, hint: &str, enabled: bool) -> bool {
    field_style(ui);
    let edit = egui::TextEdit::singleline(text)
        .hint_text(hint)
        .font(egui::TextStyle::Monospace);
    let response = ui.add_enabled_ui(enabled, |ui| {
        ui.add_sized([ui.available_width(), 28.0], edit)
    });
    let response = response.inner;
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if entered {
        response.request_focus();
    }
    entered
}

/// Lines of text in a fixed-width font, scrolled to the newest, `height` tall.
pub fn log_view<'a>(
    ui: &mut egui::Ui,
    lines: impl Iterator<Item = (&'a str, egui::Color32)>,
    height: f32,
    tokens: &Tokens,
) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    ui.painter().rect(
        rect,
        8.0,
        tokens.panel,
        egui::Stroke::new(1.0, tokens.grid_major),
        egui::StrokeKind::Inside,
    );
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(8.0)));
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(&mut inner, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (text, colour) in lines {
                ui.label(
                    egui::RichText::new(text)
                        .monospace()
                        .size(12.0)
                        .color(colour),
                );
            }
        });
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

/// A read-only value under its label, the full width of the card and centred: for values too
/// long to sit beside the label.
pub fn value_below(ui: &mut egui::Ui, label: &str, text: &str, tokens: &Tokens) {
    ui.label(label);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), egui::Sense::hover());
    ui.painter().rect(
        rect,
        8.0,
        tokens.panel,
        egui::Stroke::new(1.0, tokens.grid_major),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(14.0),
        tokens.text,
    );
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

/// The header of a card: its title and a close mark. True when the mark was clicked.
fn card_header(ui: &mut egui::Ui, title: &str, close_tip: &str, tokens: &Tokens) -> bool {
    ui.horizontal(|ui| {
        ui.label(bold(title).size(15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            icon_button(ui, Icon::Close, true, close_tip, tokens).clicked()
        })
        .inner
    })
    .inner
}

/// A card with a title and a close mark around `body`, which scrolls when the column is short.
/// True when the mark was clicked.
pub fn card_panel(
    ui: &mut egui::Ui,
    title: &str,
    close_tip: &str,
    tokens: &Tokens,
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut body = Some(body);
    card_panel_parts(ui, title, close_tip, tokens, |ui, part| {
        if let (Part::Content, Some(body)) = (part, body.take()) {
            body(ui);
        }
    })
}

/// Like [`card_panel`], with a footer: `add` draws the content and the footer.
pub fn card_panel_parts(
    ui: &mut egui::Ui,
    title: &str,
    close_tip: &str,
    tokens: &Tokens,
    mut add: impl FnMut(&mut egui::Ui, Part),
) -> bool {
    let mut closed = false;
    let s = Card {
        key: title,
        collapsed: false,
        maximized: false,
        height: None,
        shadow: false,
    };
    card(
        ui,
        &s,
        tokens,
        |ui| closed = card_header(ui, title, close_tip, tokens),
        &mut |ui, part| {
            ui.spacing_mut().item_spacing.y = 10.0;
            add(ui, part);
        },
    );
    closed
}

/// A card with a title and a close mark, a body that scrolls when the column is short, and
/// Cancel / OK in its footer.
pub fn card_dialog(
    ui: &mut egui::Ui,
    title: &str,
    ok_enabled: bool,
    labels: (&str, &str),
    tokens: &Tokens,
    body: impl FnOnce(&mut egui::Ui),
) -> Verdict {
    let mut verdict = Verdict::Open;
    let mut closed = false;
    let mut body = Some(body);
    let s = Card {
        key: title,
        collapsed: false,
        maximized: false,
        height: None,
        shadow: false,
    };
    card(
        ui,
        &s,
        tokens,
        |ui| closed = card_header(ui, title, labels.0, tokens),
        &mut |ui, part| match part {
            Part::Content => {
                if let Some(body) = body.take() {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    body(ui);
                }
            }
            Part::Footer => {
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
            }
        },
    );
    if closed {
        verdict = Verdict::Cancel;
    }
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
            // Exactly `RIBBON_HEIGHT` tall, like the switcher beside it.
            let width = (bounds.right() - GAP - origin.x).max(0.0);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(width, RIBBON_HEIGHT), egui::Sense::hover());
            ui.painter().rect(
                rect,
                4.0,
                tokens.panel,
                egui::Stroke::new(1.0, tokens.grid_major),
                egui::StrokeKind::Inside,
            );
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(RIBBON_PAD)));
            inner.spacing_mut().item_spacing.y = 2.0;
            add(&mut inner);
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
    ribbon_section_enabled(ui, caption, tools, &[], active.as_slice(), tokens)
}

/// Like [`ribbon_section`]; a tool whose entry in `enabled` is false is dimmed and inert, and
/// several tools can be active at once.
pub fn ribbon_section_enabled(
    ui: &mut egui::Ui,
    caption: &str,
    tools: &[(Icon, &str)],
    enabled: &[bool],
    active: &[usize],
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
                let (rect, response) = ui.allocate_exact_size(egui::vec2(72.0, RIBBON_CELL), sense);
                let on = active.contains(&n) && usable;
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
                // Selected, the caption steps back (25 % transparent); the frame shows the choice.
                let colour = if !usable {
                    tokens.text_weak.gamma_multiply(0.5)
                } else if on {
                    tokens.text.gamma_multiply(0.75)
                } else {
                    tokens.text
                };
                let mark = egui::Rect::from_center_size(
                    rect.center_top() + egui::vec2(0.0, 18.0),
                    egui::vec2(22.0, 22.0),
                );
                let drawn = if usable {
                    paint_svg_icon(ui, rect, *icon)
                } else {
                    paint_svg_icon_dimmed(ui, rect, *icon)
                };
                if !drawn {
                    draw_icon(ui.painter(), mark, *icon, egui::Stroke::new(1.6, colour));
                }
                ui.painter().text(
                    // 4 pt more room above and below the caption than the icon alone would leave.
                    rect.center_bottom() - egui::vec2(0.0, 13.0),
                    egui::Align2::CENTER_CENTER,
                    name,
                    egui::FontId::new(11.5, ribbon_family()),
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
            egui::vec2(width, RIBBON_CAPTION),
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

/// The name in a list or tree row, set like a ribbon caption: 11.5 pt in the ribbon face, and
/// 25 % transparent when selected (the row's fill shows the choice).
pub fn tree_label(text: &str, selected: bool, tokens: &Tokens) -> egui::RichText {
    let colour = if selected {
        tokens.text.gamma_multiply(0.75)
    } else {
        tokens.text
    };
    egui::RichText::new(text)
        .font(egui::FontId::new(11.5, ribbon_family()))
        .color(colour)
}

const FIELD_WIDTH: f32 = 120.0;

/// An input field: dark, rounded, a quiet border, and an accent border while hovered or focused.
fn field_style(ui: &mut egui::Ui) {
    let (fill, accent, border) = {
        let v = ui.visuals();
        (
            v.text_edit_bg_color(),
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
/// Noto Sans KR Regular, cut down to Latin characters, for the ribbon captions.
const RIBBON: &[u8] = include_bytes!("../assets/fonts/NotoSansKR-Regular-Latin.otf");

fn ribbon_family() -> egui::FontFamily {
    egui::FontFamily::Name("ribbon".into())
}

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
    fonts.font_data.insert(
        "noto-sans-kr".into(),
        std::sync::Arc::new(egui::FontData::from_static(RIBBON)),
    );
    // Characters the cut-down face lacks fall back to the normal text faces.
    let mut ribbon = vec!["noto-sans-kr".to_owned()];
    ribbon.extend(
        fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    fonts.families.insert(ribbon_family(), ribbon);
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
pub fn swatch(ui: &mut egui::Ui, colour: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    match parse_colour(colour) {
        Some(rgb) => paint_swatch(ui.painter(), rect, rgb),
        None => swatch_outline(ui.painter(), rect),
    }
}

/// The ribbon's drawn icons (designed at 96 dpi, so one SVG unit is one point), shown in the
/// colours they were designed in.
fn svg_source(icon: Icon) -> Option<&'static str> {
    Some(match icon {
        Icon::Draw => include_str!("../assets/icons/draw.svg"),
        Icon::Fill => include_str!("../assets/icons/fill.svg"),
        Icon::Cut => include_str!("../assets/icons/cut.svg"),
        Icon::Raster => include_str!("../assets/icons/raster.svg"),
        Icon::Plug => include_str!("../assets/icons/connection.svg"),
        Icon::Jog => include_str!("../assets/icons/jog.svg"),
        Icon::Play => include_str!("../assets/icons/simulate.svg"),
        Icon::Run => include_str!("../assets/icons/run.svg"),
        Icon::Terminal => include_str!("../assets/icons/terminal.svg"),
        Icon::Save => include_str!("../assets/icons/file.svg"),
        Icon::Undo => include_str!("../assets/icons/undo.svg"),
        Icon::Redo => include_str!("../assets/icons/redo.svg"),
        Icon::Eye => include_str!("../assets/icons/visible.svg"),
        Icon::EyeOff => include_str!("../assets/icons/invisible.svg"),
        _ => return None,
    })
}

/// The largest side of a ribbon icon, in points, before [`SVG_SCALE`].
const SVG_SIDE: f32 = 28.0;

/// The ribbon icons are shown at 80 % of their designed size.
const SVG_SCALE: f32 = 0.8;

/// An icon rendered `px` pixels on its longest side.
fn render_svg(source: &str, px: u32) -> Option<egui::ColorImage> {
    let tree = resvg::usvg::Tree::from_str(source, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let longest = size.width().max(size.height());
    if !(longest.is_finite() && longest > 0.0) || px == 0 || px > 1024 {
        return None;
    }
    let scale = px as f32 / longest;
    let w = (size.width() * scale).ceil().max(1.0) as u32;
    let h = (size.height() * scale).ceil().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(egui::ColorImage::from_rgba_premultiplied(
        [w as usize, h as usize],
        pixmap.data(),
    ))
}

/// The icon's natural size in points, at most [`SVG_SIDE`] on its longest side, times `scale`.
fn svg_points(source: &str, scale: f32) -> Option<egui::Vec2> {
    let tree = resvg::usvg::Tree::from_str(source, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let longest = size.width().max(size.height());
    if !(longest.is_finite() && longest > 0.0) {
        return None;
    }
    let k = (SVG_SIDE / longest).min(1.0) * scale;
    Some(egui::vec2(size.width() * k, size.height() * k))
}

/// Paint an icon's SVG centred on `centre` at `scale` of its natural size; false when it has
/// none or it fails to render.
fn paint_svg(
    ui: &egui::Ui,
    centre: egui::Pos2,
    icon: Icon,
    scale: f32,
    tint: egui::Color32,
) -> bool {
    let Some(source) = svg_source(icon) else {
        return false;
    };
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let key = egui::Id::unique((
        "ui-kit-svg-icon",
        icon as u8,
        scale.to_bits(),
        ppp.to_bits(),
    ));
    let cached = ctx.data(|d| d.get_temp::<(egui::TextureHandle, egui::Vec2)>(key));
    let (texture, size) = match cached {
        Some(t) => t,
        None => {
            let Some(size) = svg_points(source, scale) else {
                return false;
            };
            let px = (size.x.max(size.y) * ppp).round() as u32;
            let Some(image) = render_svg(source, px) else {
                return false;
            };
            let t = ctx.load_texture("ui-kit-svg-icon", image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(key, (t.clone(), size)));
            (t, size)
        }
    };
    let rect = egui::Rect::from_center_size(centre, size);
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture.id(), rect, uv, tint);
    true
}

/// A ribbon tool's icon above its caption.
fn paint_svg_icon(ui: &egui::Ui, cell: egui::Rect, icon: Icon) -> bool {
    let centre = cell.center_top() + egui::vec2(0.0, 18.0);
    paint_svg(ui, centre, icon, SVG_SCALE, egui::Color32::WHITE)
}

/// A tool that cannot be used: the whole icon, fills too, at half strength.
fn paint_svg_icon_dimmed(ui: &egui::Ui, cell: egui::Rect, icon: Icon) -> bool {
    let centre = cell.center_top() + egui::vec2(0.0, 18.0);
    let half = egui::Color32::WHITE.gamma_multiply(0.5);
    paint_svg(ui, centre, icon, SVG_SCALE, half)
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
    Terminal,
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
    // Drawn icons (file, undo, redo) at their designed size; disabled at half strength. The eye
    // is drawn white and takes the text colour, so it shows in the light theme too.
    let base = if matches!(icon, Icon::Eye | Icon::EyeOff) {
        tokens.text
    } else {
        egui::Color32::WHITE
    };
    let tint = if enabled {
        base
    } else {
        base.gamma_multiply(0.5)
    };
    if !paint_svg(ui, rect.center(), icon, 1.0, tint) {
        draw_icon(
            ui.painter(),
            rect.shrink(7.0),
            icon,
            egui::Stroke::new(1.6, ink),
        );
    }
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
        Icon::Terminal => {
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            let k = h * 0.35;
            let at = c + egui::vec2(-h * 0.45, -h * 0.1);
            painter.line_segment([at + egui::vec2(-k, -k), at], stroke);
            painter.line_segment([at, at + egui::vec2(-k, k)], stroke);
            let y = c.y + h * 0.4;
            painter.line_segment([egui::pos2(c.x, y), egui::pos2(c.x + h * 0.55, y)], stroke);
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

/// The app icon for the dock, the window and the macOS app: `ui-kit/assets/icon.svg`, shipped
/// as `icon.png` (rendered from that SVG at 1024 px).
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

/// The app's mark without a backdrop, for the app bar: `ui-kit/assets/mark.svg`.
const MARK_SVG: &str = include_str!("../assets/mark.svg");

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

/// The app's mark at `side` points, rendered sharp for the screen's pixel density.
pub fn brand(ui: &mut egui::Ui, side: f32) {
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let key = egui::Id::unique(("ui-kit-brand", side.to_bits(), ppp.to_bits()));
    let texture = match ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        Some(t) => t,
        None => {
            let Some(image) = render_svg(MARK_SVG, (side * ppp).round() as u32) else {
                return;
            };
            let t = ctx.load_texture("brand", image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(key, t.clone()));
            t
        }
    };
    ui.add(egui::Image::new((texture.id(), egui::vec2(side, side))));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_shares_its_height_by_what_the_panels_want() {
        // Room for all: each gets what it wants.
        assert_eq!(share(300.0, &[100.0, 50.0]), vec![100.0, 50.0]);
        // Short of room: the small one fits, the tall ones split the rest.
        assert_eq!(
            share(300.0, &[500.0, 50.0, 400.0]),
            vec![125.0, 50.0, 125.0]
        );
        // A maximized one takes all that is left.
        assert_eq!(share(300.0, &[f32::INFINITY, 80.0]), vec![220.0, 80.0]);
        assert_eq!(share(-10.0, &[40.0]), vec![0.0]);
    }

    fn card_rec(key: &str, natural: f32, content: f32) -> Rec {
        Rec {
            key: key.to_owned(),
            natural,
            content,
            chrome: 50.0,
            maximized: false,
            collapsed: false,
            rect: egui::Rect::NOTHING,
        }
    }

    #[test]
    fn the_manager_fits_the_cards_and_splitters_move_height_between_them() {
        let mut m = Manager {
            recs: vec![card_rec("a", 400.0, 200.0), card_rec("b", 400.0, 200.0)],
            rigid: 10.0,
            used: 510.0,
            user: Vec::new(),
        };
        // 510 tall: 100 for the headers, 10 for the gap, 400 shared evenly.
        assert_eq!(
            m.caps(510.0),
            vec![("a".to_owned(), 200.0), ("b".to_owned(), 200.0)]
        );
        // Dragging the splitter between them down by 50 moves 50 from b to a.
        m.drag(0, Some(1), 50.0, 0.0);
        assert_eq!(
            m.caps(510.0),
            vec![("a".to_owned(), 250.0), ("b".to_owned(), 150.0)]
        );
        // And back up: b gets it again.
        m.drag(0, Some(1), -80.0, 0.0);
        assert_eq!(
            m.caps(510.0),
            vec![("a".to_owned(), 170.0), ("b".to_owned(), 230.0)]
        );
        // A card never shrinks below the smallest a splitter leaves.
        m.drag(0, Some(1), -500.0, 0.0);
        assert_eq!(m.user("a"), Some(MIN_SPLIT));
    }

    #[test]
    fn every_ribbon_icon_renders_in_its_own_colours() {
        let all = [
            Icon::Draw,
            Icon::Fill,
            Icon::Cut,
            Icon::Raster,
            Icon::Plug,
            Icon::Jog,
            Icon::Play,
            Icon::Run,
            Icon::Terminal,
        ];
        for icon in all {
            let source = svg_source(icon).unwrap_or_default();
            let size = svg_points(source, SVG_SCALE).unwrap_or_default();
            assert!(
                size.x > 8.0 && size.x <= SVG_SIDE && size.y <= SVG_SIDE,
                "{icon:?} {size:?}"
            );
            let image = render_svg(source, 56);
            assert!(image.is_some(), "{icon:?} did not render");
            let image = image
                .unwrap_or_else(|| egui::ColorImage::new([1, 1], vec![egui::Color32::TRANSPARENT]));
            assert!(image.pixels.iter().any(|p| p.a() > 0), "{icon:?} is empty");
            assert!(
                image
                    .pixels
                    .iter()
                    .any(|p| p.r() < 40 && p.g() < 40 && p.b() < 40 && p.a() == 255),
                "{icon:?} lost its #1F2021 outline"
            );
        }
        // The app bar's icons are white, for the dark bar.
        for icon in [Icon::Save, Icon::Undo, Icon::Redo] {
            let source = svg_source(icon).unwrap_or_default();
            let size = svg_points(source, 1.0).unwrap_or_default();
            assert!(size.x >= 14.0 && size.x <= 20.0, "{icon:?} {size:?}");
            let image = render_svg(source, 36)
                .unwrap_or_else(|| egui::ColorImage::new([1, 1], vec![egui::Color32::TRANSPARENT]));
            assert!(
                image
                    .pixels
                    .iter()
                    .any(|p| p.r() > 240 && p.g() > 240 && p.a() == 255),
                "{icon:?} is not white"
            );
        }
        for icon in [Icon::Eye, Icon::EyeOff] {
            let image = render_svg(svg_source(icon).unwrap_or_default(), 36);
            assert!(
                image.is_some_and(|i| i.pixels.iter().any(|p| p.a() > 0)),
                "{icon:?} did not render"
            );
        }
        assert!(svg_source(Icon::Close).is_none());
    }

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
