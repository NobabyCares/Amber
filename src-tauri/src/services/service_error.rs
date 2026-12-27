// src/services/error.rs
use std::fmt;
use std::io;

#[derive(Debug)]
#[allow(dead_code)] // Conflict / NotFound 供后续绑定、删除流程使用
pub enum ServiceError {
    /// 参数/校验类错误（如“路径不能为空”）
    Validation(String),
    /// 业务规则冲突（如“仓库名已存在”）
    Conflict(String),
    /// 资源不存在
    NotFound(String),
    /// 数据库错误
    Db(sqlx::Error),
    /// 外部依赖错误（如文件读取、JSON 解析）
    External(String),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::Validation(msg) => write!(f, "参数错误: {}", msg),
            ServiceError::Conflict(msg) => write!(f, "冲突: {}", msg),
            ServiceError::NotFound(msg) => write!(f, "未找到: {}", msg),
            ServiceError::Db(e) => write!(f, "数据库错误: {}", e),
            ServiceError::External(msg) => write!(f, "外部错误: {}", msg),
        }
    }
}

impl std::error::Error for ServiceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ServiceError::Db(e) => Some(e),
            _ => None,
        }
    }
}

impl From<sqlx::Error> for ServiceError {
    fn from(e: sqlx::Error) -> Self {
        ServiceError::Db(e)
    }
}

impl From<serde_json::Error> for ServiceError {
    fn from(e: serde_json::Error) -> Self {
        ServiceError::External(format!("JSON 解析失败: {}", e))
    }
}

// 1. 实现 io::Error 的转换
impl From<io::Error> for ServiceError {
    fn from(err: io::Error) -> Self {
        ServiceError::External(err.to_string())
    }
}
