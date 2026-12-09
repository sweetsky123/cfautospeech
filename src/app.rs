//! 应用状态与布局入口。

use eframe::egui;

use crate::model::{self, CursorConfig, PostEnterClickMode, RunState, Workspace};
use crate::theme;
use crate::ui;

pub struct App {
    pub workspaces: Vec<Workspace>,
    pub active_workspace: usize,
    pub master_enabled: bool,
    pub hotkey_text: String,
    pub run_state: RunState,
    pub cursor: CursorConfig,
    pub round: u32,
    pub hint: Option<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            workspaces: model::mock_workspaces(),
            active_workspace: 0,
            master_enabled: true,
            hotkey_text: "Ctrl+Alt+S".to_owned(),
            run_state: RunState::Idle,
            cursor: CursorConfig {
                saved_position: Some((960, 540)),
                capture_on_start: false,
                use_saved_position: false,
                click_delay_ms: 100,
                post_enter_click_mode: PostEnterClickMode::None,
            },
            round: 0,
            hint: None,
        }
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspaces[self.active_workspace]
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
    }

    pub fn new_workspace(&mut self) {
        let number = self.workspaces.len() + 1;
        self.workspaces.push(Workspace {
            id: uuid::Uuid::new_v4(),
            name: format!("工作区 {number}"),
            settings: model::default_settings(),
            messages: Vec::new(),
        });
        self.active_workspace = self.workspaces.len() - 1;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.master_enabled {
            self.stop_sending();
        }
        ui::toolbar::show(ui, self);
        ui::status_bar::show(ui, self);
        ui::sidebar::show(ui, self);
        ui::detail_panel::show(ui, self);
        ui::message_list::show(ui, self);
    }
}
