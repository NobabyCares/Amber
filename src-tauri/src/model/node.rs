use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, sqlx::FromRow)]
pub struct Node {
    pub id: i64,
    pub store_house_id: Option<i64>,
    pub hidden: bool,
    pub name: String,
    pub hash: String,
    pub path: String,
    pub file_type: String,
    pub create_time: DateTime<Utc>,

    // NodeInfo 的字段，平铺在这里
    pub total_minute: i64,
    pub score: i64,
    pub description: Option<String>,
    pub last_time: Option<DateTime<Utc>>,
}
impl Node {
    /// 根据路径生成
    pub fn new(name: String, hash: String, path: String, file_type: String) -> Self {
        Self {
            id: 0,
            store_house_id: None,
            hidden: false,
            name,
            hash,
            path,
            file_type,
            create_time: Utc::now(),
            total_minute: 0,
            score: 0,
            description: None,
            last_time: None,
        }
    }
}
