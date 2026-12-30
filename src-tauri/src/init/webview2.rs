use log::info;
#[cfg(windows)]
use log::warn;
use tauri::Manager;
#[cfg(windows)]
const MIN_WEBVIEW2_VERSION: &str = "1.0.2365.46";
#[derive(Debug, Clone, serde::Serialize)]
pub struct WebView2Status {
    pub version: String,
    pub sufficient: bool,
}

/// 检测 WebView2 版本并注册状态（仅 Windows 生效）
pub fn init_webview2_state(app: &tauri::AppHandle) {
    #[cfg(windows)]
    {
        match crate::utils::webview2_check::check_webview2_version() {
            Some(ver) => {
                if crate::utils::webview2_check::is_version_gte(&ver, MIN_WEBVIEW2_VERSION) {
                    info!(
                        "✅ WebView2 版本 {} >= {}，插件 UI 可用",
                        ver, MIN_WEBVIEW2_VERSION
                    );
                    app.manage(WebView2Status {
                        version: ver,
                        sufficient: true,
                    });
                } else {
                    warn!(
                        "⚠️ WebView2 版本 {} 低于 {}，插件设置页 iframe 子资源可能无法加载",
                        ver, MIN_WEBVIEW2_VERSION
                    );
                    app.manage(WebView2Status {
                        version: ver,
                        sufficient: false,
                    });
                }
            }
            None => {
                warn!("⚠️ 未检测到 WebView2 运行时，插件 UI 不可用");
                app.manage(WebView2Status {
                    version: "unknown".to_string(),
                    sufficient: false,
                });
            }
        }
    }

    #[cfg(not(windows))]
    {
        info!("非 Windows 平台，跳过 WebView2 检测");
        app.manage(WebView2Status {
            version: "n/a".to_string(),
            sufficient: true,
        });
    }
}
