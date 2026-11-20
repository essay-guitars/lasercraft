//! The one 2D camera: pan and zoom, no orbit. World units are mm with y up; the screen has y down.
//! Every canvas moves its camera through [`navigation::handle`], never through its own input code.

pub mod navigation;

const MIN_SCALE: f64 = 1e-3;
const MAX_SCALE: f64 = 1e5;

/// Where the view looks: the world point at the centre of the canvas and the zoom in pixels per mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub center: [f64; 2],
    pub scale: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center: [0.0, 0.0],
            scale: 2.0,
        }
    }
}

impl Camera {
    /// Screen position (pixels from the canvas centre, y down) of a world point.
    pub fn to_screen(&self, world: [f64; 2]) -> [f32; 2] {
        [
            ((world[0] - self.center[0]) * self.scale) as f32,
            (-(world[1] - self.center[1]) * self.scale) as f32,
        ]
    }

    /// The world point under a screen offset from the canvas centre.
    pub fn to_world(&self, screen: [f32; 2]) -> [f64; 2] {
        [
            self.center[0] + f64::from(screen[0]) / self.scale,
            self.center[1] - f64::from(screen[1]) / self.scale,
        ]
    }

    /// Move the view by a drag of `delta` pixels, so the content follows the pointer.
    pub fn pan(&mut self, delta: [f32; 2]) {
        self.center[0] -= f64::from(delta[0]) / self.scale;
        self.center[1] += f64::from(delta[1]) / self.scale;
    }

    /// Zoom by `factor`, keeping the world point under `at` (offset from the canvas centre) fixed.
    pub fn zoom_at(&mut self, factor: f64, at: [f32; 2]) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let anchor = self.to_world(at);
        self.scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        self.center[0] = anchor[0] - f64::from(at[0]) / self.scale;
        self.center[1] = anchor[1] + f64::from(at[1]) / self.scale;
    }

    /// Show the box `min..max` (world) in a canvas of `size` pixels, with `margin` pixels around it.
    pub fn fit(&mut self, min: [f64; 2], max: [f64; 2], size: [f32; 2], margin: f32) {
        let finite = min.iter().chain(&max).all(|v| v.is_finite());
        let avail = [
            f64::from((size[0] - 2.0 * margin).max(1.0)),
            f64::from((size[1] - 2.0 * margin).max(1.0)),
        ];
        if !finite {
            return;
        }
        let (w, h) = ((max[0] - min[0]).max(1e-9), (max[1] - min[1]).max(1e-9));
        self.scale = (avail[0] / w).min(avail[1] / h).clamp(MIN_SCALE, MAX_SCALE);
        self.center = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_and_world_round_trip_with_y_flipped() {
        let c = Camera {
            center: [10.0, 20.0],
            scale: 4.0,
        };
        assert_eq!(c.to_screen([10.0, 20.0]), [0.0, 0.0]);
        let up = c.to_screen([10.0, 21.0]);
        assert!(up[1] < 0.0, "world up is screen up");
        let w = c.to_world(c.to_screen([13.5, 17.25]));
        assert!((w[0] - 13.5).abs() < 1e-5 && (w[1] - 17.25).abs() < 1e-5);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let mut c = Camera::default();
        let at = [30.0, -20.0];
        let before = c.to_world(at);
        c.zoom_at(2.5, at);
        let after = c.to_world(at);
        assert!((before[0] - after[0]).abs() < 1e-9 && (before[1] - after[1]).abs() < 1e-9);
    }

    #[test]
    fn pan_moves_content_with_the_pointer() {
        let mut c = Camera::default();
        let p = [5.0, 5.0];
        let before = c.to_screen(p);
        c.pan([10.0, -6.0]);
        let after = c.to_screen(p);
        assert!((after[0] - before[0] - 10.0).abs() < 1e-4);
        assert!((after[1] - before[1] + 6.0).abs() < 1e-4);
    }

    #[test]
    fn hostile_numbers_change_nothing_or_stay_finite() {
        let mut c = Camera::default();
        let start = c;
        c.zoom_at(f64::NAN, [0.0, 0.0]);
        c.zoom_at(-1.0, [0.0, 0.0]);
        c.fit([f64::NAN, 0.0], [1.0, 1.0], [100.0, 100.0], 0.0);
        assert_eq!(c, start);
        c.zoom_at(1e300, [0.0, 0.0]);
        assert!(c.scale <= MAX_SCALE && c.center.iter().all(|v| v.is_finite()));
        c.fit([0.0, 0.0], [0.0, 0.0], [0.0, 0.0], 50.0);
        assert!(c.scale.is_finite() && c.scale >= MIN_SCALE);
    }

    #[test]
    fn fit_shows_the_whole_box() {
        let mut c = Camera::default();
        c.fit([0.0, 0.0], [400.0, 200.0], [840.0, 440.0], 20.0);
        let corner = c.to_screen([400.0, 200.0]);
        assert!(corner[0].abs() <= 420.0 && corner[1].abs() <= 220.0);
    }
}
