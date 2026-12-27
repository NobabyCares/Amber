use std::borrow::Cow;
use std::path::{Path, PathBuf};

use tauri::Manager;
use tauri::http::{Response, StatusCode};

/// 协议名。前端 iframe 的 src 会用到：
/// - macOS/Linux: plugin-ui://localhost/<kind>/ui/index.html
/// - Windows:     http://plugin-ui.localhost/<kind>/ui/index.html
pub const SCHEME: &str = "plugin-ui";

/// 注册到 Builder 的异步 handler。
/// 用异步版本是为了把读文件放到 blocking 线程，不卡 Tokio worker。
pub fn handle_request_async(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    // 从 context 里取出 AppHandle（而不是直接接收 &AppHandle）
    let app_handle = context.app_handle().clone();
    let uri = request.uri().clone();

    tauri::async_runtime::spawn(async move {
        let response = process(&app_handle, &uri).await;
        responder.respond(response);
    });
}

async fn process(app: &tauri::AppHandle, uri: &tauri::http::Uri) -> Response<Cow<'static, [u8]>> {
    // 1. 定位 plugins 目录（和 setup 里一致）
    let plugins_dir = match app.path().app_data_dir() {
        Ok(d) => d.join("plugins"),
        Err(_) => return err_response(StatusCode::INTERNAL_SERVER_ERROR, "无法定位应用数据目录"),
    };

    // 2. 解析请求路径 → 磁盘路径，做白名单 + 越界校验
    let file_path = match resolve_file_path(uri, &plugins_dir) {
        Ok(p) => p,
        Err(PathError::NotFound(m)) => return err_response(StatusCode::NOT_FOUND, &m),
        Err(PathError::Forbidden(m)) => return err_response(StatusCode::FORBIDDEN, &m),
        Err(PathError::BadRequest(m)) => return err_response(StatusCode::BAD_REQUEST, &m),
    };

    // 3. 读文件（阻塞 IO 放到 blocking 线程池）
    let read_path = file_path.clone();
    let bytes = match tauri::async_runtime::spawn_blocking(move || std::fs::read(&read_path)).await
    {
        Ok(Ok(b)) => b,
        Ok(Err(e)) => return err_response(StatusCode::NOT_FOUND, &format!("读取失败: {}", e)),
        Err(_) => return err_response(StatusCode::INTERNAL_SERVER_ERROR, "读文件任务失败"),
    };

    // 4. 按扩展名给 Content-Type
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

enum PathError {
    BadRequest(String),
    Forbidden(String),
    NotFound(String),
}

/// URL path 形如 `/<kind>/ui/index.html`（两种平台 URI 的 path 部分一致）。
fn resolve_file_path(uri: &tauri::http::Uri, plugins_dir: &Path) -> Result<PathBuf, PathError> {
    let raw = uri.path().trim_start_matches('/');
    if raw.is_empty() {
        return Err(PathError::BadRequest("路径为空".into()));
    }

    let decoded = percent_decode(raw);

    if decoded.split('/').any(|seg| seg == ".." || seg == ".") {
        return Err(PathError::Forbidden("路径含非法段".into()));
    }

    let (kind, rest) = decoded
        .split_once('/')
        .ok_or_else(|| PathError::BadRequest("缺少 kind 段".into()))?;

    if !is_valid_ident(kind) {
        return Err(PathError::BadRequest(format!("非法 kind: {}", kind)));
    }

    // base 到插件目录，不再加 "ui"
    let base = plugins_dir.join(kind);
    let candidate = base.join(rest);

    // ui 根目录作为安全边界
    let ui_root = base
        .join("ui")
        .canonicalize()
        .map_err(|_| PathError::NotFound(format!("插件 {} 没有 UI 目录", kind)))?;
    let cand_canon = candidate.canonicalize().map_err(|_| {
        PathError::NotFound(format!(
            "文件不存在: {}（解析路径: {}）",
            rest,
            candidate.display()
        ))
    })?;

    // 必须落在 ui/ 内，杜绝访问 plugins/<kind>/data.db 等
    if !cand_canon.starts_with(&ui_root) {
        return Err(PathError::Forbidden("路径越界".into()));
    }

    Ok(cand_canon)
}

fn is_valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .next()
            // 首字符：字母或下划线（不允许数字）
            .map_or(false, |c| c.is_ascii_alphabetic() || c == '_')
            // 剩余字符：字母、数字或下划线
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn percent_decode(s: &str) -> String {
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
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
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
        .unwrap()
}
