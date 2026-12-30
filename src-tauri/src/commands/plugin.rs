use std::path::Path;
use std::sync::Arc;

use tauri::State;

use crate::init::webview2::WebView2Status;
use crate::plugins::{DispatchResult, PluginArgs, PluginInfo, PluginManager};

pub struct PluginState(pub Arc<PluginManager>);

#[tauri::command]
pub fn list_plugins(state: State<'_, PluginState>) -> Result<Vec<PluginInfo>, String> {
    state.0.list().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn refresh_plugins(state: State<'_, PluginState>) -> Result<Vec<PluginInfo>, String> {
    let manager = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || manager.refresh())
        .await
        .map_err(|e| format!("刷新插件任务失败: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_plugin(
    state: State<'_, PluginState>,
    zip_path: String,
) -> Result<PluginInfo, String> {
    if zip_path.trim().is_empty() {
        return Err("zip 路径不能为空".to_string());
    }
    let manager = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || manager.import_zip(Path::new(&zip_path)))
        .await
        .map_err(|e| format!("导入插件任务失败: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn dispatch_dynamic_tag(
    state: State<'_, PluginState>,
    args: PluginArgs,
) -> Result<DispatchResult, String> {
    state.0.dispatch(&args).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_plugin_style(
    state: State<'_, PluginState>,
    args: PluginArgs,
) -> Result<String, String> {
    state.0.get_style(&args).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_plugin_ui_url(
    state: State<'_, PluginState>,
    kind: String,
    index: Option<u32>,
) -> Result<String, String> {
    state
        .0
        .ui_url(&kind, index)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn backup_plugins(
    state: State<'_, PluginState>,
    target_path: String,
) -> Result<String, String> {
    if target_path.trim().is_empty() {
        return Err("备份路径不能为空".to_string());
    }
    let manager = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || manager.backup_plugins(Path::new(&target_path)))
        .await
        .map_err(|e| format!("备份插件任务失败: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_webview2_status(status: State<'_, WebView2Status>) -> WebView2Status {
    status.inner().clone()
}
