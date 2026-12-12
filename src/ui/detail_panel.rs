//! 右侧详情面板。上段工作区设置，下段全局设置。

use eframe::egui;

use crate::app::App;
use crate::clock;
use crate::model::{PostEnterClickMode, SendMode, TextInputMode};
use crate::theme;

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    egui::Panel::right("details")
        .exact_size(300.0)
        .resizable(false)
        .show_separator_line(true)
        .frame(
            egui::Frame::NONE
                .fill(theme::SURFACE)
                .inner_margin(egui::Margin::same(12)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    section_header(ui, "工作区设置");
                    workspace_section(ui, app);
                    section_header(ui, "全局设置");
                    global_section(ui, app);
                });
        });
}

fn section_header(ui: &mut egui::Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(text)
            .size(theme::FONT_SMALL)
            .color(theme::TEXT_SECONDARY),
    );
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(6.0);
}

fn workspace_section(ui: &mut egui::Ui, app: &mut App) {
    let mut changed = false;
    {
        let workspace = &mut app.workspaces[app.active_workspace];
        egui::Grid::new("workspace_settings")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                label(ui, "名称");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut workspace.name).desired_width(150.0))
                    .changed();
                ui.end_row();

                label(ui, "发送模式");
                ui.horizontal(|ui| {
                    changed |= ui
                        .radio_value(
                            &mut workspace.settings.send_mode,
                            SendMode::Sequential,
                            "顺序",
                        )
                        .changed();
                    changed |= ui
                        .radio_value(&mut workspace.settings.send_mode, SendMode::Random, "随机")
                        .changed();
                });
                ui.end_row();

                label(ui, "循环");
                ui.horizontal(|ui| {
                    changed |= ui
                        .radio_value(&mut workspace.settings.loop_continuously, true, "连续循环")
                        .changed();
                    changed |= ui
                        .radio_value(&mut workspace.settings.loop_continuously, false, "单轮停止")
                        .changed();
                });
                ui.end_row();

                label(ui, "启动延迟");
                ui.horizontal(|ui| {
                    let response = ui.add(
                        egui::DragValue::new(&mut workspace.settings.start_delay_ms)
                            .range(0..=60000)
                            .speed(10),
                    );
                    changed |= response.changed();
                    response.on_hover_text("启动后等待多久再发送第一条消息");
                    unit(ui, "ms");
                });
                ui.end_row();

                label(ui, "发送间隔");
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut workspace.settings.interval_ms)
                                .range(0..=60000)
                                .speed(10),
                        )
                        .changed();
                    unit(ui, "ms");
                });
                ui.end_row();

                label(ui, "循环间隔");
                ui.horizontal(|ui| {
                    let response = ui.add(
                        egui::DragValue::new(&mut workspace.settings.loop_delay_ms)
                            .range(0..=60000)
                            .speed(10),
                    );
                    changed |= response.changed();
                    response.on_hover_text("一轮消息全部发送完成后，等待多久再开始下一轮");
                    unit(ui, "ms");
                });
                ui.end_row();

                label(ui, "回车延迟");
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut workspace.settings.enter_delay_ms)
                                .range(0..=60000)
                                .speed(10),
                        )
                        .changed();
                    unit(ui, "ms");
                });
                ui.end_row();

                label(ui, "打字间隔");
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut workspace.settings.typing_interval_ms)
                                .range(0..=5000)
                                .speed(5),
                        )
                        .changed();
                    unit(ui, "ms");
                });
                ui.end_row();

                label(ui, "随机后缀");
                ui.horizontal(|ui| {
                    changed |= ui
                        .checkbox(&mut workspace.settings.random_suffix_enabled, "启用")
                        .on_hover_text("每次发送在消息原文后随机追加字符，连续两次不同")
                        .changed();
                    changed |= ui
                        .add_enabled(
                            workspace.settings.random_suffix_enabled,
                            egui::DragValue::new(&mut workspace.settings.random_suffix_count)
                                .range(1..=32)
                                .speed(1),
                        )
                        .changed();
                    unit(ui, "个");
                });
                ui.end_row();
            });
        if changed {
            workspace.updated_at = clock::now_rfc3339();
        }
    }
    if changed {
        app.mark_dirty();
    }
}

fn global_section(ui: &mut egui::Ui, app: &mut App) {
    let mut changed = false;

    ui.horizontal(|ui| {
        label(ui, "全局快捷键");
        let text = if app.recording_hotkey {
            "按下快捷键".to_owned()
        } else {
            app.hotkey_text.clone()
        };
        if ui
            .add(
                egui::Button::new(egui::RichText::new(text).monospace().size(12.0))
                    .min_size(egui::vec2(110.0, 22.0)),
            )
            .clicked()
        {
            app.toggle_hotkey_recording();
        }
    });
    if app.recording_hotkey {
        ui.label(
            egui::RichText::new("按 Esc 取消；可带 Ctrl/Alt/Shift，或使用单个功能键")
                .size(11.0)
                .color(theme::TEXT_DISABLED),
        );
    } else {
        ui.label(
            egui::RichText::new("单键仅支持 F1-F11、F13-F20，会全局占用该键")
                .size(11.0)
                .color(theme::TEXT_DISABLED),
        );
    }
    ui.add_space(6.0);

    label(ui, "文本输入");
    ui.horizontal(|ui| {
        changed |= ui
            .radio_value(
                &mut app.text_input_mode,
                TextInputMode::Keyboard,
                "键盘事件",
            )
            .changed();
        changed |= ui
            .radio_value(
                &mut app.text_input_mode,
                TextInputMode::Clipboard,
                "剪贴板粘贴",
            )
            .changed();
    });
    ui.label(
        egui::RichText::new("游戏内中文建议剪贴板，需目标支持 Ctrl+V")
            .size(11.0)
            .color(theme::TEXT_DISABLED),
    );
    ui.add_space(6.0);

    changed |= ui
        .checkbox(&mut app.cursor.capture_on_start, "本次启动保存光标位置")
        .changed();
    ui.label(
        egui::RichText::new("按下快捷键时记录，记录后自动取消勾选")
            .size(11.0)
            .color(theme::TEXT_DISABLED),
    );

    let has_saved = app.cursor.saved_position.is_some();
    ui.add_enabled_ui(has_saved, |ui| {
        changed |= ui
            .checkbox(&mut app.cursor.use_saved_position, "使用已保存的光标位置")
            .changed();
    });
    ui.add_space(6.0);

    label(ui, "回车后点击");
    ui.add_space(2.0);
    changed |= ui
        .radio_value(
            &mut app.cursor.post_enter_click_mode,
            PostEnterClickMode::None,
            "无",
        )
        .changed();
    changed |= ui
        .radio_value(
            &mut app.cursor.post_enter_click_mode,
            PostEnterClickMode::CurrentPosition,
            "当前位置点击",
        )
        .changed();
    ui.add_enabled_ui(has_saved, |ui| {
        changed |= ui
            .radio_value(
                &mut app.cursor.post_enter_click_mode,
                PostEnterClickMode::SavedPosition,
                "移动到已存位置点击",
            )
            .changed();
    });
    changed |= ui
        .checkbox(&mut app.cursor.click_before_enter, "输入完成后点击鼠标左键")
        .changed();
    ui.label(
        egui::RichText::new("在按下回车前，于当前位置点击")
            .size(11.0)
            .color(theme::TEXT_DISABLED),
    );
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        label(ui, "已启用条目");
        value(
            ui,
            format!(
                "{}/{}",
                app.enabled_message_count(),
                app.workspace().messages.len()
            ),
        );
    });
    let saved_text = match app.cursor.saved_position {
        Some(position) => format!("({}, {})", position.x, position.y),
        None => "未保存".to_owned(),
    };
    let mut edit_cursor = false;
    ui.horizontal(|ui| {
        label(ui, "已保存光标");
        value(ui, saved_text);
        ui.add_space(4.0);
        edit_cursor = ui
            .small_button("修改")
            .on_hover_text("手动输入 X、Y 坐标；两个都留空保存即删除")
            .clicked();
    });
    if edit_cursor {
        app.open_edit_cursor();
    }

    if changed {
        app.mark_dirty();
    }
}

fn label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(theme::FONT_SMALL)
            .color(theme::TEXT_SECONDARY),
    );
}

fn value(ui: &mut egui::Ui, text: String) {
    ui.label(
        egui::RichText::new(text)
            .monospace()
            .size(theme::FONT_SMALL)
            .color(theme::TEXT_PRIMARY),
    );
}

fn unit(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(theme::FONT_SMALL)
            .color(theme::TEXT_DISABLED),
    );
}
