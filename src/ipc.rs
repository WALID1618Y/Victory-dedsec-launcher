//! Typed IPC commands sent from the WebView2 UI to the native Rust host.

use serde::Deserialize;

use crate::config::{BindingsConfig, LauncherConfig};

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientCommand {
    UiReady,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    WindowDrag,
    RequestBootstrap,
    OpenFolder {
        target: String,
    },
    SaveConfig {
        config: LauncherConfig,
        #[serde(default)]
        bindings: Option<BindingsConfig>,
    },
    LaunchGame {
        config: LauncherConfig,
        #[serde(default)]
        bindings: Option<BindingsConfig>,
        #[serde(default)]
        warm_only: bool,
        #[serde(default)]
        preload_all: bool,
    },
    CancelLaunch,
    PickGameExe,
    ExportSave,
    RestoreSave {
        name: String,
    },
    InstallSdk {
        target: String,
        #[serde(default)]
        force: bool,
    },
}
