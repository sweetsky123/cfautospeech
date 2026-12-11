//! 配置读写。文件固定在 exe 目录下 config/config.json。
//! 写入用同目录临时文件加原子重命名，避免中断损坏原文件。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::clock;
use crate::model::{self, CursorConfig, Message, Position, Workspace, WorkspaceSettings};

pub const CONFIG_VERSION: u32 = 1;
pub const MAX_CONFIG_BYTES: u64 = 10 * 1024 * 1024;

fn default_true() -> bool {
    true
}

fn default_random_suffix_count() -> u32 {
    3
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub config_path: PathBuf,
    pub logs_dir: PathBuf,
    pub lock_path: PathBuf,
}

impl Paths {
    pub fn discover() -> std::io::Result<Self> {
        let executable = std::env::current_exe()?;
        let base_dir = executable
            .parent()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "无法定位程序目录"))?;
        let config_dir = base_dir.join("config");
        Ok(Self {
            config_path: config_dir.join("config.json"),
            logs_dir: base_dir.join("logs"),
            lock_path: config_dir.join("lock"),
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConfigFile {
    pub version: u32,
    pub active_workspace_id: Uuid,
    pub hotkey: String,
    pub master_enabled: bool,
    #[serde(default = "default_true")]
    pub logging_enabled: bool,
    #[serde(default)]
    pub text_input_mode: model::TextInputMode,
    pub window: WindowConfig,
    pub cursor: CursorConfigFile,
    pub workspaces: Vec<WorkspaceFile>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub maximized: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 800.0,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CursorConfigFile {
    pub saved_position: Position,
    pub has_saved_position: bool,
    pub capture_on_start: bool,
    pub use_saved_position: bool,
    pub click_delay_ms: u32,
    #[serde(default)]
    pub click_before_enter: bool,
    pub post_enter_click_mode: model::PostEnterClickMode,
}

impl Default for CursorConfigFile {
    fn default() -> Self {
        Self {
            saved_position: Position::default(),
            has_saved_position: false,
            capture_on_start: false,
            use_saved_position: false,
            click_delay_ms: 100,
            click_before_enter: false,
            post_enter_click_mode: model::PostEnterClickMode::None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WorkspaceFile {
    pub id: Uuid,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub settings: WorkspaceSettingsFile,
    pub messages: Vec<MessageFile>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WorkspaceSettingsFile {
    pub send_mode: model::SendMode,
    pub loop_continuously: bool,
    pub interval_ms: u32,
    pub enter_delay_ms: u32,
    #[serde(default)]
    pub typing_interval_ms: u32,
    #[serde(default)]
    pub start_delay_ms: u32,
    #[serde(default)]
    pub loop_delay_ms: u32,
    #[serde(default)]
    pub random_suffix_enabled: bool,
    #[serde(default = "default_random_suffix_count")]
    pub random_suffix_count: u32,
}

impl Default for WorkspaceSettingsFile {
    fn default() -> Self {
        Self {
            send_mode: model::SendMode::Sequential,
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
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MessageFile {
    pub id: Uuid,
    pub text: String,
    pub enabled: bool,
    pub sent_count: u32,
    pub last_sent_at: Option<String>,
}

pub struct RuntimeConfig {
    pub workspaces: Vec<Workspace>,
    pub active_workspace: usize,
    pub master_enabled: bool,
    pub hotkey: String,
    pub logging_enabled: bool,
    pub text_input_mode: model::TextInputMode,
    pub cursor: CursorConfig,
    pub window: WindowConfig,
}

impl ConfigFile {
    pub fn into_runtime(self) -> RuntimeConfig {
        let active_workspace = self
            .workspaces
            .iter()
            .position(|workspace| workspace.id == self.active_workspace_id)
            .unwrap_or(0);
        RuntimeConfig {
            workspaces: self.workspaces.into_iter().map(Workspace::from).collect(),
            active_workspace,
            master_enabled: self.master_enabled,
            hotkey: self.hotkey,
            logging_enabled: self.logging_enabled,
            text_input_mode: self.text_input_mode,
            cursor: CursorConfig::from(self.cursor),
            window: self.window,
        }
    }
}

impl From<WorkspaceFile> for Workspace {
    fn from(file: WorkspaceFile) -> Self {
        Self {
            id: file.id,
            name: file.name,
            created_at: file.created_at,
            updated_at: file.updated_at,
            settings: WorkspaceSettings::from(file.settings),
            messages: file.messages.into_iter().map(Message::from).collect(),
        }
    }
}

impl From<WorkspaceSettingsFile> for WorkspaceSettings {
    fn from(file: WorkspaceSettingsFile) -> Self {
        Self {
            send_mode: file.send_mode,
            loop_continuously: file.loop_continuously,
            interval_ms: file.interval_ms,
            enter_delay_ms: file.enter_delay_ms,
            typing_interval_ms: file.typing_interval_ms,
            start_delay_ms: file.start_delay_ms,
            loop_delay_ms: file.loop_delay_ms,
            random_suffix_enabled: file.random_suffix_enabled,
            random_suffix_count: file.random_suffix_count,
        }
    }
}

impl From<MessageFile> for Message {
    fn from(file: MessageFile) -> Self {
        Self {
            id: file.id,
            text: file.text,
            enabled: file.enabled,
            sent_count: file.sent_count,
            last_sent_at: file.last_sent_at,
        }
    }
}

impl From<CursorConfigFile> for CursorConfig {
    fn from(file: CursorConfigFile) -> Self {
        Self {
            saved_position: if file.has_saved_position {
                Some(file.saved_position)
            } else {
                None
            },
            capture_on_start: file.capture_on_start,
            use_saved_position: file.use_saved_position,
            click_delay_ms: file.click_delay_ms,
            click_before_enter: file.click_before_enter,
            post_enter_click_mode: file.post_enter_click_mode,
        }
    }
}

impl From<&Workspace> for WorkspaceFile {
    fn from(workspace: &Workspace) -> Self {
        Self {
            id: workspace.id,
            name: workspace.name.clone(),
            created_at: workspace.created_at.clone(),
            updated_at: workspace.updated_at.clone(),
            settings: WorkspaceSettingsFile::from(&workspace.settings),
            messages: workspace.messages.iter().map(MessageFile::from).collect(),
        }
    }
}

impl From<&WorkspaceSettings> for WorkspaceSettingsFile {
    fn from(settings: &WorkspaceSettings) -> Self {
        Self {
            send_mode: settings.send_mode,
            loop_continuously: settings.loop_continuously,
            interval_ms: settings.interval_ms,
            enter_delay_ms: settings.enter_delay_ms,
            typing_interval_ms: settings.typing_interval_ms,
            start_delay_ms: settings.start_delay_ms,
            loop_delay_ms: settings.loop_delay_ms,
            random_suffix_enabled: settings.random_suffix_enabled,
            random_suffix_count: settings.random_suffix_count,
        }
    }
}

impl From<&Message> for MessageFile {
    fn from(message: &Message) -> Self {
        Self {
            id: message.id,
            text: message.text.clone(),
            enabled: message.enabled,
            sent_count: message.sent_count,
            last_sent_at: message.last_sent_at.clone(),
        }
    }
}

impl From<&CursorConfig> for CursorConfigFile {
    fn from(config: &CursorConfig) -> Self {
        Self {
            saved_position: config.saved_position.unwrap_or_default(),
            has_saved_position: config.saved_position.is_some(),
            capture_on_start: config.capture_on_start,
            use_saved_position: config.use_saved_position,
            click_delay_ms: config.click_delay_ms,
            click_before_enter: config.click_before_enter,
            post_enter_click_mode: config.post_enter_click_mode,
        }
    }
}

pub fn default_config() -> ConfigFile {
    let workspace = WorkspaceFile {
        id: Uuid::new_v4(),
        name: "默认工作区".to_owned(),
        created_at: clock::now_rfc3339(),
        updated_at: clock::now_rfc3339(),
        settings: WorkspaceSettingsFile::default(),
        messages: Vec::new(),
    };
    ConfigFile {
        version: CONFIG_VERSION,
        active_workspace_id: workspace.id,
        hotkey: "Ctrl+Alt+S".to_owned(),
        master_enabled: true,
        logging_enabled: true,
        text_input_mode: model::TextInputMode::Clipboard,
        window: WindowConfig::default(),
        cursor: CursorConfigFile::default(),
        workspaces: vec![workspace],
    }
}

pub struct LoadedConfig {
    pub config: ConfigFile,
    pub hint: Option<String>,
    pub needs_save: bool,
}

pub fn load(path: &Path) -> LoadedConfig {
    if !path.exists() {
        return LoadedConfig {
            config: default_config(),
            hint: None,
            needs_save: true,
        };
    }
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => {
            tracing::error!(error = %error, "config_metadata_failed");
            return LoadedConfig {
                config: default_config(),
                hint: Some("配置读取失败，已使用默认配置".to_owned()),
                needs_save: false,
            };
        }
    };
    if metadata.len() > MAX_CONFIG_BYTES {
        tracing::warn!(size = metadata.len(), "config_too_large");
        return LoadedConfig {
            config: default_config(),
            hint: Some("配置文件超过 10MB，已使用默认配置".to_owned()),
            needs_save: false,
        };
    }
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<ConfigFile>(&bytes) {
            Ok(config) => LoadedConfig {
                config: sanitize(config),
                hint: None,
                needs_save: false,
            },
            Err(error) => {
                tracing::error!(error = %error, "config_parse_failed");
                let backup = path.with_file_name("config.json.bad");
                let _ = fs::rename(path, &backup);
                LoadedConfig {
                    config: default_config(),
                    hint: Some("配置损坏，已使用默认配置".to_owned()),
                    needs_save: true,
                }
            }
        },
        Err(error) => {
            tracing::error!(error = %error, "config_read_failed");
            LoadedConfig {
                config: default_config(),
                hint: Some("配置读取失败，已使用默认配置".to_owned()),
                needs_save: false,
            }
        }
    }
}

fn sanitize(mut config: ConfigFile) -> ConfigFile {
    config.version = CONFIG_VERSION;
    config.window.width = config.window.width.clamp(1024.0, 20000.0);
    config.window.height = config.window.height.clamp(640.0, 20000.0);
    if config.hotkey.trim().is_empty() {
        config.hotkey = "Ctrl+Alt+S".to_owned();
    }
    config.cursor.click_delay_ms = config.cursor.click_delay_ms.min(60000);
    if !config.cursor.has_saved_position {
        config.cursor.use_saved_position = false;
        if config.cursor.post_enter_click_mode == model::PostEnterClickMode::SavedPosition {
            config.cursor.post_enter_click_mode = model::PostEnterClickMode::None;
        }
    }
    for workspace in &mut config.workspaces {
        workspace.settings.interval_ms = workspace.settings.interval_ms.min(60000);
        workspace.settings.enter_delay_ms = workspace.settings.enter_delay_ms.min(60000);
        workspace.settings.typing_interval_ms = workspace.settings.typing_interval_ms.min(5000);
        workspace.settings.start_delay_ms = workspace.settings.start_delay_ms.min(60000);
        workspace.settings.loop_delay_ms = workspace.settings.loop_delay_ms.min(60000);
        workspace.settings.random_suffix_count = workspace.settings.random_suffix_count.min(32);
        for message in &mut workspace.messages {
            message.text = model::truncate_text(std::mem::take(&mut message.text));
        }
    }
    if config.workspaces.is_empty() {
        let workspace = default_config().workspaces.remove(0);
        config.workspaces.push(workspace);
    }
    if !config
        .workspaces
        .iter()
        .any(|workspace| workspace.id == config.active_workspace_id)
    {
        config.active_workspace_id = config.workspaces[0].id;
    }
    config
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("配置写入失败")]
    Io(#[from] std::io::Error),
    #[error("配置序列化失败")]
    Serialize(#[from] serde_json::Error),
}

pub struct ConfigStore {
    path: PathBuf,
    temp_path: PathBuf,
    pub failed: bool,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        let temp_path = path.with_file_name("config.json.tmp");
        Self {
            path,
            temp_path,
            failed: false,
        }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn save(&mut self, config: &ConfigFile) -> Result<(), ConfigError> {
        let result = self.write(config);
        if result.is_err() {
            self.failed = true;
            let _ = fs::remove_file(&self.temp_path);
        }
        result
    }

    fn write(&self, config: &ConfigFile) -> Result<(), ConfigError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(config)?;
        let mut file = fs::File::create(&self.temp_path)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&self.temp_path, &self.path)?;
        Ok(())
    }
}
