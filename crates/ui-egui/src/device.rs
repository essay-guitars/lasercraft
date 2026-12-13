//! The Laser workspace: the tools that talk to the machine (connection, jog, simulation, run)
//! and the card each of them opens on the left.

use crate::layout::PanelId;
use crate::link::{Dir, Kind};
use crate::state::State;
use theme::Tokens;
use ui_kit as kit;
use ui_kit::Part;
use ui_text::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Connection,
    Jog,
    Simulate,
    Run,
    Terminal,
}

impl Tool {
    pub const ALL: [Self; 5] = [
        Self::Simulate,
        Self::Connection,
        Self::Jog,
        Self::Run,
        Self::Terminal,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Connection => t("device.connection"),
            Self::Jog => t("device.jog"),
            Self::Simulate => t("device.simulate"),
            Self::Run => t("device.run"),
            Self::Terminal => t("device.terminal"),
        }
    }

    fn icon(self) -> kit::Icon {
        match self {
            Self::Connection => kit::Icon::Plug,
            Self::Jog => kit::Icon::Jog,
            Self::Simulate => kit::Icon::Play,
            Self::Run => kit::Icon::Run,
            Self::Terminal => kit::Icon::Terminal,
        }
    }
}

/// The ribbon card beside the workspace switcher; a click on a tool opens (or closes) its card.
pub fn ribbon(ctx: &egui::Context, bounds: egui::Rect, state: &mut State, tokens: &Tokens) {
    let tools: Vec<(kit::Icon, &str)> = Tool::ALL.iter().map(|x| (x.icon(), x.title())).collect();
    // Jogging, running and the terminal need a connected device.
    let connected = state.link.connected();
    let enabled: Vec<bool> = Tool::ALL
        .iter()
        .map(|x| !matches!(x, Tool::Jog | Tool::Run | Tool::Terminal) || connected)
        .collect();
    if !connected && matches!(state.device, Some(Tool::Jog | Tool::Run)) {
        state.device = None;
    }
    // The terminal is a panel of its own on the right, open beside whichever card is.
    let mut terminal = state.panels.get(PanelId::Terminal);
    let active: Vec<usize> = Tool::ALL
        .iter()
        .enumerate()
        .filter(|(_, x)| match x {
            Tool::Terminal => terminal.open,
            x => state.device == Some(**x),
        })
        .map(|(n, _)| n)
        .collect();
    kit::ribbon_card(ctx, bounds, tokens, |ui| {
        ui.horizontal(|ui| {
            if let Some(n) = kit::ribbon_section_enabled(
                ui,
                t("device.title"),
                &tools,
                &enabled,
                &active,
                tokens,
            ) {
                let tool = Tool::ALL[n];
                if tool == Tool::Terminal {
                    terminal.open = !terminal.open;
                    state.panels.set(PanelId::Terminal, terminal);
                } else {
                    state.device = (state.device != Some(tool)).then_some(tool);
                }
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
    let closed = kit::card_panel_parts(
        ui,
        tool.title(),
        t("panel.close"),
        tokens,
        |ui, part| match (tool, part) {
            (Tool::Connection, Part::Content) => connection(ui, state, tokens),
            (Tool::Connection, Part::Footer) => connection_footer(ui, state, tokens),
            (Tool::Jog, Part::Content) => jog(ui, state, tokens),
            (Tool::Simulate, Part::Content) => simulate(ui, state, tokens),
            (Tool::Simulate, Part::Footer) => simulate_footer(ui, state, tokens),
            (Tool::Run, Part::Content) => run(ui, state, tokens),
            (Tool::Run, Part::Footer) => run_footer(ui, state, tokens),
            (Tool::Jog, Part::Footer) => status_line(ui, state, tokens),
            // A panel of its own (see `ribbon`); never a card.
            (Tool::Terminal, _) => {}
        },
    );
    if closed {
        state.device = None;
    }
}

/// A button on a row of its own: the full width of the card.
fn button(ui: &mut egui::Ui, label: &str, enabled: bool, tokens: &Tokens) -> bool {
    let size = egui::vec2(ui.available_width(), 32.0);
    kit::button(ui, label, enabled, size, tokens).clicked()
}

/// Two buttons sharing a row, each half of it; which of them was clicked.
fn pair(ui: &mut egui::Ui, a: (&str, bool), b: (&str, bool), tokens: &Tokens) -> [bool; 2] {
    let gap = ui.spacing().item_spacing.x;
    let size = egui::vec2(((ui.available_width() - gap) / 2.0).max(40.0), 32.0);
    ui.horizontal(|ui| {
        [
            kit::button(ui, a.0, a.1, size, tokens).clicked(),
            kit::button(ui, b.0, b.1, size, tokens).clicked(),
        ]
    })
    .inner
}

fn connection(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let ctx = ui.ctx().clone();
    let link = &mut state.link;
    if link.connected() {
        let shown = link
            .status
            .map_or_else(|| "…".to_owned(), |s| format!("{:?}", s.state));
        kit::value_below(ui, t("link.state"), &shown, tokens);
        if let Some([x, y]) = link.position() {
            let at = format!("X {x:.2}  Y {y:.2}");
            kit::value_below(ui, t("link.position"), &at, tokens);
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
}

/// The Connection card's footer: disconnect while connected, and the status.
fn connection_footer(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    if state.link.connected() && button(ui, t("link.disconnect"), true, tokens) {
        state.link.disconnect();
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
    // The user origin (where the rulers read 0/0) in work coordinates: a lower-left origin is
    // (0, 0), a centred one the middle of the work area.
    let zero = state.session.document.machine.start();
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
    let [home, unlock] = pair(
        ui,
        (t("jog.home"), connected),
        (t("jog.unlock"), connected),
        tokens,
    );
    if home {
        link.home();
    }
    if unlock {
        link.unlock();
    }
    ui.add_space(6.0);
    let [ox, oy] = link.offset();
    let shown = format!("X {ox:.2}  Y {oy:.2}");
    kit::value_below(ui, t("origin.offset"), &shown, tokens);
    if button(ui, t("origin.go"), link.idle(), tokens) {
        link.go_to(zero);
    }
    if button(ui, t("origin.set"), link.idle(), tokens) {
        link.set_origin(zero);
    }
    if button(ui, t("origin.clear"), connected, tokens) {
        link.clear_origin();
    }
}

fn simulate(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    kit::progress(ui, state.sim.progress as f32, tokens);
}

/// The Simulate card's footer: play or pause, and back to the start.
fn simulate_footer(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let sim = &mut state.sim;
    let first = if sim.playing {
        t("sim.pause")
    } else {
        t("sim.play")
    };
    let [toggle, reset] = pair(ui, (first, true), (t("sim.reset"), true), tokens);
    if toggle {
        if sim.playing {
            sim.playing = false;
        } else {
            sim.play();
        }
    }
    if reset {
        sim.progress = 0.0;
    }
}

/// The controller's conversation, the Terminal panel's content: the log fills the panel.
pub fn terminal(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let lines = state.link.log.iter().map(|(dir, text)| {
        let colour = match dir {
            Dir::Sent => tokens.text_weak,
            Dir::Received => tokens.text,
            Dir::Error => tokens.burn,
        };
        (text.as_str(), colour)
    });
    kit::panel_natural(ui, 280.0);
    let height = kit::panel_body_height(ui).unwrap_or(280.0);
    kit::log_view(ui, lines, height, tokens);
}

/// The Terminal panel's footer: a line to type commands into, Send and Clear, and the status.
pub fn terminal_footer(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let link = &mut state.link;
    let ready = link.connected() && !link.busy();
    if !link.connected() {
        ui.weak(t("run.connect"));
    } else if link.busy() {
        ui.weak(t("terminal.busy"));
    }
    let mut command = std::mem::take(&mut link.command);
    let entered = kit::command_in(ui, &mut command, t("terminal.hint"), ready);
    let [send, clear] = pair(
        ui,
        (t("terminal.send"), ready && !command.trim().is_empty()),
        (t("terminal.clear"), !link.log.is_empty()),
        tokens,
    );
    if (entered || send) && ready {
        link.send_line(&command);
        command.clear();
    }
    if clear {
        link.log.clear();
    }
    link.command = command;
    status_line(ui, state, tokens);
}

/// Seconds as minutes and seconds (and hours from an hour on), in the given units.
fn clock(secs: f64, [hours, minutes, seconds]: [&str; 3]) -> String {
    let s = if secs.is_finite() {
        secs.max(0.0).round() as u64
    } else {
        0
    };
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h} {hours} {m:02} {minutes} {s:02} {seconds}")
    } else {
        format!("{m} {minutes} {s:02} {seconds}")
    }
}

/// A duration in the words of the language: "12 Min. 05 Sek.", "12 min. 05 sec.".
fn duration(secs: f64) -> String {
    clock(
        secs,
        [t("time.hours"), t("time.minutes"), t("time.seconds")],
    )
}

fn run(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    let idle = state.link.idle();
    if !state.link.connected() {
        ui.weak(t("run.connect"));
    }
    let estimate = state.estimate_seconds();
    let frame = state
        .session
        .document
        .bounds()
        .map(|(lo, hi)| ([lo.x, lo.y], [hi.x, hi.y]));
    if let Some((lo, hi)) = frame {
        let size = format!("{:.2} × {:.2} mm", hi[0] - lo[0], hi[1] - lo[1]);
        kit::value_below(ui, t("run.frame_size"), &size, tokens);
    }
    if let Some((done, total)) = state.link.progress() {
        let share = done as f32 / total.max(1) as f32;
        kit::progress(ui, share, tokens);
        if let Some((n, of, name)) = state.link.operation() {
            let shown = format!("{n}/{of} · {name}");
            kit::value_below(ui, t("run.operation"), &shown, tokens);
        }
        if let Some(left) = state.link.remaining() {
            kit::value_below(ui, t("run.remaining"), &duration(left), tokens);
        }
        let label = if state.link.paused() {
            t("run.resume")
        } else {
            t("run.pause")
        };
        let [hold, stop] = pair(ui, (label, true), (t("run.stop"), true), tokens);
        if hold {
            state.link.hold();
        }
        if stop {
            state.link.stop();
        }
    } else {
        if let Some(secs) = estimate {
            kit::value_below(ui, t("run.estimate"), &duration(secs), tokens);
        }
        if button(ui, t("run.frame"), idle && frame.is_some(), tokens) {
            state.link.start(Kind::Frame, "", frame, None, Vec::new());
        }
        if button(ui, t("run.dry"), idle, tokens) {
            if let Some((code, ops)) = state.job_program() {
                state.link.start(Kind::DryRun, &code, frame, estimate, ops);
            }
        }
        if state.link.armed {
            ui.label(egui::RichText::new(t("run.warn")).color(tokens.burn));
            if button(ui, t("run.confirm"), idle, tokens) {
                if let Some((code, ops)) = state.job_program() {
                    state.link.start(Kind::Send, &code, frame, estimate, ops);
                }
            }
            if button(ui, t("run.cancel"), true, tokens) {
                state.link.armed = false;
            }
        } else if button(ui, t("run.send"), idle, tokens) {
            state.link.armed = true;
        }
    }
}

/// The Run card's footer: the status.
fn run_footer(ui: &mut egui::Ui, state: &mut State, tokens: &Tokens) {
    status_line(ui, state, tokens);
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn clock_reads_minutes_and_hours_and_survives_junk() {
        let de = ["Std.", "Min.", "Sek."];
        assert_eq!(clock(0.0, de), "0 Min. 00 Sek.");
        assert_eq!(clock(61.4, de), "1 Min. 01 Sek.");
        assert_eq!(clock(754.0, de), "12 Min. 34 Sek.");
        assert_eq!(clock(3725.0, de), "1 Std. 02 Min. 05 Sek.");
        assert_eq!(clock(f64::NAN, de), "0 Min. 00 Sek.");
        assert_eq!(clock(-5.0, de), "0 Min. 00 Sek.");
    }
}
