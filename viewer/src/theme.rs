//! Colours and spacing of the window.

use eframe::egui::{self, Color32, CornerRadius, Stroke};

/// Highlight for active controls and markers.
pub const ACCENT: Color32 = Color32::from_rgb(238, 196, 122);
/// Faded accent for selected buttons.
const ACCENT_DIM: Color32 = Color32::from_rgb(104, 84, 54);
/// Headings.
pub const STRONG: Color32 = Color32::from_rgb(236, 238, 244);
/// Secondary text.
pub const MUTED: Color32 = Color32::from_rgb(146, 151, 168);
/// Grid lines and outlines.
pub const GRID: Color32 = Color32::from_rgb(38, 41, 54);
/// Side panel.
pub const PANEL: Color32 = Color32::from_rgb(20, 21, 29);
/// Area behind the pictures.
pub const SPACE: Color32 = Color32::from_rgb(11, 12, 17);

/// Applies the dark theme to `ctx`. Light on a screen needs a dark room.
pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = SPACE;
    visuals.selection.bg_fill = ACCENT_DIM;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.slider_trailing_fill = true;

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(6);
    }

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(40, 43, 56);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(34, 36, 47);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 50, 64);
    visuals.widgets.active.weak_bg_fill = ACCENT_DIM;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, GRID);

    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.slider_width = 150.0;
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}
