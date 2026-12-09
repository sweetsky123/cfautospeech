//! 左侧工作区列表。

use eframe::egui;

use crate::app::App;
use crate::theme;

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    egui::Panel::left("workspaces")
        .exact_size(220.0)
        .resizable(false)
        .show_separator_line(true)
        .frame(egui::Frame::NONE.fill(theme::SURFACE))
        .show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format!("工作区 ({})", app.workspaces.len()))
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            });
            ui.add_space(4.0);

            let footer_height = 36.0;
            let list_height = (ui.available_height() - footer_height).max(0.0);
            egui::ScrollArea::vertical()
                .max_height(list_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    let count = app.workspaces.len();
                    for index in 0..count {
                        workspace_row(ui, app, index);
                    }
                });

            new_workspace_row(ui, app);
        });
}

fn workspace_row(ui: &mut egui::Ui, app: &mut App, index: usize) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    let selected = app.active_workspace == index;
    if ui.is_rect_visible(rect) {
        let background = if selected {
            theme::SELECTED_ROW
        } else if response.hovered() {
            theme::ROW_HOVER
        } else {
            theme::SURFACE
        };
        let painter = ui.painter();
        painter.rect_filled(rect, egui::CornerRadius::ZERO, background);
        if selected {
            let bar = egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
            painter.rect_filled(bar, egui::CornerRadius::ZERO, theme::ACCENT);
        }
        let workspace = &app.workspaces[index];
        let enabled = workspace
            .messages
            .iter()
            .filter(|message| message.enabled)
            .count();
        painter.text(
            egui::pos2(rect.left() + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &workspace.name,
            egui::FontId::proportional(theme::FONT_BODY),
            if selected {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
        painter.text(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{enabled}/{}", workspace.messages.len()),
            egui::FontId::monospace(11.0),
            theme::TEXT_DISABLED,
        );
    }
    if response.clicked() {
        app.switch_workspace(index);
    }
}

fn new_workspace_row(ui: &mut egui::Ui, app: &mut App) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::ROW_HOVER);
        }
        painter.line_segment(
            [rect.left_top(), rect.right_top()],
            egui::Stroke::new(1.0, theme::BORDER),
        );
        painter.text(
            egui::pos2(rect.left() + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "+ 新建工作区",
            egui::FontId::proportional(theme::FONT_BODY),
            if response.hovered() {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
    }
    if response.clicked() {
        app.new_workspace();
    }
}
