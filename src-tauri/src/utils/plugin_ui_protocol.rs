use std::borrow::Cow;
use std::path::{Path, PathBuf};

use tauri::Manager;
use tauri::http::{Response, StatusCode};

use crate::utils::plugin_path::{is_valid_kind, parse_plugin_number};

/// 协议名。前端 iframe 的 src 由后端 `get_plugin_ui_url` 生成，格式：
/// - macOS/Linux: `plugin-ui://localhost/plugins/<编号>/<kind>/ui/index.html`
/// - Windows:     `http://plugin-ui.localhost/plugins/<编号>/<kind>/ui/index.html`
pub const SCHEME: &str = "plugin-ui";

/// 生成插件 UI 入口的 iframe 地址（仅负责拼接，不检查文件是否存在）。
pub(crate) fn ui_entry_url(index: u32, kind: &str) -> String {
    let path = format!("/plugins/{index}/{kind}/ui/index.html");
    #[cfg(any(windows, target_os = "android"))]
    {
        format!("http://{SCHEME}.localhost{path}")
    }
    #[cfg(not(any(windows, target_os = "android")))]
    {
        format!("{SCHEME}://localhost{path}")
    }
}

/// 注册到 Builder 的异步 handler。
/// 用异步版本是为了把读文件放到 blocking 线程，不卡 Tokio worker。
pub fn handle_request_async(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let app_handle = context.app_handle().clone();
    let uri = request.uri().clone();

    tauri::async_runtime::spawn(async move {
        let response = process(&app_handle, &uri).await;
        responder.respond(response);
    });
}

async fn process(app: &tauri::AppHandle, uri: &tauri::http::Uri) -> Response<Cow<'static, [u8]>> {
    // 与 init/plugins.rs 使用同一路径：<app_data_dir>/plugins
    let plugins_dir = match app.path().app_data_dir() {
        Ok(d) => d.join("plugins"),
        Err(_) => return err_response(StatusCode::INTERNAL_SERVER_ERROR, "无法定位应用数据目录"),
    };

    // 路径解析（canonicalize）与文件读取都属于同步文件 IO，统一放到 blocking 线程
    let uri_for_task = uri.clone();
    let read_result = tauri::async_runtime::spawn_blocking(move || {
        let path = resolve_file_path(&uri_for_task, &plugins_dir)?;
        let bytes =
            std::fs::read(&path).map_err(|e| PathError::NotFound(format!("读取失败: {e}")))?;
        Ok::<_, PathError>((path, bytes))
    })
    .await;

    let (file_path, bytes) = match read_result {
        Ok(Ok(result)) => result,
        Ok(Err(PathError::NotFound(m))) => return err_response(StatusCode::NOT_FOUND, &m),
        Ok(Err(PathError::Forbidden(m))) => return err_response(StatusCode::FORBIDDEN, &m),
        Ok(Err(PathError::BadRequest(m))) => return err_response(StatusCode::BAD_REQUEST, &m),
        Err(_) => return err_response(StatusCode::INTERNAL_SERVER_ERROR, "读文件任务失败"),
    };

    let mime = mime_for(&file_path);

    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", mime)
        .header("Cache-Control", "no-cache")
        .header("Access-Control-Allow-Origin", "null")
        .body(Cow::Owned(bytes))
        .unwrap_or_else(|_| err_response(StatusCode::INTERNAL_SERVER_ERROR, "构造响应失败"))
}

// ==================== 路径解析 ====================

#[derive(Debug)]
enum PathError {
    BadRequest(String),
    Forbidden(String),
    NotFound(String),
}

/// URL path 形如 `/plugins/<编号>/<kind>/ui/...`。
///
/// 安全边界：
/// - 编号必须是规范正整数，kind 必须通过统一校验；
/// - URL 解码后任何段都不能是 `.` / `..` / 空段，不能带反斜杠；
/// - 目标文件 canonicalize 后必须仍位于 `<plugin_root>/ui` 内，阻断符号链接逃逸。
fn resolve_file_path(uri: &tauri::http::Uri, plugins_dir: &Path) -> Result<PathBuf, PathError> {
    let raw = uri.path().trim_start_matches('/');
    if raw.is_empty() {
        return Err(PathError::BadRequest("路径为空".into()));
    }

    let decoded = percent_decode(raw)?;
    if decoded.contains('\\') || decoded.contains('\0') || decoded.contains(':') {
        return Err(PathError::BadRequest("路径含非法字符".into()));
    }

    let segments: Vec<&str> = decoded.split('/').collect();
    if segments
        .iter()
        .any(|seg| seg.is_empty() || *seg == "." || *seg == "..")
    {
        return Err(PathError::Forbidden("路径含非法段".into()));
    }
    if segments.len() < 5 || segments[0] != "plugins" || segments[3] != "ui" {
        return Err(PathError::BadRequest(
            "路径格式应为 /plugins/<编号>/<kind>/ui/<文件>".into(),
        ));
    }

    let Some(index) = parse_plugin_number(segments[1]) else {
        return Err(PathError::BadRequest(format!(
            "非法插件编号: {}",
            segments[1]
        )));
    };
    let kind = segments[2];
    if !is_valid_kind(kind) {
        return Err(PathError::BadRequest(format!("非法 kind: {kind}")));
    }

    // 用规范化后的编号段，避免绕过编号格式检查
    let plugins_canon = plugins_dir
        .canonicalize()
        .map_err(|_| PathError::NotFound("插件根目录不存在".into()))?;
    let plugin_root = plugins_dir.join(index.to_string()).join(kind);
    let plugin_root_canon = plugin_root
        .canonicalize()
        .map_err(|_| PathError::NotFound(format!("插件 {index}/{kind} 不存在")))?;
    if !plugin_root_canon.starts_with(&plugins_canon) {
        return Err(PathError::Forbidden("插件目录越界或为符号链接".into()));
    }
    let ui_root = plugin_root
        .join("ui")
        .canonicalize()
        .map_err(|_| PathError::NotFound(format!("插件 {index}/{kind} 没有 UI 目录")))?;
    if !ui_root.starts_with(&plugin_root_canon) {
        return Err(PathError::Forbidden("UI 目录越界或为符号链接".into()));
    }

    let mut candidate = ui_root.clone();
    for seg in &segments[4..] {
        candidate.push(seg);
    }
    let cand_canon = candidate
        .canonicalize()
        .map_err(|_| PathError::NotFound(format!("UI 文件不存在: {}", segments[4..].join("/"))))?;

    if !cand_canon.starts_with(&ui_root) {
        return Err(PathError::Forbidden("路径越界".into()));
    }
    if !cand_canon.is_file() {
        return Err(PathError::NotFound("目标不是文件".into()));
    }

    Ok(cand_canon)
}

fn percent_decode(s: &str) -> Result<String, PathError> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
            return Err(PathError::BadRequest("URL 百分号编码非法".into()));
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).map_err(|_| PathError::BadRequest("URL 不是合法 UTF-8".into()))
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

// ==================== Content-Type ====================

fn mime_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn err_response(status: StatusCode, msg: &str) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(Cow::Owned(msg.as_bytes().to_vec()))
        .unwrap_or_else(|_| Response::new(Cow::Owned(b"response error".to_vec())))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn parse_uri(path: &str) -> tauri::http::Uri {
        path.parse().unwrap()
    }

    #[test]
    fn ui_url_uses_expected_protocol_path() {
        let url = ui_entry_url(2, "hello_wasm");
        assert!(url.ends_with("/plugins/2/hello_wasm/ui/index.html"));
        assert!(url.starts_with(SCHEME) || url.starts_with("http://plugin-ui.localhost"));
    }

    #[test]
    fn percent_decode_rejects_invalid_sequence() {
        assert!(matches!(
            percent_decode("%zz"),
            Err(PathError::BadRequest(_))
        ));
        assert_eq!(percent_decode("a%2Fb").unwrap_or_default(), "a/b");
    }

    fn setup_ui() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let plugins_dir = dir.path().join("plugins");
        let root = plugins_dir.join("1").join("hello_wasm");
        fs::create_dir_all(root.join("ui").join("assets")).unwrap();
        fs::write(root.join("ui").join("index.html"), "<html></html>").unwrap();
        fs::write(
            root.join("ui").join("assets").join("app.js"),
            "console.log(1)",
        )
        .unwrap();
        fs::write(root.join("manifest.json"), "{}").unwrap();
        (dir, plugins_dir)
    }

    #[test]
    fn resolves_existing_file_inside_ui_dir() {
        let (_dir, plugins_dir) = setup_ui();
        let uri: tauri::http::Uri = parse_uri("/plugins/1/hello_wasm/ui/assets/app.js");
        let resolved = resolve_file_path(&uri, &plugins_dir).unwrap();
        assert!(resolved.ends_with("ui/assets/app.js"));
    }

    #[test]
    fn rejects_traversal_and_encoded_dot_segments() {
        let (_dir, plugins_dir) = setup_ui();
        for path in [
            "/plugins/1/hello_wasm/ui/../manifest.json",
            "/plugins/1/hello_wasm/ui/%2e%2e/manifest.json",
            "/plugins/1/hello_wasm/ui/..%2fmanifest.json",
            "/plugins/1/hello_wasm/ui//assets/app.js",
        ] {
            let uri: tauri::http::Uri = parse_uri(path);
            assert!(
                matches!(
                    resolve_file_path(&uri, &plugins_dir),
                    Err(PathError::Forbidden(_))
                ),
                "应拒绝路径: {path}"
            );
        }
    }

    #[test]
    fn rejects_bad_prefix_number_kind_and_characters() {
        let (_dir, plugins_dir) = setup_ui();
        for path in [
            "/plugins/01/hello_wasm/ui/index.html",
            "/plugins/0/hello_wasm/ui/index.html",
            "/plugins/1/bad.kind/ui/index.html",
            "/plugins/1/hello_wasm/ui/assets\\app.js",
            "/plugins/1/hello_wasm/ui/C:/app.js",
            "/other/1/hello_wasm/ui/index.html",
        ] {
            let uri: tauri::http::Uri = parse_uri(path);
            assert!(
                matches!(
                    resolve_file_path(&uri, &plugins_dir),
                    Err(PathError::BadRequest(_)) | Err(PathError::Forbidden(_))
                ),
                "应拒绝路径: {path}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape_from_ui_dir() {
        use std::os::unix::fs::symlink;

        let (dir, plugins_dir) = setup_ui();
        let outside = dir.path().join("outside.js");
        fs::write(&outside, "secret").unwrap();
        let ui = plugins_dir.join("1").join("hello_wasm").join("ui");
        symlink(&outside, ui.join("leak.js")).unwrap();
        let uri: tauri::http::Uri = parse_uri("/plugins/1/hello_wasm/ui/leak.js");
        assert!(matches!(
            resolve_file_path(&uri, &plugins_dir),
            Err(PathError::Forbidden(_))
        ));

        // 整个 ui 目录是符号链接时也必须拒绝
        let outside_ui = dir.path().join("outside_ui");
        fs::create_dir_all(&outside_ui).unwrap();
        fs::write(outside_ui.join("index.html"), "secret").unwrap();
        fs::remove_dir_all(&ui).unwrap();
        symlink(&outside_ui, &ui).unwrap();
        let uri: tauri::http::Uri = parse_uri("/plugins/1/hello_wasm/ui/index.html");
        assert!(matches!(
            resolve_file_path(&uri, &plugins_dir),
            Err(PathError::Forbidden(_))
        ));
    }
}
