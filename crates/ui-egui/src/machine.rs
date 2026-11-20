//! The Machine workspace: the laser's properties (work area, origin, G-code dialect, limits).
//! They shape everything downstream, so they come first.

use crate::state::State;
use doc::{Dialect, Origin};
use theme::Tokens;
use ui_kit as kit;
use ui_text::t;

const DIALECTS: [(Dialect, &str, &str); 3] = [
    (Dialect::Grbl, "grbl", "dialect.grbl"),
    (Dialect::Marlin, "marlin", "dialect.marlin"),
    (
        Dialect::Smoothieware,
        "smoothieware",
        "dialect.smoothieware",
    ),
];

fn origin_label(o: Origin) -> &'static str {
    match o {
        Origin::LowerLeft => t("origin.lower_left"),
        Origin::LowerRight => t("origin.lower_right"),
        Origin::UpperLeft => t("origin.upper_left"),
        Origin::UpperRight => t("origin.upper_right"),
        Origin::Centre => t("origin.centre"),
    }
}

/// The machine card in the left column.
pub fn panel(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let machine = state.session.document.machine.clone();
    let ids = project::builtin_machine_ids();
    let builtins: Vec<(String, doc::Machine)> = ids
        .iter()
        .filter_map(|id| project::builtin_machine(id).ok())
        .collect();
    kit::card_panel(ui, t("machine.title"), t("panel.close"), tokens, |ui| {
        let mut names = vec![t("machine.custom")];
        names.extend(builtins.iter().map(|(n, _)| n.as_str()));
        let mut current = builtins
            .iter()
            .position(|(_, m)| {
                let same = doc::Machine {
                    origin: machine.origin,
                    ..m.clone()
                };
                same == machine
            })
            .map_or(0, |n| n + 1);
        if kit::choice(ui, t("machine.profile"), &mut current, &names) && current > 0 {
            if let Some(id) = ids.get(current - 1) {
                state.run("machine.builtin", Some(id));
            }
        }

        let (mut w, mut h) = (machine.width_mm, machine.height_mm);
        let sized_w = kit::number_in(ui, t("machine.width"), &mut w, 1.0, 1.0..=100_000.0, " mm");
        let sized_h = kit::number_in(ui, t("machine.height"), &mut h, 1.0, 1.0..=100_000.0, " mm");
        if sized_w || sized_h {
            state.run("machine.size", Some(&format!("{w} {h}")));
        }

        let mut origin = Origin::ALL
            .iter()
            .position(|o| *o == machine.origin)
            .unwrap_or(0);
        let labels: Vec<&str> = Origin::ALL.iter().map(|o| origin_label(*o)).collect();
        if kit::choice(ui, t("machine.origin"), &mut origin, &labels) {
            state.run("machine.origin", Some(Origin::ALL[origin].name()));
        }

        ui.separator();
        let mut dialect = DIALECTS
            .iter()
            .position(|(d, _, _)| *d == machine.dialect)
            .unwrap_or(0);
        let labels: Vec<&str> = DIALECTS.iter().map(|(_, _, l)| t(l)).collect();
        if kit::choice(ui, t("machine.dialect"), &mut dialect, &labels) {
            state.run("machine.dialect", Some(DIALECTS[dialect].1));
        }
        let mut compact = machine.compact;
        if ui.checkbox(&mut compact, t("machine.compact")).changed() {
            state.run("machine.compact", Some(if compact { "on" } else { "off" }));
        }

        ui.separator();
        let mut s_max = f64::from(machine.s_max);
        let mut feed = machine.max_feed_mm_min;
        let mut rapid = machine.rapid_mm_min;
        let a = kit::number_in(
            ui,
            t("machine.s_max"),
            &mut s_max,
            10.0,
            1.0..=1_000_000.0,
            "",
        );
        let b = kit::number_in(
            ui,
            t("machine.max_feed"),
            &mut feed,
            10.0,
            1.0..=1_000_000.0,
            " mm/min",
        );
        let c = kit::number_in(
            ui,
            t("machine.rapid"),
            &mut rapid,
            10.0,
            1.0..=1_000_000.0,
            " mm/min",
        );
        if a || b || c {
            state.run(
                "machine.limits",
                Some(&format!("{} {feed} {rapid}", s_max.round())),
            );
        }
    });
}
