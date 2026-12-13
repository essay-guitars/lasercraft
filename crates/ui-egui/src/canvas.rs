use crate::layout::Workspace;
use crate::state::{ids_arg, Grabbed, State};
use doc::OperationKind;
use egui::{Color32, Pos2, Rect, Shape, Stroke, StrokeKind};
use theme::Tokens;
use toolpath::Move;
use viewport2d::{navigation, Camera};

/// The most segments drawn per frame; a dense raster stays responsive and just looks denser.
const MAX_SEGMENTS: usize = 150_000;

pub fn show(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let size = ui.available_size();
    let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
    let canvas = response.rect;
    if state.fit_next_frame {
        let (min, max) = state.bounds();
        state
            .camera
            .fit(min, max, [canvas.width(), canvas.height()], 24.0);
        state.fit_next_frame = false;
    }
    navigation::handle(ui, &response, canvas, &mut state.camera);
    interact(ui, &response, state);

    let cam = state.camera;
    let origin = canvas.center();
    let at = |w: [f64; 2]| -> Pos2 {
        let s = cam.to_screen(w);
        Pos2::new(origin.x + s[0], origin.y + s[1])
    };
    let painter = painter.with_clip_rect(canvas);

    grid(&painter, canvas, &cam, tokens);

    let ctx = ui.ctx().clone();
    let textures = state.image_textures(&ctx);
    let doc = &state.session.document;
    let work = Rect::from_two_pos(
        at([0.0, 0.0]),
        at([doc.machine.width_mm, doc.machine.height_mm]),
    );
    painter.rect_stroke(
        work,
        0.0,
        Stroke::new(1.5, tokens.work_area),
        StrokeKind::Middle,
    );

    let look = Look::new(state);
    let mut images: Vec<_> = doc
        .images
        .iter()
        .filter(|i| !doc.hidden.contains(&i.id))
        .collect();
    images.sort_by_key(|i| look.image_lit(i.id));
    for image in images {
        let corners = image.corners().map(at);
        let dim = look.dim_image(image.id);
        if let Some((_, id)) = textures.iter().find(|(k, _)| *k == image.id) {
            let mut mesh = egui::Mesh::with_texture(*id);
            let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
            for (pos, uv) in corners.iter().zip(uvs) {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: *pos,
                    uv: Pos2::new(uv[0], uv[1]),
                    color: dim(egui::Color32::WHITE),
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            painter.add(Shape::mesh(mesh));
        }
        painter.add(Shape::closed_line(
            corners.to_vec(),
            Stroke::new(1.0, dim(tokens.accent)),
        ));
        if look.boxes() && state.selected.len() > 1 && state.selected.contains(&image.id) {
            painter.add(Shape::closed_line(
                corners.to_vec(),
                Stroke::new(1.0, tokens.text_weak),
            ));
        }
    }

    // What is shown at full strength is drawn last, so nothing dimmed covers it.
    let mut items: Vec<&doc::Item> = doc
        .items
        .iter()
        .filter(|i| !doc.hidden.contains(&i.id))
        .collect();
    items.sort_by_key(|i| look.item_lit(i));
    for item in items {
        // The colour the artwork came with; the layer's colour when it has none.
        let own = || {
            doc.palette
                .iter()
                .find(|e| e.layer == item.layer)
                .and_then(|e| ui_kit::colour32(&e.colour))
                .unwrap_or_else(|| tokens.layer(item.layer))
        };
        let color = look.item_colour(item, own, tokens);
        for path in item.world_paths() {
            let mut pts: Vec<Pos2> = path.points.iter().map(|p| at([p.x, p.y])).collect();
            if path.closed {
                if let Some(first) = pts.first().copied() {
                    pts.push(first);
                }
            }
            painter.add(Shape::line(pts, Stroke::new(1.0, color)));
        }
        if look.boxes() && state.selected.len() > 1 && state.selected.contains(&item.id) {
            if let Some(corners) = item.corners() {
                let pts = corners.iter().map(|p| at([p.x, p.y])).collect();
                painter.add(Shape::closed_line(pts, Stroke::new(1.0, tokens.text_weak)));
            }
        }
    }
    if let Some(points) = state
        .selection_frame()
        .filter(|_| state.workspace == Workspace::Design)
        .and_then(|frame| handle_points(frame, &cam, origin))
    {
        let [a, b, c, d, rotate] = points;
        let outline = Stroke::new(1.0, tokens.accent);
        painter.add(Shape::closed_line(vec![a, b, c, d], outline));
        painter.line_segment([(c + d.to_vec2()) / 2.0, rotate], outline);
        for p in points {
            painter.circle_filled(p, HANDLE_RADIUS - 1.0, tokens.accent);
        }
    }
    if let Some((a, b)) = state.marquee {
        let band = Rect::from_two_pos(at(a), at(b));
        painter.rect_stroke(
            band,
            0.0,
            Stroke::new(1.0, tokens.accent),
            StrokeKind::Middle,
        );
    }

    let dt = f64::from(ui.input(|i| i.stable_dt));
    state.sim.advance(dt);
    if state.sim.active && state.sim.playing {
        ui.ctx().request_repaint();
    }
    let sim = state.sim;
    let powers: Vec<f64> = state
        .session
        .document
        .operations
        .iter()
        .map(|o| o.power_percent)
        .collect();
    // The toolpaths only matter once the job runs.
    let routes = if state.workspace == Workspace::Laser {
        state.toolpaths().map(<[_]>::to_vec)
    } else {
        Ok(Vec::new())
    };
    let tool_error = match routes {
        Ok(ops) => {
            draw_moves(
                &painter,
                &ops,
                &powers,
                &at,
                state.session.document.machine.start(),
                tokens,
                sim.active.then_some(sim.progress),
            );
            None
        }
        Err(e) => Some(e),
    };
    if let Some(e) = tool_error {
        state.failed = true;
        state.status = e;
    }

    // While the Run card is open, the frame the laser would trace: the box around the artwork.
    if state.workspace == Workspace::Laser && state.device == Some(crate::device::Tool::Run) {
        if let Some((lo, hi)) = state.session.document.bounds() {
            let r = Rect::from_two_pos(at([lo.x, lo.y]), at([hi.x, hi.y]));
            let ink = Stroke::new(1.5, tokens.accent);
            let corners = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ];
            for i in 0..4 {
                let edge = [corners[i], corners[(i + 1) % 4]];
                painter.extend(Shape::dashed_line(&edge, ink, 6.0, 4.0));
            }
        }
    }

    if let Some(w) = state.link.cursor(ui.ctx(), dt) {
        laser_cursor(&painter, at(w), tokens);
    }

    if state.session.document.items.is_empty() && state.session.document.images.is_empty() {
        painter.text(
            canvas.center(),
            egui::Align2::CENTER_CENTER,
            ui_text::t("canvas.hint"),
            egui::FontId::proportional(16.0),
            tokens.text_weak,
        );
    }
    if let Some(pos) = response.hover_pos() {
        let w = cam.to_world([pos.x - origin.x, pos.y - origin.y]);
        let m = &state.session.document.machine;
        painter.text(
            canvas.right_bottom() + egui::vec2(-8.0, -8.0),
            egui::Align2::RIGHT_BOTTOM,
            format!(
                "X {:.2}  Y {:.2} mm",
                m.origin.user_x(w[0], m.width_mm),
                m.origin.user_y(w[1], m.height_mm)
            ),
            egui::FontId::monospace(12.0),
            tokens.text_weak,
        );
    }
    crate::ruler::draw(
        &painter,
        canvas,
        &cam,
        &state.session.document.machine,
        tokens,
    );
}

/// The laser head as reported by the machine: a glowing dot inside a ring with a cross-hair.
/// How the artwork is coloured in the current workspace.
enum Look {
    /// Machine, Design and Laser: every path in the colour of its source file.
    Own,
    /// Program: each path in the colour of the operation that burns it, paths no operation burns
    /// in the text colour; while an operation is being set up, everything it does not burn at
    /// half strength, and otherwise everything not selected. The dimming shows the selection, so
    /// no boxes cover the shapes.
    Program {
        /// Every vector operation but the one being edited: layer (when it names no items), items,
        /// colour.
        assigned: Vec<(Option<u32>, Vec<u32>, Color32)>,
        selected: Vec<u32>,
        /// The operation being set up: whether it rasters images, its layer, its items, colour.
        draft: Option<(bool, u32, Vec<u32>, Color32)>,
    },
}

impl Look {
    fn new(state: &State) -> Self {
        if state.workspace != Workspace::Program {
            return Self::Own;
        }
        let editing = state.draft.as_ref().and_then(|d| d.edit);
        Self::Program {
            assigned: state
                .session
                .document
                .operations
                .iter()
                .enumerate()
                .filter(|(n, o)| o.kind != OperationKind::Raster && Some(*n) != editing)
                .map(|(_, o)| {
                    let layer = o.items.is_empty().then_some(o.layer);
                    (layer, o.items.clone(), ui_kit::rgb(o.colour))
                })
                .collect(),
            selected: state.selected.clone(),
            draft: state.draft.as_ref().map(|d| {
                (
                    d.op.kind == OperationKind::Raster,
                    d.op.layer,
                    d.op.items.clone(),
                    ui_kit::rgb(d.op.colour),
                )
            }),
        }
    }

    /// Whether an operation burns the item: it names it, or names none and burns its layer.
    fn burns(layer: Option<u32>, items: &[u32], item: &doc::Item) -> bool {
        items.contains(&item.id) || (items.is_empty() && layer == Some(item.layer))
    }

    fn item_colour(
        &self,
        item: &doc::Item,
        own: impl FnOnce() -> Color32,
        tokens: &Tokens,
    ) -> Color32 {
        let Self::Program {
            assigned, draft, ..
        } = self
        else {
            return own();
        };
        let in_draft = draft
            .as_ref()
            .filter(|(raster, layer, items, _)| !*raster && Self::burns(Some(*layer), items, item))
            .map(|d| d.3);
        let colour = in_draft
            .or_else(|| {
                assigned
                    .iter()
                    .find(|(l, ids, _)| Self::burns(*l, ids, item))
                    .map(|a| a.2)
            })
            .unwrap_or(tokens.text);
        if self.item_lit(item) {
            colour
        } else {
            colour.gamma_multiply(0.5)
        }
    }

    /// Whether the item is shown at full strength.
    fn item_lit(&self, item: &doc::Item) -> bool {
        match self {
            Self::Program {
                selected, draft, ..
            } => match draft {
                Some((raster, layer, items, _)) => {
                    !*raster && Self::burns(Some(*layer), items, item)
                }
                None => selected.is_empty() || selected.contains(&item.id),
            },
            _ => true,
        }
    }

    /// Whether the image is shown at full strength.
    fn image_lit(&self, id: u32) -> bool {
        match self {
            Self::Program {
                draft: Some((raster, _, items, _)),
                ..
            } => *raster && (items.is_empty() || items.contains(&id)),
            Self::Program {
                draft: None,
                selected,
                ..
            } => selected.is_empty() || selected.contains(&id),
            _ => true,
        }
    }

    /// Whether the selection is outlined with boxes; in Program the dimming shows it.
    fn boxes(&self) -> bool {
        !matches!(self, Self::Program { .. })
    }

    /// Half strength for an image the operation being set up does not burn, or, with no
    /// operation open in Program, for an image that is not selected.
    fn dim_image(&self, id: u32) -> impl Fn(Color32) -> Color32 {
        let dim = !self.image_lit(id);
        move |c: Color32| if dim { c.gamma_multiply(0.5) } else { c }
    }
}

fn laser_cursor(painter: &egui::Painter, at: Pos2, tokens: &Tokens) {
    let glow = tokens.burn.gamma_multiply(0.25);
    painter.circle_filled(at, 14.0, glow);
    painter.circle_stroke(at, 8.0, Stroke::new(2.0, tokens.burn));
    painter.circle_filled(at, 3.0, tokens.text);
    let ink = Stroke::new(1.0, tokens.burn);
    for d in [egui::vec2(1.0, 0.0), egui::vec2(0.0, 1.0)] {
        painter.line_segment([at - d * 18.0, at - d * 11.0], ink);
        painter.line_segment([at + d * 11.0, at + d * 18.0], ink);
    }
}

/// Pixels around a handle that grab it.
const HANDLE_RADIUS: f32 = 6.0;

/// The four corners of the selection frame (world: lower left, lower right, upper right, upper
/// left of the item's own orientation) and the rotation handle beyond its top edge, in screen pixels.
fn handle_points(frame: [[f64; 2]; 4], cam: &Camera, origin: Pos2) -> Option<[Pos2; 5]> {
    let screen = frame.map(|w| {
        let s = cam.to_screen(w);
        Pos2::new(origin.x + s[0], origin.y + s[1])
    });
    let centre = (screen[0] + screen[2].to_vec2()) / 2.0;
    let outward = |p: Pos2, by: f32| {
        let v = p - centre;
        let len = v.length();
        if len < 1e-3 {
            p
        } else {
            p + v / len * by
        }
    };
    let top = (screen[2] + screen[3].to_vec2()) / 2.0;
    Some([
        outward(screen[0], 4.0),
        outward(screen[1], 4.0),
        outward(screen[2], 4.0),
        outward(screen[3], 4.0),
        outward(top, 24.0),
    ])
}

/// A click selects (shift or ctrl/cmd adds or removes), dragging an item moves the selection, dragging
/// empty canvas draws a rubber band, and the handles of the selection frame scale (corners) or
/// rotate (the round one) it. Every step is a command; a drag is one undo step.
fn interact(ui: &egui::Ui, response: &egui::Response, state: &mut State) {
    // Only Design edits; Program just selects; Laser leaves the artwork alone.
    let design = state.workspace == Workspace::Design;
    if matches!(state.workspace, Workspace::Laser | Workspace::Machine)
        || ui.input(|i| i.key_down(egui::Key::Space))
    {
        return;
    }
    let origin = response.rect.center();
    let cam = state.camera;
    let world = |p: Pos2| cam.to_world([p.x - origin.x, p.y - origin.y]);
    let tolerance = 4.0 / cam.scale;
    let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
    if response.drag_started_by(egui::PointerButton::Primary) {
        let press = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos());
        let grabbed = state
            .selection_frame()
            .filter(|_| design)
            .and_then(|frame| handle_points(frame, &cam, origin))
            .zip(press)
            .and_then(|(points, p)| {
                let which = points
                    .iter()
                    .position(|h| h.distance(p) <= HANDLE_RADIUS + 2.0)?;
                let rotate = which == 4;
                if let Some(item) = state
                    .single()
                    .and_then(|id| state.session.document.item(id))
                {
                    return Grabbed::start(item, rotate, world(p));
                }
                if let Some(image) = state
                    .single()
                    .and_then(|id| state.session.document.image(id))
                {
                    return Grabbed::start_image(image, rotate, world(p));
                }
                let (lo, hi) = state.selection_bounds()?;
                let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
                Grabbed::start_group(state.selected.clone(), centre, rotate, world(p))
            });
        if grabbed.is_some() {
            state.grab = grabbed;
            state.dragging = false;
            return;
        }
        let hit = press.and_then(|p| state.item_at(world(p), tolerance));
        if let Some(id) = hit {
            if !state.selected.contains(&id) {
                state.select(id, extend);
            }
            state.dragging = design;
        } else if let Some(p) = press {
            let w = world(p);
            state.marquee = Some((w, w));
        }
    } else if response.clicked_by(egui::PointerButton::Primary) {
        let hit = response
            .interact_pointer_pos()
            .and_then(|p| state.item_at(world(p), tolerance));
        match hit {
            Some(id) => state.select(id, extend),
            None if !extend => state.selected.clear(),
            None => {}
        }
    }
    if response.dragged_by(egui::PointerButton::Primary) {
        let Some(p) = response.interact_pointer_pos() else {
            return;
        };
        if let Some(grab) = state.grab.as_mut() {
            let (command, arg) = grab.command(world(p));
            state.run(command, Some(&arg));
            return;
        }
        if let Some((start, _)) = state.marquee {
            state.marquee = Some((start, world(p)));
        } else if state.dragging {
            let (now, before) = (world(p), world(p - response.drag_delta()));
            let (dx, dy) = (now[0] - before[0], now[1] - before[1]);
            if dx != 0.0 || dy != 0.0 {
                let ids = ids_arg(&state.selected);
                state.run("group.move", Some(&format!("{ids} {dx} {dy}")));
            }
        }
    }
    if response.drag_stopped() {
        if let Some((a, b)) = state.marquee.take() {
            state.select_in(a, b, extend);
        }
        state.grab = None;
        state.dragging = false;
        state.session.end_gesture();
    }
}

fn draw_moves(
    painter: &egui::Painter,
    ops: &[Vec<Move>],
    powers: &[f64],
    at: &impl Fn([f64; 2]) -> Pos2,
    start: [f64; 2],
    tokens: &Tokens,
    progress: Option<f64>,
) {
    let mut left = progress.map(|p| {
        let mut total = 0.0;
        let mut at_p = start;
        for m in ops.iter().flatten() {
            let (Move::Rapid(p) | Move::Burn(p) | Move::Shade(p, _)) = m;
            total += (p.x - at_p[0]).hypot(p.y - at_p[1]);
            at_p = [p.x, p.y];
        }
        total * p
    });
    let mut head = None;
    let mut world_pos = start;
    let mut burns = Vec::new();
    let mut rapids = Vec::new();
    let mut pos = at(start);
    let mut budget = MAX_SEGMENTS;
    'all: for (i, m) in ops
        .iter()
        .enumerate()
        .flat_map(|(i, o)| o.iter().map(move |m| (i, m)))
    {
        let full = powers.get(i).copied().unwrap_or(100.0) / 100.0;
        let (to, burning, level) = match m {
            Move::Rapid(p) => (at([p.x, p.y]), false, 0.0),
            Move::Burn(p) => (at([p.x, p.y]), true, full),
            Move::Shade(p, shade) => (at([p.x, p.y]), *shade > 0.0, full * shade),
        };
        let (mut to, mut done) = (to, false);
        if let Some(rest) = left.as_mut() {
            let (p, _) = match m {
                Move::Rapid(p) | Move::Burn(p) | Move::Shade(p, _) => (p, ()),
            };
            let len = (p.x - world_pos[0]).hypot(p.y - world_pos[1]);
            if len > *rest {
                let f = if len > 0.0 { *rest / len } else { 0.0 };
                to = at([
                    world_pos[0] + (p.x - world_pos[0]) * f,
                    world_pos[1] + (p.y - world_pos[1]) * f,
                ]);
                done = true;
            }
            *rest -= len.min(*rest);
            world_pos = [p.x, p.y];
        }
        let seg = Shape::line_segment(
            [pos, to],
            Stroke::new(
                1.0,
                if burning {
                    tokens.heat(level)
                } else {
                    tokens.rapid
                },
            ),
        );
        if burning {
            burns.push(seg);
        } else {
            rapids.push(seg);
        }
        pos = to;
        head = Some((to, burning));
        if done {
            break 'all;
        }
        budget -= 1;
        if budget == 0 {
            break 'all;
        }
    }
    painter.extend(rapids);
    painter.extend(burns);
    if let (Some(_), Some((p, burning))) = (progress, head) {
        let color = if burning { tokens.burn } else { tokens.accent };
        painter.circle_filled(p, 4.0, color);
        painter.circle_stroke(p, 6.0, Stroke::new(1.0, color));
    }
}

fn grid(painter: &egui::Painter, canvas: Rect, cam: &Camera, tokens: &Tokens) {
    let origin = canvas.center();
    let lo = cam.to_world([-canvas.width() / 2.0, canvas.height() / 2.0]);
    let hi = cam.to_world([canvas.width() / 2.0, -canvas.height() / 2.0]);
    for (step, color) in [(10.0, tokens.grid), (100.0, tokens.grid_major)] {
        if step * cam.scale < 6.0 {
            continue;
        }
        let mut x = (lo[0] / step).floor() * step;
        while x <= hi[0] {
            let s = cam.to_screen([x, 0.0]);
            painter.vline(origin.x + s[0], canvas.y_range(), Stroke::new(1.0, color));
            x += step;
        }
        let mut y = (lo[1] / step).floor() * step;
        while y <= hi[1] {
            let s = cam.to_screen([0.0, y]);
            painter.hline(canvas.x_range(), origin.y + s[1], Stroke::new(1.0, color));
            y += step;
        }
    }
}
