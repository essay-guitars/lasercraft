//! The Laser workspace: the tools that talk to the machine (connection, jog, simulation, run)
//! and the card each of them opens on the left.

use crate::link::Kind;
use crate::state::State;
use theme::Tokens;
use ui_kit as kit;
use ui_text::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Connection,
    Jog,
    Simulate,
    Run,
}

impl Tool {
    pub const ALL: [Self; 4] = [Self::Simulate, Self::Connection, Self::Jog, Self::Run];

    fn title(self) -> &'static str {
        match self {
            Self::Connection => t("device.connection"),
            Self::Jog => t("device.jog"),
            Self::Simulate => t("device.simulate"),
            Self::Run => t("device.run"),
        }
    }

    fn icon(self) -> kit::Icon {
        match self {
            Self::Connection => kit::Icon::Plug,
            Self::Jog => kit::Icon::Jog,
            Self::Simulate => kit::Icon::Play,
            Self::Run => kit::Icon::Run,
        }
    }
}

/// The ribbon card beside the workspace switcher; a click on a tool opens (or closes) its card.
pub fn ribbon(ctx: &egui::Context, bounds: egui::Rect, state: &mut State, tokens: &Tokens) {
    let tools: Vec<(kit::Icon, &str)> = Tool::ALL.iter().map(|x| (x.icon(), x.title())).collect();
    // Jogging and running need a connected device.
    let enabled: Vec<bool> = Tool::ALL
        .iter()
        .map(|x| !matches!(x, Tool::Jog | Tool::Run) || state.link.connected())
        .collect();
    if !state.link.connected() && matches!(state.device, Some(Tool::Jog | Tool::Run)) {
        state.device = None;
    }
    let active = state
        .device
        .and_then(|d| Tool::ALL.iter().position(|x| *x == d));
    kit::ribbon_card(ctx, bounds, tokens, |ui| {
        ui.horizontal(|ui| {
            if let Some(n) =
                kit::ribbon_section_enabled(ui, t("device.title"), &tools, &enabled, active, tokens)
            {
                let tool = Tool::ALL[n];
                state.device = (state.device != Some(tool)).then_some(tool);
            }
            kit::ribbon_separator(ui, tokens);
        });
    });
}

/// The card of the chosen tool, in the left column.
pub fn panel(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let Some(tool) = state.device else {
        return;
    };
    let closed = kit::card_panel(
        ui,
        tool.title(),
        t("panel.close"),
        tokens,
        |ui| match tool {
            Tool::Connection => connection(ui, state, tokens),
            Tool::Jog => jog(ui, state, tokens),
            Tool::Simulate => simulate(ui, state, tokens),
            Tool::Run => run(ui, state, tokens),
        },
    );
    if closed {
        state.device = None;
    }
}

fn button(ui: &mut egui::Ui, label: &str, enabled: bool, tokens: &Tokens) -> bool {
    let size = egui::vec2(ui.available_width().clamp(88.0, 160.0), 32.0);
    kit::button(ui, label, enabled, size, tokens).clicked()
}

fn connection(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let ctx = ui.ctx().clone();
    let link = &mut state.link;
    if link.connected() {
        let shown = link
            .status
            .map_or_else(|| "…".to_owned(), |s| format!("{:?}", s.state));
        kit::value_field(ui, t("link.state"), &shown, false, tokens);
        if let Some(s) = link.status {
            let at = format!("X {:.2}  Y {:.2}", s.x, s.y);
            kit::value_field(ui, t("link.position"), &at, false, tokens);
        }
        if button(ui, t("link.disconnect"), true, tokens) {
            link.disconnect();
        }
    } else {
        if link.ports.is_empty() {
            kit::value_field(ui, t("link.port"), t("link.no_ports"), true, tokens);
        } else {
            let mut at = link
                .ports
                .iter()
                .position(|p| *p == link.chosen)
                .unwrap_or(0);
            let names: Vec<&str> = link.ports.iter().map(String::as_str).collect();
            if kit::choice(ui, t("link.port"), &mut at, &names) {
                link.chosen = link.ports[at].clone();
            }
        }
        kit::number_in(
            ui,
            t("link.baud"),
            &mut link.baud,
            100.0,
            1200.0..=1_000_000.0,
            "",
        );
        if button(ui, t("link.refresh"), true, tokens) {
            link.refresh();
        }
        if button(ui, t("link.connect"), true, tokens) {
            link.connect(&ctx);
        }
    }
    status_line(ui, state, tokens);
}

/// What the machine last said, in the colour of an error when it was one.
fn status_line(ui: &mut egui::Ui, state: &State, tokens: &Tokens) {
    let link = &state.link;
    for text in [&link.message, &link.last_line] {
        if !text.is_empty() {
            let colour = if link.failed && *text == link.message {
                tokens.burn
            } else {
                tokens.text_weak
            };
            ui.label(egui::RichText::new(text).color(colour).size(12.0));
        }
    }
}

fn jog(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let link = &mut state.link;
    kit::number_in(
        ui,
        t("jog.step"),
        &mut link.jog_step,
        0.5,
        0.01..=500.0,
        " mm",
    );
    kit::number_in(
        ui,
        t("jog.feed"),
        &mut link.jog_feed,
        10.0,
        1.0..=20_000.0,
        " mm/min",
    );
    let step = link.jog_step;
    let ready = link.idle();
    let pad = |ui: &mut egui::Ui, icon: kit::Icon, tip: &str| {
        kit::icon_button(ui, icon, ready, tip, tokens).clicked()
    };
    let (mut dx, mut dy) = (0.0, 0.0);
    ui.vertical_centered(|ui| {
        if pad(ui, kit::Icon::ChevronUp, t("jog.up")) {
            dy = step;
        }
        ui.horizontal(|ui| {
            let side = ui.available_width() / 2.0 - 42.0;
            ui.add_space(side.max(0.0));
            if pad(ui, kit::Icon::ChevronLeft, t("jog.left")) {
                dx = -step;
            }
            ui.add_space(28.0);
            if pad(ui, kit::Icon::ChevronRight, t("jog.right")) {
                dx = step;
            }
        });
        if pad(ui, kit::Icon::ChevronDown, t("jog.down")) {
            dy = -step;
        }
    });
    if dx != 0.0 || dy != 0.0 {
        link.jog(dx, dy);
    }
    let connected = link.connected() && !link.busy();
    ui.horizontal(|ui| {
        if button(ui, t("jog.home"), connected, tokens) {
            link.home();
        }
        if button(ui, t("jog.unlock"), connected, tokens) {
            link.unlock();
        }
    });
}

fn simulate(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let sim = &mut state.sim;
    kit::progress(ui, sim.progress as f32, tokens);
    ui.horizontal(|ui| {
        if sim.playing {
            if button(ui, t("sim.pause"), true, tokens) {
                sim.playing = false;
            }
        } else if button(ui, t("sim.play"), true, tokens) {
            sim.play();
        }
        if button(ui, t("sim.reset"), true, tokens) {
            sim.progress = 0.0;
        }
    });
}

fn run(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let idle = state.link.idle();
    if !state.link.connected() {
        ui.weak(t("run.connect"));
    }
    if let Some((done, total)) = state.link.progress() {
        let share = done as f32 / total.max(1) as f32;
        kit::progress(ui, share, tokens);
        ui.horizontal(|ui| {
            let label = if state.link.paused() {
                t("run.resume")
            } else {
                t("run.pause")
            };
            if button(ui, label, true, tokens) {
                state.link.hold();
            }
            if button(ui, t("run.stop"), true, tokens) {
                state.link.stop();
            }
        });
    } else {
        let frame = state
            .session
            .document
            .bounds()
            .map(|(lo, hi)| ([lo.x, lo.y], [hi.x, hi.y]));
        if button(ui, t("run.frame"), idle && frame.is_some(), tokens) {
            state.link.start(Kind::Frame, "", frame);
        }
        if button(ui, t("run.dry"), idle, tokens) {
            if let Some(code) = state.run("gcode.export", None) {
                state.link.start(Kind::DryRun, &code, frame);
            }
        }
        if state.link.armed {
            ui.label(egui::RichText::new(t("run.warn")).color(tokens.burn));
            if button(ui, t("run.confirm"), idle, tokens) {
                if let Some(code) = state.run("gcode.export", None) {
                    state.link.start(Kind::Send, &code, frame);
                }
            }
            if button(ui, t("run.cancel"), true, tokens) {
                state.link.armed = false;
            }
        } else if button(ui, t("run.send"), idle, tokens) {
            state.link.armed = true;
        }
    }
    status_line(ui, state, tokens);
}
