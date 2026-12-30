mod commands;
mod init;
mod model;
#[cfg(feature = "plugins")]
mod plugins;
mod services;
mod utils;

use log::error;
#[cfg(feature = "plugins")]
use log::{info, warn};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .manage(init::note::NoteRoot::default())
        // ============ 日志 ============
        .plugin(init::logger::init_logger());

    // ============ 自定义协议（仅插件 feature 启用） ============
    #[cfg(feature = "plugins")]
    let builder = builder.register_asynchronous_uri_scheme_protocol(
        crate::utils::plugin_ui_protocol::SCHEME,
        crate::utils::plugin_ui_protocol::handle_request_async,
    );

    builder
        // ============ 初始化 ============
        .setup(|app| {
            let handle = app.handle().clone();

            // 1. WebView2 检测（仅 Windows，插件 UI 用，随 plugins feature 开启）
            #[cfg(feature = "plugins")]
            init::webview2::init_webview2_state(&handle);

            // 2. 数据库 + 插件（异步）
            tauri::async_runtime::block_on(async move {
                if let Err(e) = init::database::init_database_state(&handle).await {
                    error!("❌ 数据库初始化失败: {}", e);
                }

                #[cfg(feature = "plugins")]
                if let Err(e) = init::plugins::init_plugin_state(&handle).await {
                    warn!("⚠️ 插件初始化失败: {}", e);
                }

                #[cfg(feature = "plugins")]
                info!("✅ 所有初始化完成");
            });

            Ok(())
        })
        // ============ 其他插件 ============
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // ============ 命令注册（统一在 register.rs） ============
        .invoke_handler(commands::register::handlers())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
