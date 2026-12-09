//! 顶部工具栏。总开关、启动停止、运行状态都在这。

use eframe::egui;

use crate::app::App;
use crate::model::RunState;
use crate::theme;
use crate::ui::widgets;

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    egui::Panel::top("toolbar")
        .exact_size(40.0)
        .resizable(false)
        .show_separator_line(true)
        .frame(
            egui::Frame::NONE
                .fill(theme::SURFACE)
                .inner_margin(egui::Margin::symmetric(12, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    egui::RichText::new("自动发言工具")
                        .size(14.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                if widgets::toggle(ui, &mut app.master_enabled, "发送功能总开关").changed() {
                    app.mark_dirty();
                }
                if !app.master_enabled {
                    app.stop_sending();
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(
                    egui::RichText::new(format!("工作区：{}", app.workspace().name))
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );

                ui.add_space(12.0);
                let can_start = app.master_enabled && app.run_state != RunState::Running;
                if widgets::accent_button(ui, "启动", can_start) {
                    app.start_sending();
                }
                if ui
                    .add_enabled(
                        app.run_state == RunState::Running,
                        egui::Button::new("停止"),
                    )
                    .clicked()
                {
                    app.stop_sending();
                }

                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(&app.hotkey_text)
                        .monospace()
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );

                ui.add_space(12.0);
                let state = app.displayed_run_state();
                ui.label(
                    egui::RichText::new(state.text())
                        .size(12.0)
                        .color(theme::run_state_color(state)),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("设置").clicked() {
                        app.open_settings();
                    }
                });
            });
        });
}
