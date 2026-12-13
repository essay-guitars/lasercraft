//! The panels (for now only the Browser) and where each one currently sits.

use ui_kit::{PanelState, PanelText, Place};
use ui_text::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelId {
    Browser,
    Attributes,
    Operations,
    /// The controller's conversation, beside the work while a device is connected.
    Terminal,
}

/// The workspaces: what the panels show. They share one document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Workspace {
    Machine,
    #[default]
    Design,
    Program,
    Laser,
}

impl Workspace {
    pub const ALL: [Self; 4] = [Self::Machine, Self::Design, Self::Program, Self::Laser];

    pub fn title(self) -> &'static str {
        match self {
            Self::Machine => t("workspace.machine"),
            Self::Design => t("workspace.design"),
            Self::Program => t("workspace.program"),
            Self::Laser => t("workspace.laser"),
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::Machine => t("workspace.machine.detail"),
            Self::Design => t("workspace.design.detail"),
            Self::Program => t("workspace.program.detail"),
            Self::Laser => t("workspace.laser.detail"),
        }
    }

    /// The panels this workspace shows.
    pub fn shows(self, p: PanelId) -> bool {
        match self {
            Self::Design => matches!(p, PanelId::Browser | PanelId::Attributes),
            Self::Program => matches!(p, PanelId::Browser | PanelId::Operations),
            Self::Laser => p == PanelId::Terminal,
            Self::Machine => false,
        }
    }
}

impl PanelId {
    pub const ALL: [Self; 4] = [
        Self::Browser,
        Self::Attributes,
        Self::Operations,
        Self::Terminal,
    ];

    fn index(self) -> usize {
        self as usize
    }

    /// A stable name for the panel's area.
    pub fn key(self) -> &'static str {
        match self {
            Self::Browser => "panel-browser",
            Self::Attributes => "panel-attributes",
            Self::Operations => "panel-operations",
            Self::Terminal => "panel-terminal",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Browser => t("panel.browser"),
            Self::Attributes => t("panel.attributes"),
            Self::Operations => t("panel.operations"),
            Self::Terminal => t("device.terminal"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Panels {
    states: [PanelState; 4],
    /// The widths of the left and the right column.
    pub columns: [f32; 2],
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            states: [
                PanelState::new(Place::Left),
                PanelState::new(Place::Right),
                PanelState::new(Place::Left),
                PanelState::new(Place::Right),
            ],
            columns: [260.0, 260.0],
        }
    }
}

impl Panels {
    pub fn get(&self, p: PanelId) -> PanelState {
        self.states[p.index()]
    }

    pub fn set(&mut self, p: PanelId, state: PanelState) {
        self.states[p.index()] = state;
    }
}

pub fn text() -> PanelText<'static> {
    PanelText {
        collapse: t("panel.collapse"),
        expand: t("panel.expand"),
        left: t("panel.left"),
        right: t("panel.right"),
        floating: t("panel.floating"),
        close: t("panel.close"),
        more: t("panel.more"),
        maximize: t("panel.maximize"),
        restore: t("panel.restore"),
        resize: t("panel.resize"),
    }
}
