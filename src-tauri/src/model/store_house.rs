use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StoreHouse {
    pub id: i64,
    pub count: i64,
    pub name: String,
    pub path: Vec<String>,
    pub create_time: DateTime<Utc>,
}

impl StoreHouse {
    pub fn new(name: String, path: Vec<String>) -> Self {
        Self {
            id: 0,
            name,
            path,
            count: 0,
            create_time: Utc::now(),
        }
    }
}
