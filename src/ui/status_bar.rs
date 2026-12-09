//! 底部状态栏。全部字段一行展示。

use eframe::egui;

use crate::app::App;
use crate::theme;

pub fn show(ui: &mut egui::Ui, app: &App) {
    egui::Panel::bottom("status")
        .exact_size(24.0)
        .resizable(false)
        .show_separator_line(true)
        .frame(
            egui::Frame::NONE
                .fill(theme::SURFACE)
                .inner_margin(egui::Margin::symmetric(12, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let state = app.displayed_run_state();
                field(
                    ui,
                    "工作区",
                    app.workspace().name.clone(),
                    false,
                    theme::TEXT_SECONDARY,
                );
                separator(ui);
                field(
                    ui,
                    "快捷键",
                    app.hotkey_text.clone(),
                    true,
                    theme::TEXT_SECONDARY,
                );
                separator(ui);
                field(
                    ui,
                    "状态",
                    state.text().to_owned(),
                    false,
                    theme::run_state_color(state),
                );
                separator(ui);
                let next = app
                    .displayed_next_number()
                    .map(|number| number.to_string())
                    .unwrap_or_else(|| "—".to_owned());
                field(ui, "下一条", next, true, theme::TEXT_SECONDARY);
                separator(ui);
                field(
                    ui,
                    "已启用",
                    format!(
                        "{}/{}",
                        app.enabled_message_count(),
                        app.workspace().messages.len()
                    ),
                    true,
                    theme::TEXT_SECONDARY,
                );
                separator(ui);
                field(
                    ui,
                    "轮次",
                    app.round.to_string(),
                    true,
                    theme::TEXT_SECONDARY,
                );
                separator(ui);
                let cursor = match app.cursor.saved_position {
                    Some(position) => format!("({}, {})", position.x, position.y),
                    None => "未保存".to_owned(),
                };
                field(ui, "已存光标", cursor, true, theme::TEXT_SECONDARY);

                if let Some(text) = app.save_error.as_ref().or(app.hint.as_ref()) {
                    let color = if app.save_error.is_some() {
                        theme::DANGER
                    } else {
                        theme::ACCENT
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(text)
                                .size(theme::FONT_SMALL)
                                .color(color),
                        );
                    });
                }
            });
        });
}

fn field(ui: &mut egui::Ui, name: &str, value: String, monospace: bool, color: egui::Color32) {
    ui.label(
        egui::RichText::new(name)
            .size(theme::FONT_SMALL)
            .color(theme::TEXT_DISABLED),
    );
    let mut text = egui::RichText::new(value)
        .size(theme::FONT_SMALL)
        .color(color);
    if monospace {
        text = text.monospace();
    }
    ui.label(text);
}

fn separator(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("│")
            .size(theme::FONT_SMALL)
            .color(theme::BORDER_STRONG),
    );
    ui.add_space(4.0);
}
