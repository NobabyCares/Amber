use serde::{Deserialize, Serialize};

#[derive(Serialize, Debug, Clone, Deserialize, sqlx::FromRow)]
pub(crate) struct Tag {
    pub id: i64,
    pub name: String,
}
