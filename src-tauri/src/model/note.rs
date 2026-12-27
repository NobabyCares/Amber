use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, sqlx::FromRow)]
pub(crate) struct Note {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub author: String,
    pub create_time: DateTime<Utc>,
    pub update_time: DateTime<Utc>,
}

impl Note {
    pub fn new(name: String, path: String, author: String) -> Self {
        Self {
            id: 0,
            name,
            path,
            author,
            create_time: Utc::now(),
            update_time: Utc::now(),
        }
    }
}
