//! 全局快捷键注册、解析与录制。

use eframe::egui;
use global_hotkey::GlobalHotKeyManager;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};

pub struct HotkeySetup {
    pub manager: Option<GlobalHotKeyManager>,
    pub registered: Option<HotKey>,
    pub hint: Option<String>,
}

pub fn setup(text: &str) -> HotkeySetup {
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => manager,
        Err(error) => {
            tracing::error!(error = %error, "hotkey_manager_failed");
            return HotkeySetup {
                manager: None,
                registered: None,
                hint: Some("快捷键初始化失败".to_owned()),
            };
        }
    };
    match text.parse::<HotKey>() {
        Ok(hotkey) => match manager.register(hotkey) {
            Ok(()) => HotkeySetup {
                manager: Some(manager),
                registered: Some(hotkey),
                hint: None,
            },
            Err(error) => {
                tracing::error!(error = %error, hotkey = text, "hotkey_register_failed");
                HotkeySetup {
                    manager: Some(manager),
                    registered: None,
                    hint: Some("快捷键注册失败，可能被其他程序占用".to_owned()),
                }
            }
        },
        Err(error) => {
            tracing::error!(error = %error, hotkey = text, "hotkey_parse_failed");
            HotkeySetup {
                manager: Some(manager),
                registered: None,
                hint: Some("快捷键格式无效".to_owned()),
            }
        }
    }
}

// Win 键在应用内收不到可靠事件，不提供录制。普通字符和编辑键必须带
// Ctrl/Alt/Shift；单独的功能键可以注册，但会全局占用该键。
pub fn from_egui(key: egui::Key, modifiers: egui::Modifiers) -> Option<(HotKey, String)> {
    let (code, key_name) = code_for_key(key)?;
    let mut parts = Vec::new();
    let mut mods = Modifiers::empty();
    if modifiers.ctrl {
        mods |= Modifiers::CONTROL;
        parts.push("Ctrl");
    }
    if modifiers.alt {
        mods |= Modifiers::ALT;
        parts.push("Alt");
    }
    if modifiers.shift {
        mods |= Modifiers::SHIFT;
        parts.push("Shift");
    }
    if parts.is_empty() && !allows_without_modifiers(key) {
        return None;
    }
    parts.push(key_name);
    let hotkey = HotKey::new(Some(mods), code);
    Some((hotkey, parts.join("+")))
}

/// A bare function key is usable, but it will be swallowed globally while
/// registered. F12 is reserved by Windows for debuggers.
pub fn allows_without_modifiers(key: egui::Key) -> bool {
    matches!(
        key,
        egui::Key::F1
            | egui::Key::F2
            | egui::Key::F3
            | egui::Key::F4
            | egui::Key::F5
            | egui::Key::F6
            | egui::Key::F7
            | egui::Key::F8
            | egui::Key::F9
            | egui::Key::F10
            | egui::Key::F11
            | egui::Key::F13
            | egui::Key::F14
            | egui::Key::F15
            | egui::Key::F16
            | egui::Key::F17
            | egui::Key::F18
            | egui::Key::F19
            | egui::Key::F20
    )
}

fn code_for_key(key: egui::Key) -> Option<(Code, &'static str)> {
    use egui::Key;
    Some(match key {
        Key::A => (Code::KeyA, "A"),
        Key::B => (Code::KeyB, "B"),
        Key::C => (Code::KeyC, "C"),
        Key::D => (Code::KeyD, "D"),
        Key::E => (Code::KeyE, "E"),
        Key::F => (Code::KeyF, "F"),
        Key::G => (Code::KeyG, "G"),
        Key::H => (Code::KeyH, "H"),
        Key::I => (Code::KeyI, "I"),
        Key::J => (Code::KeyJ, "J"),
        Key::K => (Code::KeyK, "K"),
        Key::L => (Code::KeyL, "L"),
        Key::M => (Code::KeyM, "M"),
        Key::N => (Code::KeyN, "N"),
        Key::O => (Code::KeyO, "O"),
        Key::P => (Code::KeyP, "P"),
        Key::Q => (Code::KeyQ, "Q"),
        Key::R => (Code::KeyR, "R"),
        Key::S => (Code::KeyS, "S"),
        Key::T => (Code::KeyT, "T"),
        Key::U => (Code::KeyU, "U"),
        Key::V => (Code::KeyV, "V"),
        Key::W => (Code::KeyW, "W"),
        Key::X => (Code::KeyX, "X"),
        Key::Y => (Code::KeyY, "Y"),
        Key::Z => (Code::KeyZ, "Z"),
        Key::Num0 => (Code::Digit0, "0"),
        Key::Num1 => (Code::Digit1, "1"),
        Key::Num2 => (Code::Digit2, "2"),
        Key::Num3 => (Code::Digit3, "3"),
        Key::Num4 => (Code::Digit4, "4"),
        Key::Num5 => (Code::Digit5, "5"),
        Key::Num6 => (Code::Digit6, "6"),
        Key::Num7 => (Code::Digit7, "7"),
        Key::Num8 => (Code::Digit8, "8"),
        Key::Num9 => (Code::Digit9, "9"),
        Key::F1 => (Code::F1, "F1"),
        Key::F2 => (Code::F2, "F2"),
        Key::F3 => (Code::F3, "F3"),
        Key::F4 => (Code::F4, "F4"),
        Key::F5 => (Code::F5, "F5"),
        Key::F6 => (Code::F6, "F6"),
        Key::F7 => (Code::F7, "F7"),
        Key::F8 => (Code::F8, "F8"),
        Key::F9 => (Code::F9, "F9"),
        Key::F10 => (Code::F10, "F10"),
        Key::F11 => (Code::F11, "F11"),
        Key::F12 => (Code::F12, "F12"),
        Key::F13 => (Code::F13, "F13"),
        Key::F14 => (Code::F14, "F14"),
        Key::F15 => (Code::F15, "F15"),
        Key::F16 => (Code::F16, "F16"),
        Key::F17 => (Code::F17, "F17"),
        Key::F18 => (Code::F18, "F18"),
        Key::F19 => (Code::F19, "F19"),
        Key::F20 => (Code::F20, "F20"),
        Key::Space => (Code::Space, "Space"),
        Key::Enter => (Code::Enter, "Enter"),
        Key::Tab => (Code::Tab, "Tab"),
        _ => return None,
    })
}
