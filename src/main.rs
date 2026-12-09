//! 程序入口。窗口在这里创建，主题在 App::new 里应用。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod theme;
mod ui;

use eframe::egui;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("自动发言工具")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "自动发言工具",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
