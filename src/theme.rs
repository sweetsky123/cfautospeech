//! 深色主题。低亮度莫奈配色，颜色与字号只在这里定义。

use eframe::egui;
use eframe::egui::Color32;

use crate::model::RunState;

pub const BACKGROUND: Color32 = Color32::from_rgb(0x0D, 0x13, 0x19);
pub const SURFACE: Color32 = Color32::from_rgb(0x13, 0x1D, 0x25);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x1B, 0x28, 0x31);
pub const BORDER: Color32 = Color32::from_rgb(0x25, 0x34, 0x41);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x35, 0x49, 0x58);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xDF, 0xE8, 0xE6);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x97, 0xA9, 0xAC);
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(0x64, 0x75, 0x7A);
pub const ACCENT: Color32 = Color32::from_rgb(0xD2, 0xA2, 0x4C);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xE2, 0xB4, 0x5F);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0xB4, 0x86, 0x3A);
pub const SUCCESS: Color32 = Color32::from_rgb(0x6F, 0xA9, 0x8A);
pub const SUCCESS_BG: Color32 = Color32::from_rgb(0x14, 0x26, 0x1D);
pub const DANGER: Color32 = Color32::from_rgb(0xC9, 0x7B, 0x72);
pub const DANGER_BG: Color32 = Color32::from_rgb(0x2A, 0x19, 0x17);
pub const INFO: Color32 = Color32::from_rgb(0x86, 0xA8, 0xC4);
pub const SELECTED_ROW: Color32 = Color32::from_rgb(0x1E, 0x2B, 0x36);
pub const ROW_HOVER: Color32 = Color32::from_rgb(0x17, 0x22, 0x2B);

pub const FONT_BODY: f32 = 13.0;
pub const FONT_SMALL: f32 = 12.0;
pub const FONT_HEADING: f32 = 16.0;

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = dark_visuals();
        style.spacing.item_spacing = egui::vec2(4.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        style.spacing.interact_size = egui::vec2(28.0, 24.0);
        style.spacing.window_margin = egui::Margin::same(8);
        style.spacing.menu_margin = egui::Margin::same(4);
        style.spacing.indent = 12.0;
        style.animation_time = 0.0;
        style.text_styles = [
            (
                egui::TextStyle::Heading,
                egui::FontId::proportional(FONT_HEADING),
            ),
            (egui::TextStyle::Body, egui::FontId::proportional(FONT_BODY)),
            (egui::TextStyle::Monospace, egui::FontId::monospace(12.0)),
            (
                egui::TextStyle::Button,
                egui::FontId::proportional(FONT_BODY),
            ),
            (
                egui::TextStyle::Small,
                egui::FontId::proportional(FONT_SMALL),
            ),
        ]
        .into();
    });
}

pub fn run_state_color(state: RunState) -> Color32 {
    match state {
        RunState::Running => SUCCESS,
        RunState::Disabled => TEXT_DISABLED,
        RunState::Idle | RunState::Stopped => TEXT_SECONDARY,
    }
}

fn dark_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = SURFACE;
    visuals.window_stroke = egui::Stroke::new(1.0, BORDER_STRONG);
    visuals.window_corner_radius = egui::CornerRadius::same(2);
    visuals.menu_corner_radius = egui::CornerRadius::same(2);
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.faint_bg_color = ROW_HOVER;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.selection.bg_fill = SELECTED_ROW;
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.hyperlink_color = INFO;
    visuals.warn_fg_color = ACCENT;
    visuals.error_fg_color = DANGER;
    visuals.widgets = egui::style::Widgets {
        noninteractive: widget_visual(SURFACE, SURFACE, BORDER, TEXT_PRIMARY),
        inactive: widget_visual(SURFACE, SURFACE, BORDER, TEXT_PRIMARY),
        hovered: widget_visual(SURFACE_HOVER, SURFACE_HOVER, BORDER_STRONG, TEXT_PRIMARY),
        active: widget_visual(SELECTED_ROW, SELECTED_ROW, BORDER_STRONG, TEXT_PRIMARY),
        open: widget_visual(SURFACE_HOVER, SURFACE_HOVER, BORDER_STRONG, TEXT_PRIMARY),
    };
    visuals
}

fn widget_visual(
    bg: Color32,
    weak_bg: Color32,
    border: Color32,
    text: Color32,
) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: weak_bg,
        bg_stroke: egui::Stroke::new(1.0, border),
        corner_radius: egui::CornerRadius::same(2),
        fg_stroke: egui::Stroke::new(1.0, text),
        expansion: 0.0,
    }
}
