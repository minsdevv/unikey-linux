use crate::charset::Charset;
use crate::config::{Config, InputMethod};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn socket_path() -> PathBuf {
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
        PathBuf::from(runtime).join("unikey-linux.sock")
    } else {
        PathBuf::from("/tmp/unikey-linux.sock")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum IpcRequest {
    Status,
    Toggle,
    SetEnabled {
        enabled: bool,
    },
    SetMethod {
        method: InputMethod,
    },
    GetConfig,
    UpdateConfig {
        config: Config,
    },
    ReloadConfig,
    ConvertClipboard {
        from: Charset,
        to: Charset,
        strip_tone: bool,
    },
    Quit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusInfo {
    pub enabled: bool,
    pub input_method: InputMethod,
    pub active_window: String,
    pub modern_tone_style: bool,
    pub backspace_restore: bool,
    pub macro_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "ok", rename_all = "kebab-case")]
pub enum IpcResponse {
    Status { status: StatusInfo },
    Config { config: Config },
    Message { message: String },
    Error { error: String },
}
