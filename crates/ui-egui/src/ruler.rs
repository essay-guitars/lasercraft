//! Rulers along the top and left edge of the canvas, in the user's coordinates (see `doc::Origin`),
//! and a marker at the user's zero point.
use doc::Machine;
use egui::{Align2, FontId, Pos2, Rect, Stroke};
use theme::Tokens;
use viewport2d::Camera;

/// Width of the ruler strips in points.
pub const THICKNESS: f32 = 18.0;
/// The least distance between two labelled ticks in points.
const LABEL_GAP: f64 = 56.0;

pub fn draw(
    painter: &egui::Painter,
    canvas: Rect,
    cam: &Camera,
    machine: &Machine,
    tokens: &Tokens,
) {
    let centre = canvas.center();
    let to_screen = |w: [f64; 2]| {
        let s = cam.to_screen(w);
        Pos2::new(centre.x + s[0], centre.y + s[1])
    };
    let zero = to_screen([
        machine.origin.machine_x(0.0, machine.width_mm),
        machine.origin.machine_y(0.0, machine.height_mm),
    ]);
    let stroke = Stroke::new(1.5, tokens.accent);
    painter.line_segment(
        [zero - egui::vec2(8.0, 0.0), zero + egui::vec2(8.0, 0.0)],
        stroke,
    );
    painter.line_segment(
        [zero - egui::vec2(0.0, 8.0), zero + egui::vec2(0.0, 8.0)],
        stroke,
    );
    painter.circle_stroke(zero, 4.0, stroke);

    let top = Rect::from_min_size(canvas.min, egui::vec2(canvas.width(), THICKNESS));
    let left = Rect::from_min_size(canvas.min, egui::vec2(THICKNESS, canvas.height()));
    painter.rect_filled(top, 0.0, tokens.panel);
    painter.rect_filled(left, 0.0, tokens.panel);

    let lo = cam.to_world([-canvas.width() / 2.0, canvas.height() / 2.0]);
    let hi = cam.to_world([canvas.width() / 2.0, -canvas.height() / 2.0]);
    let o = machine.origin;
    let (w, h) = (machine.width_mm, machine.height_mm);
    let font = FontId::proportional(9.0);

    let xs = [o.user_x(lo[0], w), o.user_x(hi[0], w)];
    ticks(xs, cam.scale, |user, major, label| {
        let x = to_screen([o.machine_x(user, w), 0.0]).x;
        let from = top.bottom()
            - if major {
                THICKNESS * 0.6
            } else {
                THICKNESS * 0.3
            };
        painter.vline(x, from..=top.bottom(), Stroke::new(1.0, tokens.text_weak));
        if let Some(text) = label {
            painter.text(
                Pos2::new(x + 2.0, top.top()),
                Align2::LEFT_TOP,
                text,
                font.clone(),
                tokens.text,
            );
        }
    });
    let ys = [o.user_y(lo[1], h), o.user_y(hi[1], h)];
    ticks(ys, cam.scale, |user, major, label| {
        let y = to_screen([0.0, o.machine_y(user, h)]).y;
        let from = left.right()
            - if major {
                THICKNESS * 0.6
            } else {
                THICKNESS * 0.3
            };
        painter.hline(from..=left.right(), y, Stroke::new(1.0, tokens.text_weak));
        if let Some(text) = label {
            painter.text(
                Pos2::new(left.left() + 2.0, y + 1.0),
                Align2::LEFT_TOP,
                text,
                font.clone(),
                tokens.text,
            );
        }
    });
    painter.rect_filled(
        Rect::from_min_size(canvas.min, egui::vec2(THICKNESS, THICKNESS)),
        0.0,
        tokens.panel,
    );
}

/// Calls `tick(user_value, is_major, label)` for every tick between the two user values.
fn ticks(range: [f64; 2], scale: f64, mut tick: impl FnMut(f64, bool, Option<String>)) {
    let (lo, hi) = (range[0].min(range[1]), range[0].max(range[1]));
    if !(lo.is_finite() && hi.is_finite()) || scale <= 0.0 {
        return;
    }
    let (major, minor) = steps(scale);
    let per = (major / minor).round().max(1.0) as i64;
    let decimals = if major >= 1.0 {
        0
    } else {
        (-major.log10()).ceil() as usize
    };
    let first = (lo / minor).floor() as i64;
    let last = (hi / minor).ceil() as i64;
    if last - first > 5000 {
        return;
    }
    for i in first..=last {
        let user = i as f64 * minor;
        let is_major = i.rem_euclid(per) == 0;
        let label = is_major.then(|| format!("{:.decimals$}", user + 0.0));
        tick(user, is_major, label);
    }
}

/// The labelled step and the finer tick step, in mm, for a zoom of `scale` points per mm.
fn steps(scale: f64) -> (f64, f64) {
    let mut decade = 0.001;
    loop {
        for (mantissa, divisions) in [(1.0, 5.0), (2.0, 4.0), (5.0, 5.0)] {
            let major = mantissa * decade;
            if major * scale >= LABEL_GAP || decade > 1e9 {
                return (major, major / divisions);
            }
        }
        decade *= 10.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_far_enough_apart_and_ticks_divide_them() {
        for scale in [0.05, 0.5, 1.0, 3.7, 40.0] {
            let (major, minor) = steps(scale);
            assert!(major * scale >= LABEL_GAP);
            assert!(((major / minor).round() * minor - major).abs() < 1e-9);
        }
    }

    #[test]
    fn ticks_cover_the_range_with_labels_on_majors() {
        let mut seen = Vec::new();
        ticks([-12.0, 30.0], 3.0, |u, major, label| {
            if let Some(text) = label {
                assert!(major);
                seen.push((u, text));
            }
        });
        assert!(seen.contains(&(0.0, "0".to_owned())));
        assert!(seen
            .iter()
            .all(|(u, _)| (-12.0 - 20.0..=30.0 + 20.0).contains(u)));
    }
}
