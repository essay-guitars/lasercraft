//! The single input path for a 2D canvas: drag with the middle or right button (or primary
//! with Space) pans, the wheel and pinch zoom around the pointer.

use crate::Camera;

/// Apply this frame's pan and zoom input of `response` to `camera`. `canvas` is the canvas rectangle.
pub fn handle(ui: &egui::Ui, response: &egui::Response, canvas: egui::Rect, camera: &mut Camera) {
    let panning = response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary)
        || (response.dragged_by(egui::PointerButton::Primary)
            && ui.input(|i| i.key_down(egui::Key::Space)));
    if panning {
        let d = response.drag_delta();
        camera.pan([d.x, d.y]);
    }
    if response.hovered() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = f64::from(pinch) * (f64::from(scroll) * 0.0025).exp();
        if (factor - 1.0).abs() > 1e-9 {
            if let Some(p) = response.hover_pos() {
                let at = p - canvas.center();
                camera.zoom_at(factor, [at.x, at.y]);
            }
        }
    }
}
