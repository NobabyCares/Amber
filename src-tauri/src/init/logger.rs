use tauri::Wry;
use tauri::plugin::TauriPlugin;
use tauri_plugin_log::{Target, TargetKind};
/// 创建日志插件
pub fn init_logger() -> TauriPlugin<Wry> {
    tauri_plugin_log::Builder::new()
        .targets([
            Target::new(TargetKind::Stdout),
            Target::new(TargetKind::LogDir { file_name: None }),
        ])
        // ✅ 日志级别（生产用 Info，开发可改 Debug）
        .level(log::LevelFilter::Info)
        // ✅ 日志格式（可选，带时间戳）
        .format(|out, message, record| {
            out.finish(format_args!(
                "[{}] [{}] {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                record.level(),
                message
            ))
        })
        .build()
}
