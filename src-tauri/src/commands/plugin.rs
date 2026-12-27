/*use crate::plugins::plugin_args::PluginArgs;
use crate::plugins::plugin_db_request_response::{DbRequest, DbResponse};
use crate::plugins::plugin_db_service::PluginDbService;
use crate::plugins::plugin_entry::PluginEntry; // ★ 引入这个
use crate::plugins::plugin_manager::PluginManager;
use crate::plugins::plugin_manifest::PluginManifest;
use crate::plugins::plugin_wasm_host::PluginWasmHost;

use tauri::State;
use wasmtime::Engine; // ★ 引入这个

pub struct PluginState(pub std::sync::Mutex<PluginManager>);

#[derive(Debug, Clone, serde::Serialize)]
pub struct WebView2Status {
    pub version: String,
    pub sufficient: bool,
}

#[tauri::command]
pub async fn plugin_db_query(
    kind: String,
    request: DbRequest,
    state: State<'_, PluginState>,
) -> Result<DbResponse, String> {
    // 构造 PluginArgs 以便传给 get_db_context
    let args = PluginArgs {
        kind,
        content: String::new(),
    };

    let (db_path, schema_info) = {
        let manager = state.0.lock().map_err(|e| e.to_string())?;
        manager
            .get_db_context(&args)
            // ★ Option 转 Result
            .ok_or_else(|| format!("插件 {} 没有可用数据库", args.kind))?
    };

    let resp = PluginDbService::handle(&db_path, &schema_info, &request).await;
    Ok(resp)
}

#[tauri::command]
pub async fn list_plugins(state: State<'_, PluginState>) -> Result<Vec<PluginManifest>, String> {
    let mut manager = state.0.lock().map_err(|e| e.to_string())?;
    // ★ map_err 转 String
    manager.scan().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn dispatch_dynamic_tag(
    state: State<'_, PluginState>,
    args: PluginArgs,
) -> Result<String, String> {
    // 1. 用新增的方法，在锁内克隆出 Engine 和 Entry，随后大括号结束，锁被立即释放
    let (engine, entry) = {
        let manager = state.0.lock().map_err(|e| e.to_string())?;
        manager
            .get_dispatch_context(&args.kind)
            .ok_or_else(|| format!("找不到插件: {}", args.kind))?
    }; // ★ 锁在此处释放，后续 .await 完全没有问题

    // 2. 在锁外序列化参数
    let serialized_args = serde_json::to_vec(&args).map_err(|e| e.to_string())?;

    // 3. 在锁外异步执行
    let host = PluginWasmHost::new(&engine, &entry);
    host.dispatch(&serialized_args)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_plugin_style(
    state: State<'_, PluginState>,
    args: PluginArgs,
) -> Result<String, String> {
    let manager = state.0.lock().map_err(|e| e.to_string())?;
    // ★ map_err 转 String
    manager.get_style(&args).map_err(|e| e.to_string())
}*/
use crate::plugins::plugin_manager::PluginManager;

pub struct PluginState(pub std::sync::Mutex<PluginManager>);
