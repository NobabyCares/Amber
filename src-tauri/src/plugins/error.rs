use std::fmt;
use std::path::Path;

/// 插件模块统一错误类型；消息全部为中文，命令层直接 `to_string()` 返回前端。
#[derive(Debug)]
pub(crate) enum PluginError {
    /// 参数/校验失败（非法 kind、manifest 不合法、zip 不安全、签名不符等）
    Validation(String),
    /// 目标不存在（插件、编号、文件等）
    NotFound(String),
    /// WASM 调用超时
    Timeout(String),
    /// 文件 IO、ZIP、WASM 编译/执行等外部失败
    External(String),
}

impl PluginError {
    pub(crate) fn validation(msg: impl Into<String>) -> Self {
        Self::Validation(msg.into())
    }

    pub(crate) fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }

    pub(crate) fn timeout(msg: impl Into<String>) -> Self {
        Self::Timeout(msg.into())
    }

    pub(crate) fn external(msg: impl Into<String>) -> Self {
        Self::External(msg.into())
    }

    pub(crate) fn io(action: &str, path: &Path, err: std::io::Error) -> Self {
        Self::External(format!("{action}失败（{}）: {err}", path.display()))
    }
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(msg) => write!(f, "参数错误: {msg}"),
            Self::NotFound(msg) => write!(f, "未找到: {msg}"),
            Self::Timeout(msg) => write!(f, "插件调用超时: {msg}"),
            Self::External(msg) => write!(f, "插件错误: {msg}"),
        }
    }
}

impl std::error::Error for PluginError {}

impl From<std::io::Error> for PluginError {
    fn from(err: std::io::Error) -> Self {
        Self::External(format!("文件操作失败: {err}"))
    }
}

impl From<serde_json::Error> for PluginError {
    fn from(err: serde_json::Error) -> Self {
        Self::Validation(format!("JSON 解析失败: {err}"))
    }
}
