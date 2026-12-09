//! 应用状态、配置持久化与布局入口。

use std::time::{Duration, Instant};

use eframe::egui;
use uuid::Uuid;

use crate::clock;
use crate::config::{self, ConfigFile, ConfigStore, LoadedConfig, WindowConfig};
use crate::model::{self, CursorConfig, RunState, Workspace};
use crate::single_instance::LockGuard;
use crate::theme;
use crate::ui;

const SAVE_THROTTLE: Duration = Duration::from_millis(300);
const LOCK_TOUCH_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTarget {
    NewWorkspace,
    RenameWorkspace { index: usize },
    NewMessage,
    EditMessage { index: usize },
}

#[derive(Clone, Debug)]
pub enum Dialog {
    Text { target: TextTarget, value: String },
    ConfirmDeleteWorkspace { index: usize },
    ConfirmDeleteMessage { index: usize },
}

pub struct App {
    pub workspaces: Vec<Workspace>,
    pub active_workspace: usize,
    pub master_enabled: bool,
    pub hotkey_text: String,
    pub run_state: RunState,
    pub cursor: CursorConfig,
    pub round: u32,
    pub hint: Option<String>,
    pub save_error: Option<String>,
    pub dialog: Option<Dialog>,
    window: WindowConfig,
    store: ConfigStore,
    dirty: bool,
    last_save: Instant,
    last_lock_touch: Instant,
    lock: Option<LockGuard>,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        loaded: LoadedConfig,
        store: ConfigStore,
        lock: Option<LockGuard>,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let runtime = loaded.config.into_runtime();
        tracing::info!("app_started");
        Self {
            workspaces: runtime.workspaces,
            active_workspace: runtime.active_workspace,
            master_enabled: runtime.master_enabled,
            hotkey_text: runtime.hotkey,
            run_state: RunState::Idle,
            cursor: runtime.cursor,
            round: 0,
            hint: loaded.hint,
            save_error: None,
            dialog: None,
            window: runtime.window,
            store,
            dirty: loaded.needs_save,
            last_save: Instant::now(),
            last_lock_touch: Instant::now(),
            lock,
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

    pub fn displayed_run_state(&self) -> RunState {
        if self.master_enabled {
            self.run_state
        } else {
            RunState::Disabled
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn start_sending(&mut self) {
        if !self.master_enabled || self.run_state == RunState::Running {
            return;
        }
        if self.enabled_message_count() == 0 {
            self.hint = Some("无已启用的消息".to_owned());
            return;
        }
        self.run_state = RunState::Running;
        self.round = 0;
        self.hint = None;
    }

    pub fn stop_sending(&mut self) {
        if self.run_state == RunState::Running {
            self.run_state = RunState::Stopped;
        }
    }

    pub fn switch_workspace(&mut self, index: usize) {
        if index == self.active_workspace || index >= self.workspaces.len() {
            return;
        }
        if self.run_state == RunState::Running {
            self.run_state = RunState::Stopped;
            self.hint = Some("已切换工作区，发送已停止".to_owned());
        }
        self.active_workspace = index;
        self.dirty = true;
    }

    pub fn add_workspace_with_name(&mut self, name: String) {
        self.workspaces.push(model::new_workspace(name));
        self.active_workspace = self.workspaces.len() - 1;
        self.dirty = true;
    }

    pub fn rename_workspace(&mut self, index: usize, name: String) {
        let Some(workspace) = self.workspaces.get_mut(index) else {
            return;
        };
        workspace.name = name;
        workspace.updated_at = clock::now_rfc3339();
        self.dirty = true;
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
        self.dirty = true;
    }

    pub fn duplicate_workspace(&mut self, index: usize) {
        let Some(source) = self.workspaces.get(index) else {
            return;
        };
        let now = clock::now_rfc3339();
        let mut copy = source.clone();
        copy.id = Uuid::new_v4();
        copy.name = format!("{} 副本", source.name);
        copy.created_at = now.clone();
        copy.updated_at = now;
        for message in &mut copy.messages {
            message.id = Uuid::new_v4();
            message.sent_count = 0;
            message.last_sent_at = None;
        }
        self.workspaces.insert(index + 1, copy);
        self.active_workspace = index + 1;
        self.dirty = true;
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
        self.dirty = true;
    }

    pub fn add_message(&mut self, text: String) {
        let message = model::new_message(text);
        let workspace = self.workspace_mut();
        workspace.messages.push(message);
        workspace.updated_at = clock::now_rfc3339();
        self.dirty = true;
    }

    pub fn delete_message(&mut self, index: usize) {
        let workspace = self.workspace_mut();
        if index >= workspace.messages.len() {
            return;
        }
        workspace.messages.remove(index);
        workspace.updated_at = clock::now_rfc3339();
        self.dirty = true;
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
        self.dirty = true;
    }

    pub fn toggle_message(&mut self, index: usize) {
        let workspace = self.workspace_mut();
        let Some(message) = workspace.messages.get_mut(index) else {
            return;
        };
        message.enabled = !message.enabled;
        workspace.updated_at = clock::now_rfc3339();
        self.dirty = true;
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
        self.dirty = true;
    }

    pub fn update_message_text(&mut self, index: usize, text: String) {
        let workspace = self.workspace_mut();
        let Some(message) = workspace.messages.get_mut(index) else {
            return;
        };
        message.text = model::truncate_text(text);
        workspace.updated_at = clock::now_rfc3339();
        self.dirty = true;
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

    fn touch_lock(&mut self, ctx: &egui::Context) {
        if self.lock.is_none() {
            return;
        }
        if self.last_lock_touch.elapsed() >= LOCK_TOUCH_INTERVAL {
            if let Some(lock) = &self.lock {
                lock.touch();
            }
            self.last_lock_touch = Instant::now();
        }
        ctx.request_repaint_after(LOCK_TOUCH_INTERVAL);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.update_window_state(ui.ctx());
        self.touch_lock(ui.ctx());
        if !self.master_enabled {
            self.stop_sending();
        }
        ui::toolbar::show(ui, self);
        ui::status_bar::show(ui, self);
        ui::sidebar::show(ui, self);
        ui::detail_panel::show(ui, self);
        ui::message_list::show(ui, self);
        ui::dialogs::show(ui.ctx(), self);
        self.autosave(ui.ctx());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_now();
        tracing::info!("app_exited");
    }
}
