//! 运行时数据模型。第二步只做内存态，持久化在第三步接入。

use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SendMode {
    #[default]
    Sequential,
    Random,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PostEnterClickMode {
    #[default]
    None,
    CurrentPosition,
    SavedPosition,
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
}

#[derive(Clone, Debug)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub settings: WorkspaceSettings,
    pub messages: Vec<Message>,
}

#[derive(Clone, Debug)]
pub struct CursorConfig {
    pub saved_position: Option<(i32, i32)>,
    pub capture_on_start: bool,
    pub use_saved_position: bool,
    pub click_delay_ms: u32,
    pub post_enter_click_mode: PostEnterClickMode,
}

pub fn default_settings() -> WorkspaceSettings {
    WorkspaceSettings {
        send_mode: SendMode::Sequential,
        loop_continuously: true,
        interval_ms: 1200,
        enter_delay_ms: 80,
    }
}

pub fn mock_workspaces() -> Vec<Workspace> {
    vec![
        Workspace {
            id: Uuid::new_v4(),
            name: "主群组".to_owned(),
            settings: default_settings(),
            messages: vec![
                message("早盘提醒 9:30 开盘，注意关注量能变化", true, 12),
                message("午间复盘已更新，请查看最新数据", true, 8),
                message("收盘数据汇总待发布", false, 0),
                message("晚间策略总结，明日关注三个方向", true, 3),
                message(
                    "测试消息占位，用于检查长文本截断效果，这一条故意写得比较长，确认列表不会撑高行高，hover 时可以看到完整内容",
                    true,
                    0,
                ),
                message("周末休市提醒", true, 1),
            ],
        },
        Workspace {
            id: Uuid::new_v4(),
            name: "备用群".to_owned(),
            settings: default_settings(),
            messages: vec![
                message("备用群欢迎语", true, 5),
                message("活动通知模板", true, 2),
                message("暂停使用", false, 0),
            ],
        },
        Workspace {
            id: Uuid::new_v4(),
            name: "测试区".to_owned(),
            settings: default_settings(),
            messages: vec![message("测试条目", true, 0)],
        },
    ]
}

fn message(text: &str, enabled: bool, sent_count: u32) -> Message {
    Message {
        id: Uuid::new_v4(),
        text: text.to_owned(),
        enabled,
        sent_count,
        last_sent_at: None,
    }
}
