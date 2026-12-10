//! 小弹窗。文本编辑与删除确认都用模态框。

use eframe::egui;

use crate::app::{App, Dialog, TextTarget};
use crate::model;
use crate::theme;
use crate::ui::widgets;

const WORKSPACE_NAME_MAX_CHARS: usize = 50;

enum ModalAction {
    None,
    Save,
    Confirm,
    Cancel,
}

pub fn show(ctx: &egui::Context, app: &mut App) {
    let Some(dialog) = app.dialog.take() else {
        return;
    };
    match dialog {
        Dialog::Text { target, value } => show_text(ctx, app, target, value),
        Dialog::ConfirmDeleteMessage { index } => show_confirm(
            ctx,
            app,
            Dialog::ConfirmDeleteMessage { index },
            "确认删除该条消息？",
            None,
            |app| app.delete_message(index),
        ),
        Dialog::ConfirmDeleteWorkspace { index } => show_confirm(
            ctx,
            app,
            Dialog::ConfirmDeleteWorkspace { index },
            "确认删除该工作区？",
            Some("其全部消息将一并删除。"),
            |app| app.delete_workspace(index),
        ),
        Dialog::Settings => show_settings(ctx, app),
    }
}

fn show_text(ctx: &egui::Context, app: &mut App, target: TextTarget, mut value: String) {
    let multiline = matches!(
        target,
        TextTarget::NewMessage | TextTarget::EditMessage { .. }
    );
    let limit = if multiline {
        model::MESSAGE_MAX_CHARS
    } else {
        WORKSPACE_NAME_MAX_CHARS
    };
    let modal = egui::Modal::new(egui::Id::unique("text_dialog"))
        .frame(dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(
                egui::RichText::new(title(target))
                    .size(14.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(8.0);
            let edit = if multiline {
                ui.add(
                    egui::TextEdit::multiline(&mut value)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                )
            } else {
                ui.add(egui::TextEdit::singleline(&mut value).desired_width(f32::INFINITY))
            };
            if edit.changed() && value.chars().count() > limit {
                value = value.chars().take(limit).collect();
            }
            if multiline {
                ui.label(
                    egui::RichText::new(format!("{}/{}", value.chars().count(), limit))
                        .size(11.0)
                        .color(theme::TEXT_DISABLED),
                );
            }
            ui.add_space(12.0);
            let mut action = ModalAction::None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::accent_button(ui, "保存", !value.trim().is_empty()) {
                    action = ModalAction::Save;
                }
                if ui.button("取消").clicked() {
                    action = ModalAction::Cancel;
                }
            });
            action
        });
    match modal.inner {
        ModalAction::Save => apply_text(app, target, value),
        ModalAction::Cancel => {}
        _ => {
            if !modal.should_close() {
                app.dialog = Some(Dialog::Text { target, value });
            }
        }
    }
}

enum SettingsAction {
    None,
    OpenConfig,
    OpenLogs,
    Close,
}

fn show_settings(ctx: &egui::Context, app: &mut App) {
    let config_path = app.config_path();
    let config_dir = app.config_dir();
    let logs_dir = app.logs_dir().to_path_buf();
    let modal = egui::Modal::new(egui::Id::unique("settings_dialog"))
        .frame(dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(
                egui::RichText::new("设置")
                    .size(14.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!("版本 {}", env!("CARGO_PKG_VERSION")))
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("配置文件")
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.label(
                egui::RichText::new(config_path.display().to_string())
                    .monospace()
                    .size(11.0)
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("日志目录")
                    .size(12.0)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.label(
                egui::RichText::new(logs_dir.display().to_string())
                    .monospace()
                    .size(11.0)
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(10.0);
            if ui.checkbox(&mut app.logging_enabled, "记录日志").changed() {
                app.mark_dirty();
            }
            ui.label(
                egui::RichText::new("关闭后重启程序生效，已有日志不会删除")
                    .size(11.0)
                    .color(theme::TEXT_DISABLED),
            );
            ui.add_space(12.0);
            let mut action = SettingsAction::None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("关闭").clicked() {
                    action = SettingsAction::Close;
                }
                if ui.button("打开日志目录").clicked() {
                    action = SettingsAction::OpenLogs;
                }
                if ui.button("打开配置目录").clicked() {
                    action = SettingsAction::OpenConfig;
                }
            });
            action
        });
    match modal.inner {
        SettingsAction::OpenConfig => app.open_folder(&config_dir),
        SettingsAction::OpenLogs => app.open_folder(&logs_dir),
        SettingsAction::Close => {}
        SettingsAction::None => {
            if !modal.should_close() {
                app.dialog = Some(Dialog::Settings);
            }
        }
    }
}

fn show_confirm<F: FnOnce(&mut App)>(
    ctx: &egui::Context,
    app: &mut App,
    dialog: Dialog,
    title: &str,
    detail: Option<&str>,
    on_confirm: F,
) {
    let modal = egui::Modal::new(egui::Id::unique("confirm_dialog"))
        .frame(dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(
                egui::RichText::new(title)
                    .size(13.0)
                    .color(theme::TEXT_PRIMARY),
            );
            if let Some(detail) = detail {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(detail)
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            }
            ui.add_space(12.0);
            let mut action = ModalAction::None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::danger_button(ui, "删除") {
                    action = ModalAction::Confirm;
                }
                if ui.button("取消").clicked() {
                    action = ModalAction::Cancel;
                }
            });
            action
        });
    match modal.inner {
        ModalAction::Confirm => on_confirm(app),
        ModalAction::Cancel | ModalAction::Save => {}
        ModalAction::None => {
            if !modal.should_close() {
                app.dialog = Some(dialog);
            }
        }
    }
}

fn apply_text(app: &mut App, target: TextTarget, value: String) {
    match target {
        TextTarget::NewWorkspace => {
            let name = value.trim();
            if !name.is_empty() {
                app.add_workspace_with_name(name.to_owned());
            }
        }
        TextTarget::RenameWorkspace { index } => {
            let name = value.trim();
            if !name.is_empty() {
                app.rename_workspace(index, name.to_owned());
            }
        }
        TextTarget::NewMessage => {
            if !value.trim().is_empty() {
                app.add_message(value);
            }
        }
        TextTarget::EditMessage { index } => {
            if !value.trim().is_empty() {
                app.update_message_text(index, value);
            }
        }
    }
}

fn title(target: TextTarget) -> &'static str {
    match target {
        TextTarget::NewWorkspace => "新建工作区",
        TextTarget::RenameWorkspace { .. } => "重命名工作区",
        TextTarget::NewMessage => "新建消息",
        TextTarget::EditMessage { .. } => "编辑消息",
    }
}

fn dialog_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(theme::SURFACE)
        .stroke(egui::Stroke::new(1.0, theme::BORDER_STRONG))
        .corner_radius(egui::CornerRadius::same(2))
        .inner_margin(egui::Margin::same(16))
}
