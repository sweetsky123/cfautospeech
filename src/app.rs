//! 应用状态、发送器与配置持久化。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::TryRecvError;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use enigo::{Enigo, Mouse, Settings as EnigoSettings};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use uuid::Uuid;

use crate::clock;
use crate::config::{self, ConfigFile, ConfigStore, LoadedConfig, WindowConfig};
use crate::hotkey;
use crate::model::{
    self, CursorConfig, Position, PostEnterClickMode, RunState, TextInputMode, Workspace,
};
use crate::sender::{self, FinishReason, SenderEvent, SenderHandle, SenderInput};
use crate::single_instance::LockGuard;
use crate::theme;
use crate::ui;

const SAVE_THROTTLE: Duration = Duration::from_millis(300);
const HOTKEY_DEBOUNCE: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTarget {
    NewWorkspace,
    RenameWorkspace { index: usize },
    NewMessage,
    EditMessage { index: usize },
}

#[derive(Clone, Debug)]
pub enum Dialog {
    Text {
        target: TextTarget,
        value: String,
    },
    ConfirmDeleteWorkspace {
        index: usize,
    },
    ConfirmDeleteMessage {
        index: usize,
    },
    EditCursor {
        x: String,
        y: String,
        error: Option<String>,
    },
    Settings,
}

pub struct App {
    pub workspaces: Vec<Workspace>,
    pub active_workspace: usize,
    pub master_enabled: bool,
    pub hotkey_text: String,
    pub logging_enabled: bool,
    pub text_input_mode: TextInputMode,
    pub run_state: RunState,
    pub cursor: CursorConfig,
    pub round: u32,
    pub next_number: Option<usize>,
    pub hint: Option<String>,
    pub save_error: Option<String>,
    pub dialog: Option<Dialog>,
    pub recording_hotkey: bool,
    logs_dir: PathBuf,
    shared: Arc<Mutex<SenderInput>>,
    sender: Option<SenderHandle>,
    ctx: egui::Context,
    hotkey_manager: Option<GlobalHotKeyManager>,
    hotkey_registered: Option<HotKey>,
    hotkey_pending: Arc<AtomicBool>,
    hotkey_last: Instant,
    input_rev: u64,
    synced_rev: u64,
    window: WindowConfig,
    store: ConfigStore,
    dirty: bool,
    last_save: Instant,
    _lock: Option<LockGuard>,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        loaded: LoadedConfig,
        store: ConfigStore,
        lock: Option<LockGuard>,
        logs_dir: PathBuf,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let runtime = loaded.config.into_runtime();
        let hotkey_setup = hotkey::setup(&runtime.hotkey);
        let hotkey_pending = Arc::new(AtomicBool::new(false));
        if hotkey_setup.manager.is_some() {
            let pending = Arc::clone(&hotkey_pending);
            let wake_ctx = cc.egui_ctx.clone();
            let _ = std::thread::Builder::new()
                .name("hotkey-listener".to_owned())
                .spawn(move || {
                    while let Ok(event) = GlobalHotKeyEvent::receiver().recv() {
                        tracing::info!(state = ?event.state, id = event.id, "hotkey_event");
                        if event.state == HotKeyState::Pressed {
                            pending.store(true, Ordering::SeqCst);
                            wake_ctx.request_repaint();
                        }
                    }
                });
        }
        let hint = loaded.hint.or(hotkey_setup.hint);
        let shared = Arc::new(Mutex::new(build_sender_input(
            &runtime.workspaces,
            runtime.active_workspace,
            &runtime.cursor,
            runtime.master_enabled,
            runtime.text_input_mode,
        )));
        let next_number = runtime.workspaces[runtime.active_workspace]
            .messages
            .iter()
            .position(|message| message.enabled)
            .map(|index| index + 1);
        tracing::info!("app_started");
        Self {
            workspaces: runtime.workspaces,
            active_workspace: runtime.active_workspace,
            master_enabled: runtime.master_enabled,
            hotkey_text: runtime.hotkey,
            logging_enabled: runtime.logging_enabled,
            text_input_mode: runtime.text_input_mode,
            run_state: RunState::Idle,
            cursor: runtime.cursor,
            round: 0,
            next_number,
            hint,
            save_error: None,
            dialog: None,
            recording_hotkey: false,
            logs_dir,
            shared,
            sender: None,
            ctx: cc.egui_ctx.clone(),
            hotkey_manager: hotkey_setup.manager,
            hotkey_registered: hotkey_setup.registered,
            hotkey_pending,
            hotkey_last: Instant::now(),
            input_rev: 0,
            synced_rev: u64::MAX,
            window: runtime.window,
            store,
            dirty: loaded.needs_save,
            last_save: Instant::now(),
            _lock: lock,
        }
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspaces[self.active_workspace]
    }

    pub fn workspace_mut(&mut self) -> &mut Workspace {
        let index = self.active_workspace;
        &mut self.workspaces[index]
    }

    pub fn enabled_message_count(&self) -> usize {
        self.workspace()
            .messages
            .iter()
            .filter(|message| message.enabled)
            .count()
    }

    pub fn next_message_number(&self) -> Option<usize> {
        self.workspace()
            .messages
            .iter()
            .position(|message| message.enabled)
            .map(|index| index + 1)
    }

    pub fn displayed_next_number(&self) -> Option<usize> {
        if self.run_state == RunState::Running {
            self.next_number
        } else {
            self.next_message_number()
        }
    }

    pub fn displayed_run_state(&self) -> RunState {
        if self.master_enabled {
            self.run_state
        } else {
            RunState::Disabled
        }
    }

    pub fn mark_dirty(&mut self) {
        self.input_rev = self.input_rev.wrapping_add(1);
        self.dirty = true;
    }

    pub fn start_sending(&mut self) {
        if !self.master_enabled {
            return;
        }
        if self.sender.is_some() || self.run_state == RunState::Running {
            if self.sender.is_some() {
                self.hint = Some("发送器正在停止".to_owned());
            }
            return;
        }
        if self.enabled_message_count() == 0 {
            self.hint = Some("无已启用的消息".to_owned());
            return;
        }
        let input = build_sender_input(
            &self.workspaces,
            self.active_workspace,
            &self.cursor,
            self.master_enabled,
            self.text_input_mode,
        );
        match self.shared.lock() {
            Ok(mut guard) => *guard = input,
            Err(poisoned) => *poisoned.into_inner() = input,
        }
        self.synced_rev = self.input_rev;
        match sender::spawn(self.shared.clone(), self.ctx.clone()) {
            Ok(handle) => {
                self.sender = Some(handle);
                self.run_state = RunState::Running;
                self.round = 0;
                self.next_number = self.next_message_number();
                self.hint = None;
                tracing::info!(workspace = %self.workspace().id, "sender_started");
            }
            Err(error) => {
                tracing::error!(error = %error, "sender_spawn_failed");
                self.hint = Some("发送线程创建失败".to_owned());
            }
        }
    }

    pub fn stop_sending(&mut self) {
        if let Some(handle) = &self.sender {
            handle.stop.store(true, Ordering::SeqCst);
        }
        if self.run_state == RunState::Running {
            self.run_state = RunState::Stopped;
        }
    }

    pub fn toggle_hotkey_recording(&mut self) {
        self.recording_hotkey = !self.recording_hotkey;
        if self.recording_hotkey {
            self.hint = None;
        }
    }

    pub fn switch_workspace(&mut self, index: usize) {
        if index == self.active_workspace || index >= self.workspaces.len() {
            return;
        }
        if self.run_state == RunState::Running {
            self.stop_sending();
            self.hint = Some("已切换工作区，发送已停止".to_owned());
        }
        self.active_workspace = index;
        self.mark_dirty();
    }

    pub fn add_workspace_with_name(&mut self, name: String) {
        if self.run_state == RunState::Running {
            self.stop_sending();
            self.hint = Some("已切换工作区，发送已停止".to_owned());
        }
        self.workspaces.push(model::new_workspace(name));
        self.active_workspace = self.workspaces.len() - 1;
        self.mark_dirty();
    }

    pub fn rename_workspace(&mut self, index: usize, name: String) {
        let Some(workspace) = self.workspaces.get_mut(index) else {
            return;
        };
        workspace.name = name;
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn delete_workspace(&mut self, index: usize) {
        if index >= self.workspaces.len() {
            return;
        }
        if self.run_state == RunState::Running {
            self.stop_sending();
        }
        self.workspaces.remove(index);
        if self.workspaces.is_empty() {
            self.workspaces
                .push(model::new_workspace("默认工作区".to_owned()));
        }
        if index < self.active_workspace {
            self.active_workspace -= 1;
        } else if self.active_workspace >= self.workspaces.len() {
            self.active_workspace = self.workspaces.len() - 1;
        }
        self.mark_dirty();
    }

    pub fn duplicate_workspace(&mut self, index: usize) {
        if index >= self.workspaces.len() {
            return;
        }
        if self.run_state == RunState::Running {
            self.stop_sending();
            self.hint = Some("已切换工作区，发送已停止".to_owned());
        }
        let now = clock::now_rfc3339();
        let mut copy = self.workspaces[index].clone();
        copy.id = Uuid::new_v4();
        copy.name = format!("{} 副本", self.workspaces[index].name);
        copy.created_at = now.clone();
        copy.updated_at = now;
        for message in &mut copy.messages {
            message.id = Uuid::new_v4();
            message.sent_count = 0;
            message.last_sent_at = None;
        }
        self.workspaces.insert(index + 1, copy);
        self.active_workspace = index + 1;
        self.mark_dirty();
    }

    // to 是插入位置，范围 0..=len。
    pub fn move_workspace(&mut self, from: usize, to: usize) {
        let len = self.workspaces.len();
        if from >= len || to > len || from == to {
            return;
        }
        let workspace = self.workspaces.remove(from);
        let insert_at = if to > from { to - 1 } else { to };
        self.workspaces.insert(insert_at, workspace);
        if self.active_workspace == from {
            self.active_workspace = insert_at;
        } else if from < self.active_workspace && self.active_workspace <= insert_at {
            self.active_workspace -= 1;
        } else if insert_at <= self.active_workspace && self.active_workspace < from {
            self.active_workspace += 1;
        }
        self.mark_dirty();
    }

    pub fn add_message(&mut self, text: String) {
        let message = model::new_message(text);
        let workspace = self.workspace_mut();
        workspace.messages.push(message);
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn delete_message(&mut self, index: usize) {
        let workspace = self.workspace_mut();
        if index >= workspace.messages.len() {
            return;
        }
        workspace.messages.remove(index);
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn duplicate_message(&mut self, index: usize) {
        let workspace = self.workspace_mut();
        let Some(source) = workspace.messages.get(index) else {
            return;
        };
        let mut copy = source.clone();
        copy.id = Uuid::new_v4();
        copy.sent_count = 0;
        copy.last_sent_at = None;
        workspace.messages.insert(index + 1, copy);
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn toggle_message(&mut self, index: usize) {
        let workspace = self.workspace_mut();
        let Some(message) = workspace.messages.get_mut(index) else {
            return;
        };
        message.enabled = !message.enabled;
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn clear_sent_count(&mut self, index: usize) {
        let workspace = self.workspace_mut();
        let Some(message) = workspace.messages.get_mut(index) else {
            return;
        };
        if message.sent_count == 0 && message.last_sent_at.is_none() {
            return;
        }
        message.sent_count = 0;
        message.last_sent_at = None;
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn clear_all_sent_counts(&mut self) {
        let workspace = self.workspace_mut();
        let mut changed = false;
        for message in &mut workspace.messages {
            changed |= message.sent_count != 0 || message.last_sent_at.is_some();
            message.sent_count = 0;
            message.last_sent_at = None;
        }
        if changed {
            workspace.updated_at = clock::now_rfc3339();
            self.mark_dirty();
        }
    }

    // to 是插入位置，范围 0..=len。
    pub fn move_message(&mut self, from: usize, to: usize) {
        let workspace = self.workspace_mut();
        let len = workspace.messages.len();
        if from >= len || to > len || from == to {
            return;
        }
        let message = workspace.messages.remove(from);
        let insert_at = if to > from { to - 1 } else { to };
        workspace.messages.insert(insert_at, message);
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn update_message_text(&mut self, index: usize, text: String) {
        let workspace = self.workspace_mut();
        let Some(message) = workspace.messages.get_mut(index) else {
            return;
        };
        message.text = model::truncate_text(text);
        workspace.updated_at = clock::now_rfc3339();
        self.mark_dirty();
    }

    pub fn config_path(&self) -> PathBuf {
        self.store.path().to_path_buf()
    }

    pub fn config_dir(&self) -> PathBuf {
        self.store
            .path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    pub fn logs_dir(&self) -> &Path {
        &self.logs_dir
    }

    pub fn open_settings(&mut self) {
        self.dialog = Some(Dialog::Settings);
    }

    pub fn open_edit_cursor(&mut self) {
        let (x, y) = match self.cursor.saved_position {
            Some(position) => (position.x.to_string(), position.y.to_string()),
            None => match read_cursor_position() {
                Ok(position) => (position.x.to_string(), position.y.to_string()),
                Err(_) => (String::new(), String::new()),
            },
        };
        self.dialog = Some(Dialog::EditCursor { x, y, error: None });
    }

    pub fn set_saved_position(&mut self, position: Option<Position>) {
        match position {
            Some(position) => self.cursor.saved_position = Some(position),
            None => {
                self.cursor.saved_position = None;
                self.cursor.use_saved_position = false;
                if self.cursor.post_enter_click_mode == PostEnterClickMode::SavedPosition {
                    self.cursor.post_enter_click_mode = PostEnterClickMode::None;
                }
            }
        }
        self.mark_dirty();
    }

    pub fn open_folder(&mut self, path: &Path) {
        if let Err(error) = std::process::Command::new("explorer.exe").arg(path).spawn() {
            tracing::error!(error = %error, path = %path.display(), "open_folder_failed");
            self.hint = Some("打开目录失败".to_owned());
        }
    }

    pub fn open_new_workspace(&mut self) {
        self.dialog = Some(Dialog::Text {
            target: TextTarget::NewWorkspace,
            value: String::new(),
        });
    }

    pub fn open_rename_workspace(&mut self, index: usize) {
        let Some(workspace) = self.workspaces.get(index) else {
            return;
        };
        self.dialog = Some(Dialog::Text {
            target: TextTarget::RenameWorkspace { index },
            value: workspace.name.clone(),
        });
    }

    pub fn open_new_message(&mut self) {
        self.dialog = Some(Dialog::Text {
            target: TextTarget::NewMessage,
            value: String::new(),
        });
    }

    pub fn open_edit_message(&mut self, index: usize) {
        let Some(message) = self.workspace().messages.get(index) else {
            return;
        };
        self.dialog = Some(Dialog::Text {
            target: TextTarget::EditMessage { index },
            value: message.text.clone(),
        });
    }

    pub fn request_delete_message(&mut self, index: usize) {
        self.dialog = Some(Dialog::ConfirmDeleteMessage { index });
    }

    pub fn request_delete_workspace(&mut self, index: usize) {
        self.dialog = Some(Dialog::ConfirmDeleteWorkspace { index });
    }

    pub fn to_config(&self) -> ConfigFile {
        ConfigFile {
            version: config::CONFIG_VERSION,
            active_workspace_id: self.workspaces[self.active_workspace].id,
            hotkey: self.hotkey_text.clone(),
            master_enabled: self.master_enabled,
            logging_enabled: self.logging_enabled,
            text_input_mode: self.text_input_mode,
            window: self.window.clone(),
            cursor: (&self.cursor).into(),
            workspaces: self.workspaces.iter().map(Into::into).collect(),
        }
    }

    pub fn save_now(&mut self) {
        if self.store.failed {
            self.dirty = false;
            return;
        }
        let config = self.to_config();
        match self.store.save(&config) {
            Ok(()) => {
                self.dirty = false;
                self.last_save = Instant::now();
            }
            Err(error) => {
                tracing::error!(error = %error, "config_save_failed");
                self.save_error = Some("配置保存失败，自动保存已停用".to_owned());
            }
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        if !self.dirty {
            return;
        }
        if self.store.failed {
            self.save_error = Some("配置保存失败，自动保存已停用".to_owned());
            self.dirty = false;
            return;
        }
        let elapsed = self.last_save.elapsed();
        if elapsed >= SAVE_THROTTLE {
            self.save_now();
        } else {
            ctx.request_repaint_after(SAVE_THROTTLE - elapsed);
        }
    }

    fn update_window_state(&mut self, ctx: &egui::Context) {
        let window = &mut self.window;
        ctx.input(|input| {
            let viewport = input.viewport();
            if let Some(rect) = viewport.inner_rect {
                window.width = rect.width();
                window.height = rect.height();
            }
            if let Some(rect) = viewport.outer_rect {
                window.x = Some(rect.min.x);
                window.y = Some(rect.min.y);
            }
            if let Some(maximized) = viewport.maximized {
                window.maximized = maximized;
            }
        });
    }

    fn poll_hotkey(&mut self) {
        if self.hotkey_manager.is_none() {
            return;
        }
        if !self.hotkey_pending.swap(false, Ordering::SeqCst) {
            return;
        }
        if self.hotkey_last.elapsed() < HOTKEY_DEBOUNCE {
            return;
        }
        self.hotkey_last = Instant::now();
        self.handle_hotkey_press();
    }

    fn handle_hotkey_press(&mut self) {
        if self.recording_hotkey || self.dialog.is_some() {
            return;
        }
        if !self.master_enabled {
            return;
        }
        if self.run_state == RunState::Running {
            self.stop_sending();
            return;
        }
        if self.cursor.capture_on_start {
            match read_cursor_position() {
                Ok(position) => {
                    self.cursor.saved_position = Some(position);
                    self.cursor.capture_on_start = false;
                    self.mark_dirty();
                    tracing::info!(x = position.x, y = position.y, "cursor_captured");
                }
                Err(error) => {
                    tracing::error!(error = %error, "cursor_capture_failed");
                    self.hint = Some("读取光标位置失败".to_owned());
                    return;
                }
            }
        }
        self.start_sending();
    }

    fn capture_hotkey_input(&mut self, ctx: &egui::Context) {
        if !self.recording_hotkey {
            return;
        }
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            let egui::Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if !pressed || repeat {
                continue;
            }
            if key == egui::Key::Escape {
                self.recording_hotkey = false;
                self.hint = None;
                return;
            }
            if !modifiers.ctrl
                && !modifiers.alt
                && !modifiers.shift
                && !hotkey::allows_without_modifiers(key)
            {
                self.hint =
                    Some("单键只支持 F1-F11、F13-F20；其他键需配合 Ctrl、Alt 或 Shift".to_owned());
                continue;
            }
            match hotkey::from_egui(key, modifiers) {
                Some((new_hotkey, text)) => {
                    self.apply_new_hotkey(new_hotkey, text);
                    return;
                }
                None => {
                    self.hint = Some("不支持该按键".to_owned());
                }
            }
        }
    }

    fn apply_new_hotkey(&mut self, new_hotkey: HotKey, text: String) {
        let Some(manager) = self.hotkey_manager.as_ref() else {
            self.recording_hotkey = false;
            self.hint = Some("快捷键初始化失败".to_owned());
            return;
        };
        let previous = self.hotkey_registered;
        if let Some(previous_hotkey) = previous {
            let _ = manager.unregister(previous_hotkey);
        }
        let result = manager.register(new_hotkey);
        match result {
            Ok(()) => {
                self.hotkey_registered = Some(new_hotkey);
                self.hotkey_text = text;
                self.recording_hotkey = false;
                self.hint = None;
                self.mark_dirty();
                tracing::info!(hotkey = %self.hotkey_text, "hotkey_registered");
            }
            Err(error) => {
                tracing::error!(error = %error, hotkey = %text, "hotkey_register_failed");
                if let Some(previous_hotkey) = previous {
                    if let Some(manager) = self.hotkey_manager.as_ref() {
                        let _ = manager.register(previous_hotkey);
                    }
                    self.hotkey_registered = Some(previous_hotkey);
                }
                self.recording_hotkey = false;
                self.hint = Some("快捷键注册失败，可能被其他程序占用".to_owned());
            }
        }
    }

    fn poll_sender_events(&mut self) {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(handle) = &self.sender {
            loop {
                match handle.events.try_recv() {
                    Ok(event) => {
                        let finished = matches!(event, SenderEvent::Finished { .. });
                        events.push(event);
                        if finished {
                            break;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            events.push(SenderEvent::Finished {
                reason: FinishReason::Error,
                message: Some("发送线程异常退出".to_owned()),
            });
        }
        for event in events {
            self.apply_sender_event(event);
        }
    }

    fn apply_sender_event(&mut self, event: SenderEvent) {
        match event {
            SenderEvent::Sent {
                workspace_id,
                message_id,
                next_number,
            } => {
                let mut updated = false;
                if let Some(workspace) = self
                    .workspaces
                    .iter_mut()
                    .find(|workspace| workspace.id == workspace_id)
                {
                    if let Some(message) = workspace
                        .messages
                        .iter_mut()
                        .find(|message| message.id == message_id)
                    {
                        message.sent_count = message.sent_count.saturating_add(1);
                        message.last_sent_at = Some(clock::now_rfc3339());
                        workspace.updated_at = clock::now_rfc3339();
                        updated = true;
                    }
                }
                self.next_number = next_number;
                if updated {
                    self.mark_dirty();
                }
            }
            SenderEvent::RoundCompleted => {
                self.round = self.round.saturating_add(1);
            }
            SenderEvent::Next(number) => {
                self.next_number = number;
            }
            SenderEvent::Finished { reason, message } => {
                if let Some(handle) = self.sender.take() {
                    let _ = handle.join.join();
                }
                if self.run_state == RunState::Running {
                    self.run_state = RunState::Stopped;
                }
                match reason {
                    FinishReason::Error => {
                        self.hint = Some(message.unwrap_or_else(|| "发送失败，已停止".to_owned()));
                    }
                    FinishReason::CornerStop => {
                        self.hint = Some("光标已移至屏幕左上角，发送停止".to_owned());
                    }
                    FinishReason::Stopped | FinishReason::Completed => {}
                }
                tracing::info!(reason = ?reason, "sender_finished");
            }
        }
    }

    fn sync_sender_input(&mut self) {
        if self.sender.is_none() || self.synced_rev == self.input_rev {
            return;
        }
        let input = build_sender_input(
            &self.workspaces,
            self.active_workspace,
            &self.cursor,
            self.master_enabled,
            self.text_input_mode,
        );
        match self.shared.lock() {
            Ok(mut guard) => *guard = input,
            Err(poisoned) => *poisoned.into_inner() = input,
        }
        self.synced_rev = self.input_rev;
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // This is also called while the window is minimized or hidden, which
        // keeps global hotkeys and sender events working in the background.
        self.poll_hotkey();
        self.poll_sender_events();
        self.autosave(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.update_window_state(ui.ctx());
        self.capture_hotkey_input(ui.ctx());
        self.sync_sender_input();
        if !self.master_enabled {
            self.stop_sending();
        }
        ui::toolbar::show(ui, self);
        ui::status_bar::show(ui, self);
        ui::sidebar::show(ui, self);
        ui::detail_panel::show(ui, self);
        ui::message_list::show(ui, self);
        ui::dialogs::show(ui.ctx(), self);
        if self.sender.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(handle) = self.sender.take() {
            handle.stop.store(true, Ordering::SeqCst);
            let _ = handle.join.join();
        }
        self.save_now();
        tracing::info!("app_exited");
    }
}

fn build_sender_input(
    workspaces: &[Workspace],
    active: usize,
    cursor: &CursorConfig,
    master_enabled: bool,
    text_input_mode: TextInputMode,
) -> SenderInput {
    let workspace = &workspaces[active];
    SenderInput {
        workspace_id: workspace.id,
        text_input_mode,
        messages: workspace
            .messages
            .iter()
            .map(|message| sender::MessageInput {
                id: message.id,
                text: message.text.clone(),
                enabled: message.enabled,
            })
            .collect(),
        settings: sender::SettingsInput {
            send_mode: workspace.settings.send_mode,
            loop_continuously: workspace.settings.loop_continuously,
            interval_ms: workspace.settings.interval_ms,
            enter_delay_ms: workspace.settings.enter_delay_ms,
            typing_interval_ms: workspace.settings.typing_interval_ms,
            start_delay_ms: workspace.settings.start_delay_ms,
            loop_delay_ms: workspace.settings.loop_delay_ms,
            random_suffix_enabled: workspace.settings.random_suffix_enabled,
            random_suffix_count: workspace.settings.random_suffix_count,
        },
        cursor: sender::CursorInput {
            saved_position: cursor.saved_position,
            use_saved_position: cursor.use_saved_position,
            click_delay_ms: cursor.click_delay_ms,
            click_before_enter: cursor.click_before_enter,
            post_enter_click_mode: cursor.post_enter_click_mode,
        },
        master_enabled,
    }
}

fn read_cursor_position() -> Result<Position, String> {
    let enigo = Enigo::new(&EnigoSettings::default()).map_err(|error| error.to_string())?;
    enigo
        .location()
        .map(|(x, y)| Position { x, y })
        .map_err(|error| error.to_string())
}
