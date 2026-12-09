//! 自绘小控件。egui 没有现成开关，这里手绘。

use eframe::egui;

use crate::theme;

#[derive(Clone, Copy)]
pub enum Icon {
    Edit,
    Copy,
    Delete,
}

pub fn toggle(ui: &mut egui::Ui, value: &mut bool, tooltip: &str) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(36.0, 20.0), egui::Sense::click());
    if response.clicked() || keyboard_activated(ui, &response) {
        *value = !*value;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let track = egui::Rect::from_center_size(rect.center(), egui::vec2(36.0, 16.0));
        let fill = if *value {
            theme::SUCCESS
        } else {
            theme::TEXT_DISABLED
        };
        let knob_x = if *value {
            track.right() - 8.0
        } else {
            track.left() + 8.0
        };
        let painter = ui.painter();
        painter.rect_filled(track, egui::CornerRadius::same(2), fill);
        painter.circle_filled(egui::pos2(knob_x, track.center().y), 6.0, theme::BACKGROUND);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *value, tooltip));
    response.on_hover_text(tooltip)
}

pub fn accent_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 24.0), sense);
    let activated = enabled && (response.clicked() || keyboard_activated(ui, &response));
    if ui.is_rect_visible(rect) {
        let fill = if !enabled {
            theme::SURFACE
        } else if response.is_pointer_button_down_on() {
            theme::ACCENT_PRESSED
        } else if response.hovered() {
            theme::ACCENT_HOVER
        } else {
            theme::ACCENT
        };
        let text_color = if enabled {
            theme::BACKGROUND
        } else {
            theme::TEXT_DISABLED
        };
        let painter = ui.painter();
        painter.rect_filled(rect, egui::CornerRadius::same(2), fill);
        if !enabled {
            stroke_rect(painter, rect, egui::Stroke::new(1.0, theme::BORDER));
        }
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(13.0),
            text_color,
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    activated
}

pub fn danger_button(ui: &mut egui::Ui, text: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 24.0), egui::Sense::click());
    let activated = response.clicked() || keyboard_activated(ui, &response);
    if ui.is_rect_visible(rect) {
        let fill = if response.is_pointer_button_down_on() {
            theme::ACCENT_PRESSED
        } else {
            theme::DANGER
        };
        let painter = ui.painter();
        painter.rect_filled(rect, egui::CornerRadius::same(2), fill);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(13.0),
            theme::BACKGROUND,
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    activated
}

pub fn keyboard_activated(ui: &egui::Ui, response: &egui::Response) -> bool {
    response.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        })
}

pub fn paint_icon(painter: &egui::Painter, rect: egui::Rect, icon: Icon, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.2, color);
    let center = rect.center();
    match icon {
        Icon::Edit => {
            painter.line_segment(
                [
                    center + egui::vec2(-4.0, 3.0),
                    center + egui::vec2(3.0, -4.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + egui::vec2(-5.0, 4.0),
                    center + egui::vec2(-4.0, 3.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + egui::vec2(3.0, -4.0),
                    center + egui::vec2(4.0, -5.0),
                ],
                stroke,
            );
        }
        Icon::Copy => {
            for offset in [egui::vec2(-2.0, -2.0), egui::vec2(2.0, 2.0)] {
                let square = egui::Rect::from_center_size(center + offset, egui::vec2(9.0, 9.0));
                stroke_rect(painter, square, stroke);
            }
        }
        Icon::Delete => {
            painter.line_segment(
                [
                    center + egui::vec2(-4.0, -4.0),
                    center + egui::vec2(4.0, 4.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + egui::vec2(-4.0, 4.0),
                    center + egui::vec2(4.0, -4.0),
                ],
                stroke,
            );
        }
    }
}

// rect_stroke 在 0.38 需要额外参数，这里用四条边线，行为稳定。
pub fn stroke_rect(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    painter.line_segment([rect.left_top(), rect.right_top()], stroke);
    painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_bottom(), rect.left_bottom()], stroke);
    painter.line_segment([rect.left_bottom(), rect.left_top()], stroke);
}
