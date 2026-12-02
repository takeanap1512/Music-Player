use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    #[default]
    Graphite,
    YtmRs,
    FluentDark,
    AppleMusic,
    Material3,
    Light,
}

impl ThemeId {
    pub const ALL: [ThemeId; 6] = [
        ThemeId::Graphite,
        ThemeId::YtmRs,
        ThemeId::FluentDark,
        ThemeId::AppleMusic,
        ThemeId::Material3,
        ThemeId::Light,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Graphite => "Graphite (Mặc định)",
            Self::YtmRs => "ytm-rs Red",
            Self::FluentDark => "Windows 11 Fluent",
            Self::AppleMusic => "Apple Music",
            Self::Material3 => "Material 3",
            Self::Light => "Light Mode",
        }
    }

    pub fn accent(self) -> egui::Color32 {
        match self {
            Self::Graphite => egui::Color32::from_rgb(232, 163, 61),
            Self::YtmRs => egui::Color32::from_rgb(255, 78, 69),
            Self::FluentDark => egui::Color32::from_rgb(96, 205, 255),
            Self::AppleMusic => egui::Color32::from_rgb(250, 45, 72),
            Self::Material3 => egui::Color32::from_rgb(168, 199, 250),
            Self::Light => egui::Color32::from_rgb(217, 119, 6),
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let accent = self.accent();
        let mut visuals = if self == Self::Light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };

        match self {
            Self::Graphite => {
                visuals.panel_fill = egui::Color32::from_rgb(20, 20, 21);
                visuals.window_fill = egui::Color32::from_rgb(25, 25, 27);
                visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(35, 35, 37);
                visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(46, 46, 49);
            }
            Self::YtmRs => {
                visuals.panel_fill = egui::Color32::from_rgb(12, 12, 14);
                visuals.window_fill = egui::Color32::from_rgb(20, 20, 22);
                visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(30, 30, 34);
                visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(45, 45, 50);
            }
            Self::FluentDark => {
                visuals.panel_fill = egui::Color32::from_rgb(32, 32, 32);
                visuals.window_fill = egui::Color32::from_rgb(40, 40, 40);
                visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(50, 50, 52);
                visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(64, 64, 68);
            }
            Self::AppleMusic => {
                visuals.panel_fill = egui::Color32::from_rgb(18, 14, 16);
                visuals.window_fill = egui::Color32::from_rgb(28, 22, 25);
                visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(40, 32, 36);
                visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(56, 44, 49);
            }
            Self::Material3 => {
                visuals.panel_fill = egui::Color32::from_rgb(19, 19, 24);
                visuals.window_fill = egui::Color32::from_rgb(27, 27, 34);
                visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(39, 39, 49);
                visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(52, 52, 65);
            }
            Self::Light => {
                visuals.panel_fill = egui::Color32::from_rgb(245, 245, 247);
                visuals.window_fill = egui::Color32::from_rgb(255, 255, 255);
            }
        }

        visuals.widgets.active.bg_fill = accent;
        visuals.selection.bg_fill = accent;
        visuals.selection.stroke = egui::Stroke::new(
            1.0,
            if self == Self::Light {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgb(20, 20, 20)
            },
        );
        ctx.set_visuals(visuals);
    }
}
