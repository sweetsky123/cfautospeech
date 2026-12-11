//! 运行时数据模型。持久化结构在 config 模块，字段一一对应。

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::clock;

pub const MESSAGE_MAX_CHARS: usize = 5000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SendMode {
    #[default]
    Sequential,
    Random,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostEnterClickMode {
    #[default]
    None,
    CurrentPosition,
    SavedPosition,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextInputMode {
    Keyboard,
    #[default]
    Clipboard,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunState {
    #[default]
    Idle,
    Running,
    Stopped,
    Disabled,
}

impl RunState {
    pub fn text(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Running => "运行中",
            Self::Stopped => "已停止",
            Self::Disabled => "已停用",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: Uuid,
    pub text: String,
    pub enabled: bool,
    pub sent_count: u32,
    pub last_sent_at: Option<String>,
}

#[derive(Clone, Debug)]
pub struct WorkspaceSettings {
    pub send_mode: SendMode,
    pub loop_continuously: bool,
    pub interval_ms: u32,
    pub enter_delay_ms: u32,
    pub typing_interval_ms: u32,
    pub start_delay_ms: u32,
    pub loop_delay_ms: u32,
    pub random_suffix_enabled: bool,
    pub random_suffix_count: u32,
}

#[derive(Clone, Debug)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub settings: WorkspaceSettings,
    pub messages: Vec<Message>,
}

#[derive(Clone, Debug)]
pub struct CursorConfig {
    pub saved_position: Option<Position>,
    pub capture_on_start: bool,
    pub use_saved_position: bool,
    pub click_delay_ms: u32,
    pub click_before_enter: bool,
    pub post_enter_click_mode: PostEnterClickMode,
}

pub fn default_settings() -> WorkspaceSettings {
    WorkspaceSettings {
        send_mode: SendMode::Sequential,
        loop_continuously: true,
        interval_ms: 2000,
        enter_delay_ms: 200,
        typing_interval_ms: 0,
        start_delay_ms: 0,
        loop_delay_ms: 0,
        random_suffix_enabled: false,
        random_suffix_count: 3,
    }
}

pub fn new_workspace(name: String) -> Workspace {
    let now = clock::now_rfc3339();
    Workspace {
        id: Uuid::new_v4(),
        name,
        created_at: now.clone(),
        updated_at: now,
        settings: default_settings(),
        messages: Vec::new(),
    }
}

pub fn new_message(text: String) -> Message {
    Message {
        id: Uuid::new_v4(),
        text: truncate_text(text),
        enabled: true,
        sent_count: 0,
        last_sent_at: None,
    }
}

pub fn truncate_text(text: String) -> String {
    if text.chars().count() > MESSAGE_MAX_CHARS {
        text.chars().take(MESSAGE_MAX_CHARS).collect()
    } else {
        text
    }
}
