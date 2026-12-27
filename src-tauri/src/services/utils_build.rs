use serde::Deserialize;
use sqlx::{QueryBuilder, Sqlite};

/// 通用分页
#[derive(Debug, Deserialize, Clone)]
pub struct Pagination {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    pub order_by: Option<String>,
}

pub fn push_pagination(
    qb: &mut QueryBuilder<'_, Sqlite>,
    page: Option<&Pagination>,
    allowed: &[&str],
) {
    // 默认使用白名单的第一个字段，避免硬编码 "id" 导致的歧义
    let default_order = allowed.first().copied().unwrap_or("id");
    let order_by = page
        .and_then(|p| p.order_by.as_deref())
        .unwrap_or(default_order);

    // 处理 - 前缀（倒序）
    let (field, dir) = if let Some(stripped) = order_by.strip_prefix('-') {
        (stripped, "DESC")
    } else {
        (order_by, "ASC")
    };

    // 白名单校验
    let field = if allowed.contains(&field) {
        field
    } else {
        default_order
    };

    qb.push(format!(" ORDER BY {} {}", field, dir));

    let limit = page.and_then(|p| p.limit).unwrap_or(50).clamp(1, 500);
    let offset = page.and_then(|p| p.offset).unwrap_or(0).max(0);

    qb.push(" LIMIT ").push_bind(limit);
    qb.push(" OFFSET ").push_bind(offset);
}
