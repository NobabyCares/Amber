use std::fmt;

#[derive(Debug)]
pub enum PluginError {
    /// 参数/校验类错误（如 manifest 缺失、路径越界）
    Validation(String),
    /// 文件系统 IO 错误
    Io(std::io::Error),
    /// JSON 解析/序列化错误
    Json(serde_json::Error),
    /// WASM 实例化或执行错误
    Wasm(wasmtime::Error),
    /// 数据库操作错误
    Db(sqlx::Error),
    /// UTF-8 转换错误
    Utf8(std::string::FromUtf8Error),
    /// 插件业务逻辑自定义错误（万能兜底）
    Custom(String),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluginError::Validation(msg) => write!(f, "参数/校验错误: {}", msg),
            PluginError::Io(e) => write!(f, "文件系统错误: {}", e),
            PluginError::Json(e) => write!(f, "JSON 错误: {}", e),
            PluginError::Wasm(e) => write!(f, "WASM 执行错误: {}", e),
            PluginError::Db(e) => write!(f, "数据库错误: {}", e),
            PluginError::Utf8(e) => write!(f, "UTF-8 转换错误: {}", e),
            PluginError::Custom(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for PluginError {}

// ============ 自动转换（让 ? 更好用） ============
impl From<wasmtime::MemoryAccessError> for PluginError {
    fn from(e: wasmtime::MemoryAccessError) -> Self {
        PluginError::Wasm(wasmtime::Error::from(e))
    }
}
impl From<std::io::Error> for PluginError {
    fn from(e: std::io::Error) -> Self {
        PluginError::Io(e)
    }
}

impl From<serde_json::Error> for PluginError {
    fn from(e: serde_json::Error) -> Self {
        PluginError::Json(e)
    }
}

impl From<wasmtime::Error> for PluginError {
    fn from(e: wasmtime::Error) -> Self {
        PluginError::Wasm(e)
    }
}

impl From<sqlx::Error> for PluginError {
    fn from(e: sqlx::Error) -> Self {
        PluginError::Db(e)
    }
}

impl From<std::string::FromUtf8Error> for PluginError {
    fn from(e: std::string::FromUtf8Error) -> Self {
        PluginError::Utf8(e)
    }
}

// ============ 便捷构造函数 ============

impl PluginError {
    /// 快捷构造：PluginError::custom(format!("xxx {}", y))
    pub fn custom(msg: impl Into<String>) -> Self {
        PluginError::Custom(msg.into())
    }
}
