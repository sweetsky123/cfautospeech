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
        Dialog::EditCursor { x, y, error } => show_edit_cursor(ctx, app, x, y, error),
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
            let output = if multiline {
                egui::TextEdit::multiline(&mut value)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .show(ui)
            } else {
                egui::TextEdit::singleline(&mut value)
                    .desired_width(f32::INFINITY)
                    .show(ui)
            };
            let edit = output.response;
            let mut state = output.state;
            let mut request_focus = false;
            edit.context_menu(|ui| {
                let selection = state.cursor.char_range();
                let has_selection = selection.is_some_and(|range| !range.is_empty());
                if ui
                    .add_enabled(has_selection, egui::Button::new("剪切"))
                    .clicked()
                {
                    if let Some(selected) = selected_text(&value, selection) {
                        ui.ctx().copy_text(selected);
                        let cursor = replace_text_range(&mut value, selection, "");
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
                        request_focus = true;
                    }
                    ui.close();
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new("复制"))
                    .clicked()
                {
                    if let Some(selected) = selected_text(&value, selection) {
                        ui.ctx().copy_text(selected);
                    }
                    ui.close();
                }
                if ui.button("粘贴").clicked() {
                    if let Some(clipboard) = read_clipboard_text() {
                        let cursor = replace_text_range(&mut value, selection, &clipboard);
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
                        request_focus = true;
                    }
                    ui.close();
                }
                ui.separator();
                if ui.button("全选").clicked() {
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::select_all_str(&value)));
                    request_focus = true;
                    ui.close();
                }
            });
            if value.chars().count() > limit {
                value = value.chars().take(limit).collect();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(limit),
                    )));
            }
            state.store(ui.ctx(), edit.id);
            if request_focus {
                edit.request_focus();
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

fn show_edit_cursor(
    ctx: &egui::Context,
    app: &mut App,
    mut x: String,
    mut y: String,
    mut error: Option<String>,
) {
    let had_saved = app.cursor.saved_position.is_some();
    let modal = egui::Modal::new(egui::Id::unique("cursor_dialog"))
        .frame(dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(
                egui::RichText::new("修改光标坐标")
                    .size(14.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("分别填写 X、Y，不需要输入逗号；两个都留空保存即删除坐标。")
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_space(10.0);
            let mut edited = false;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("X")
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
                let x_response = ui.add(
                    egui::TextEdit::singleline(&mut x)
                        .desired_width(110.0)
                        .hint_text("0"),
                );
                if x_response.changed() {
                    sanitize_coordinate(&mut x);
                    edited = true;
                }
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Y")
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
                let y_response = ui.add(
                    egui::TextEdit::singleline(&mut y)
                        .desired_width(110.0)
                        .hint_text("0"),
                );
                if y_response.changed() {
                    sanitize_coordinate(&mut y);
                    edited = true;
                }
            });
            if edited {
                error = None;
            }
            if x.trim().is_empty() && y.trim().is_empty() {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(if had_saved {
                        "保存后将删除已存坐标"
                    } else {
                        "当前没有已存坐标"
                    })
                    .size(11.0)
                    .color(if had_saved {
                        theme::DANGER
                    } else {
                        theme::TEXT_DISABLED
                    }),
                );
            }
            if let Some(error) = &error {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(error).size(11.0).color(theme::DANGER));
            }
            ui.add_space(12.0);
            let mut action = ModalAction::None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::accent_button(ui, "保存", true) {
                    action = ModalAction::Save;
                }
                if ui.button("取消").clicked() {
                    action = ModalAction::Cancel;
                }
            });
            action
        });
    match modal.inner {
        ModalAction::Save => {
            let x_text = x.trim();
            let y_text = y.trim();
            if x_text.is_empty() && y_text.is_empty() {
                app.set_saved_position(None);
            } else if x_text.is_empty() || y_text.is_empty() {
                app.dialog = Some(Dialog::EditCursor {
                    x,
                    y,
                    error: Some("X 和 Y 都需要填写，或都留空删除坐标".to_owned()),
                });
            } else {
                match (x_text.parse::<i32>(), y_text.parse::<i32>()) {
                    (Ok(x), Ok(y)) => app.set_saved_position(Some(model::Position { x, y })),
                    _ => {
                        app.dialog = Some(Dialog::EditCursor {
                            x,
                            y,
                            error: Some("坐标必须是 32 位整数".to_owned()),
                        });
                    }
                }
            }
        }
        ModalAction::Cancel => {}
        ModalAction::Confirm | ModalAction::None => {
            if !modal.should_close() {
                app.dialog = Some(Dialog::EditCursor { x, y, error });
            }
        }
    }
}

fn sanitize_coordinate(value: &mut String) {
    let mut result = String::with_capacity(value.len());
    for (index, character) in value.chars().enumerate() {
        if character.is_ascii_digit() || (index == 0 && character == '-') {
            result.push(character);
        }
    }
    if result.chars().count() > 11 {
        result = result.chars().take(11).collect();
    }
    if &result != value {
        *value = result;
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

fn selected_text(value: &str, range: Option<egui::text::CCursorRange>) -> Option<String> {
    let range = range?;
    let chars = range.as_sorted_char_range();
    let start = chars.start.0;
    let end = chars.end.0;
    if start >= end {
        return None;
    }
    Some(value.chars().skip(start).take(end - start).collect())
}

fn replace_text_range(
    value: &mut String,
    range: Option<egui::text::CCursorRange>,
    insert: &str,
) -> egui::text::CCursor {
    let chars: Vec<char> = value.chars().collect();
    let length = chars.len();
    let (start, end) = range
        .map(|range| {
            let chars = range.as_sorted_char_range();
            (chars.start.0.min(length), chars.end.0.min(length))
        })
        .unwrap_or((length, length));
    let mut result = String::with_capacity(value.len() + insert.len());
    result.extend(chars[..start].iter());
    result.push_str(insert);
    result.extend(chars[end..].iter());
    *value = result;
    egui::text::CCursor::new(start + insert.chars().count())
}

fn read_clipboard_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok()
}

fn dialog_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(theme::SURFACE)
        .stroke(egui::Stroke::new(1.0, theme::BORDER_STRONG))
        .corner_radius(egui::CornerRadius::same(2))
        .inner_margin(egui::Margin::same(16))
}
