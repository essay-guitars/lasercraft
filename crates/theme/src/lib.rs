//! The token contract: every colour a component draws with. Feature code never writes a colour
//! literal; it asks the tokens. A dark theme is the default.

use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    pub window: Color32,
    pub panel: Color32,
    pub canvas: Color32,
    pub grid: Color32,
    pub grid_major: Color32,
    pub work_area: Color32,
    pub text: Color32,
    pub text_weak: Color32,
    pub accent: Color32,
    pub object: Color32,
    /// Burning moves in the preview.
    pub burn: Color32,
    /// Moves with the laser off.
    pub rapid: Color32,
    pub danger: Color32,
    /// The app bar along the top: dark in either theme.
    pub bar: Color32,
    /// The inside of a field whose value can be changed.
    pub field: Color32,
    /// One colour per layer; layers beyond the list repeat it.
    pub layers: [Color32; 6],
}

impl Tokens {
    /// Burn colour by laser power: red at the lowest, yellow at full power.
    pub fn heat(&self, level: f64) -> Color32 {
        let f = level.clamp(0.0, 1.0) as f32;
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * f).round() as u8;
        Color32::from_rgb(255, mix(60, 225), mix(50, 40))
    }

    pub const fn dark() -> Self {
        Self {
            dark: true,
            window: Color32::from_rgb(0x2b, 0x30, 0x3b),
            panel: Color32::from_rgb(0x27, 0x2b, 0x33),
            canvas: Color32::from_rgb(0x34, 0x3a, 0x47),
            grid: Color32::from_rgb(59, 65, 76),
            grid_major: Color32::from_rgb(73, 79, 90),
            work_area: Color32::from_rgb(0x5b, 0x67, 0x7d),
            text: Color32::from_rgb(0xe3, 0xe7, 0xee),
            text_weak: Color32::from_rgb(0x9a, 0xa3, 0xb5),
            accent: Color32::from_rgb(0x4f, 0x9d, 0xff),
            object: Color32::from_rgb(0xd8, 0xde, 0xe9),
            burn: Color32::from_rgb(0xff, 0x6b, 0x4a),
            rapid: Color32::from_rgb(0x4a, 0x90, 0x6b),
            danger: Color32::from_rgb(0xff, 0x5c, 0x5c),
            bar: Color32::from_rgb(0x1d, 0x1f, 0x25),
            field: Color32::from_rgb(0x1d, 0x1f, 0x25),
            layers: [
                Color32::from_rgb(0xd8, 0xde, 0xe9),
                Color32::from_rgb(0xff, 0xc8, 0x57),
                Color32::from_rgb(0x6c, 0xd4, 0x8e),
                Color32::from_rgb(0xc3, 0x8b, 0xff),
                Color32::from_rgb(0xff, 0x8f, 0xb1),
                Color32::from_rgb(0x57, 0xd3, 0xe8),
            ],
        }
    }

    pub const fn light() -> Self {
        Self {
            dark: false,
            window: Color32::from_rgb(0xee, 0xf0, 0xf4),
            panel: Color32::from_rgb(0xfa, 0xfb, 0xfc),
            canvas: Color32::from_rgb(0xe2, 0xe6, 0xed),
            grid: Color32::from_rgb(196, 202, 212),
            grid_major: Color32::from_rgb(170, 178, 190),
            work_area: Color32::from_rgb(0x8a, 0x95, 0xaa),
            text: Color32::from_rgb(0x1f, 0x24, 0x2e),
            text_weak: Color32::from_rgb(0x5d, 0x66, 0x78),
            accent: Color32::from_rgb(0x1a, 0x6f, 0xd6),
            object: Color32::from_rgb(0x2a, 0x31, 0x40),
            burn: Color32::from_rgb(0xd6, 0x3a, 0x1a),
            rapid: Color32::from_rgb(0x2d, 0x7a, 0x52),
            danger: Color32::from_rgb(0xc4, 0x1e, 0x1e),
            bar: Color32::from_rgb(0x1d, 0x1f, 0x25),
            field: Color32::from_rgb(0xff, 0xff, 0xff),
            layers: [
                Color32::from_rgb(0x2a, 0x31, 0x40),
                Color32::from_rgb(0xb7, 0x79, 0x00),
                Color32::from_rgb(0x1f, 0x8a, 0x4c),
                Color32::from_rgb(0x7a, 0x3f, 0xc4),
                Color32::from_rgb(0xc4, 0x2f, 0x65),
                Color32::from_rgb(0x0e, 0x86, 0xa0),
            ],
        }
    }
}

impl Tokens {
    /// The colour of layer `n`.
    pub fn layer(&self, n: u32) -> Color32 {
        self.layers[n as usize % self.layers.len()]
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Self::dark()
    }
}

/// Give egui's own widgets the tokens' colours.
pub fn apply(ctx: &egui::Context, tokens: &Tokens) {
    ctx.set_visuals(visuals(tokens));
}

/// egui's widget colours from the tokens.
pub fn visuals(tokens: &Tokens) -> egui::Visuals {
    let mut v = if tokens.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = tokens.window;
    v.window_fill = tokens.panel;
    v.extreme_bg_color = tokens.panel;
    v.text_edit_bg_color = Some(tokens.field);
    v.override_text_color = Some(tokens.text);
    v.selection.bg_fill = tokens.accent;
    v.hyperlink_color = tokens.accent;
    v.error_fg_color = tokens.danger;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_differ_and_text_contrasts_with_the_canvas() {
        let (d, l) = (Tokens::dark(), Tokens::light());
        assert_ne!(d, l);
        for t in [d, l] {
            assert_ne!(t.text, t.canvas);
            assert_ne!(t.burn, t.canvas);
        }
        assert_eq!(Tokens::default(), d);
    }
}
