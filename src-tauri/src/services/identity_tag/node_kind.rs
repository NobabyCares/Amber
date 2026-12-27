use super::super::utils_build;
use super::{IdentityKind, Pagination, ServiceError};
use crate::model::node::Node;

use async_trait::async_trait;
use serde_json::Value;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

pub struct NodeKind;

#[async_trait]
impl IdentityKind for NodeKind {
    fn name(&self) -> &'static str {
        "node"
    }

    async fn fetch_by_tag(
        &self,
        pool: &SqlitePool,
        tag_id: i64,
        page: Option<&Pagination>,
    ) -> Result<Value, ServiceError> {
        let mut qb = QueryBuilder::<'_, Sqlite>::new(
            "SELECT n.* FROM identity_tag it
             INNER JOIN node n ON n.id = it.identity_id
             WHERE it.tag_id = ",
        );
        qb.push_bind(tag_id);
        utils_build::push_pagination(&mut qb, page, &["n.id", "n.name", "n.create_time"]);

        let rows = qb
            .build_query_as::<Node>()
            .fetch_all(pool)
            .await
            .map_err(ServiceError::Db)?;

        serde_json::to_value(rows).map_err(|e| ServiceError::External(e.to_string()))
    }
}
