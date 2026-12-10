//! 程序入口。日志、单实例锁、配置在窗口创建前完成初始化。

#![windows_subsystem = "windows"]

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
            if !focus_existing_window() {
                show_already_running_message();
            }
            return Ok(());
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

#[cfg(windows)]
fn wide_string(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Brings the already running instance to the foreground instead of showing
/// a second, confusing window.
#[cfg(windows)]
fn focus_existing_window() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn ShowWindow(window: isize, command: i32) -> i32;
        fn SetForegroundWindow(window: isize) -> i32;
    }

    const SW_RESTORE: i32 = 9;
    let title = wide_string(WINDOW_TITLE);
    // SAFETY: The title pointer is a valid NUL-terminated UTF-16 string.
    unsafe {
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        if window == 0 {
            return false;
        }
        ShowWindow(window, SW_RESTORE);
        SetForegroundWindow(window);
        true
    }
}

#[cfg(windows)]
fn show_already_running_message() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
    }

    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONINFORMATION: u32 = 0x0000_0040;
    let text =
        wide_string("程序已在运行，但未找到窗口。请关闭已有实例，或删除 config/lock 后重试。");
    let caption = wide_string(WINDOW_TITLE);
    // SAFETY: Both pointers are valid NUL-terminated UTF-16 strings.
    unsafe {
        MessageBoxW(
            0,
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

#[cfg(not(windows))]
fn focus_existing_window() -> bool {
    false
}

#[cfg(not(windows))]
fn show_already_running_message() {}
