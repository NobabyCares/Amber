use std::sync::Arc;

use log::{info, warn};
use tauri::Manager;
use tauri::Wry;

use crate::commands::plugin::PluginState;
use crate::plugins::PluginManager;

/// 扫描插件目录并注册到 App State。启动阶段只读 manifest；WASM 在导入/刷新/首次调用时编译。
pub async fn init_plugin_state(app: &tauri::AppHandle<Wry>) -> Result<(), String> {
    let plugins_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取 app_data_dir 失败: {e}"))?
        .join("plugins");

    info!("插件目录: {}", plugins_dir.display());

    // 初始化扫描涉及目录与文件 IO，放到 blocking 线程，避免阻塞 Tokio worker
    let manager = tauri::async_runtime::spawn_blocking(move || {
        let manager = PluginManager::new(plugins_dir).map_err(|e| e.to_string())?;
        if let Err(e) = manager.initial_scan() {
            warn!("⚠️ 插件扫描失败: {e}");
        }
        Ok::<_, String>(manager)
    })
    .await
    .map_err(|e| format!("初始化插件任务失败: {e}"))??;

    app.manage(PluginState(Arc::new(manager)));
    Ok(())
}
