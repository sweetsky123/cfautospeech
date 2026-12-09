//! 深色主题。颜色与字号只在这里定义，界面代码不写死数值。

use eframe::egui;
use eframe::egui::Color32;

use crate::model::RunState;

pub const BACKGROUND: Color32 = Color32::from_rgb(0x10, 0x14, 0x18);
pub const SURFACE: Color32 = Color32::from_rgb(0x16, 0x1B, 0x21);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x1D, 0x24, 0x2C);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x31, 0x3A);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x3A, 0x43, 0x4E);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xE6, 0xED, 0xF3);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9B, 0xA7, 0xB4);
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(0x6B, 0x76, 0x83);
pub const ACCENT: Color32 = Color32::from_rgb(0xE8, 0xB3, 0x39);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xF5, 0xC3, 0x49);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0xC9, 0x9A, 0x2C);
pub const SUCCESS: Color32 = Color32::from_rgb(0x2E, 0xA0, 0x43);
pub const SUCCESS_BG: Color32 = Color32::from_rgb(0x15, 0x2B, 0x1C);
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x51, 0x49);
pub const DANGER_BG: Color32 = Color32::from_rgb(0x33, 0x1D, 0x1D);
pub const INFO: Color32 = Color32::from_rgb(0x58, 0xA6, 0xFF);
pub const SELECTED_ROW: Color32 = Color32::from_rgb(0x20, 0x27, 0x2F);
pub const ROW_HOVER: Color32 = Color32::from_rgb(0x1A, 0x21, 0x2A);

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
