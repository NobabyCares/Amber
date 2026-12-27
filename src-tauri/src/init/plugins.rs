use crate::commands::plugin::PluginState;
use crate::plugins::plugin_manager::PluginManager;
use log::{debug, error, info, warn};
use tauri::Manager;
use tauri::Wry;
/// 扫描插件目录并注册到 App State
pub async fn init_plugin_state(app: &tauri::AppHandle<Wry>) -> Result<(), String> {
    let plugins_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取 app_data_dir 失败: {}", e))?
        .join("plugins");

    info!("插件目录: {}", plugins_dir.display());

    let mut registry = PluginManager::new(plugins_dir);
    match registry.scan() {
        Ok(_) => info!("✅ 插件扫描完成"),
        Err(e) => warn!("⚠️ 插件扫描失败: {}", e),
    }

    app.manage(PluginState(std::sync::Mutex::new(registry)));
    Ok(())
}
