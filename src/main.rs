//! 程序入口。日志、单实例锁、配置在窗口创建前完成初始化。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod clock;
mod config;
mod hotkey;
mod logging;
mod model;
mod sender;
mod single_instance;
mod theme;
mod ui;

use eframe::egui;

const APP_NAME: &str = "自动发言工具";
const WINDOW_TITLE: &str = "自动发言工具 Author: 花眠月静";

fn main() -> anyhow::Result<()> {
    let paths = config::Paths::discover()?;

    let lock = match single_instance::LockGuard::acquire(&paths.lock_path) {
        single_instance::LockOutcome::Acquired(guard) => Some(guard),
        single_instance::LockOutcome::AlreadyRunning => {
            return run_blocked_window();
        }
        single_instance::LockOutcome::Unavailable(error) => {
            tracing::warn!(error = %error, "single_instance_unavailable");
            None
        }
    };

    let loaded = config::load(&paths.config_path);
    let _log_guard = if loaded.config.logging_enabled {
        logging::init(&paths.logs_dir)
    } else {
        None
    };
    tracing::info!(config = %paths.config_path.display(), "startup");
    if let Some(hint) = &loaded.hint {
        tracing::warn!(hint = %hint, "config_load_hint");
    }

    let window = loaded.config.window.clone();
    let store = config::ConfigStore::new(paths.config_path.clone());
    let logs_dir = paths.logs_dir.clone();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_inner_size([window.width, window.height])
        .with_min_inner_size([1024.0, 640.0])
        .with_resizable(true)
        .with_maximized(window.maximized);
    if let (Some(x), Some(y)) = (window.x, window.y) {
        viewport = viewport.with_position([x, y]);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, loaded, store, lock, logs_dir)))),
    )
    .map_err(|error| anyhow::anyhow!("窗口创建失败：{error}"))?;

    Ok(())
}

fn run_blocked_window() -> anyhow::Result<()> {
    struct BlockedApp;

    impl eframe::App for BlockedApp {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(theme::BACKGROUND))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        ui.label(
                            egui::RichText::new("程序已在运行")
                                .size(16.0)
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("请关闭已打开的窗口后再启动。")
                                .size(12.0)
                                .color(theme::TEXT_SECONDARY),
                        );
                        ui.add_space(16.0);
                        if ui.button("关闭").clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size([380.0, 160.0])
            .with_resizable(false),
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(BlockedApp))
        }),
    )
    .map_err(|error| anyhow::anyhow!("窗口创建失败：{error}"))?;
    Ok(())
}
