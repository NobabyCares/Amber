use super::service_error::ServiceError;
use super::utils_build;
use super::utils_build::Pagination;

use crate::model::tag::Tag;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::Value;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};

// ============ 每种类型的实现 ============
mod node_kind;
mod note_kind;
pub use node_kind::NodeKind;
pub use note_kind::NoteKind;

/// 注册表：加类型只加一行
pub fn identity_kinds() -> Vec<Box<dyn IdentityKind>> {
    vec![Box::new(NodeKind), Box::new(NoteKind)]
}

/// 每种 identity 类型实现它：按 tag 查自己，返回已序列化的 JSON 数组
#[async_trait]
pub trait IdentityKind: Send + Sync {
    fn name(&self) -> &'static str;
    async fn fetch_by_tag(
        &self,
        pool: &SqlitePool,
        tag_id: i64,
        page: Option<&Pagination>,
    ) -> Result<Value, ServiceError>;
}

// ============ 正向：tag -> 各类型 ============
#[derive(Debug, Deserialize, Default)]
pub struct IdentityQuery {
    pub tag_id: i64,
    /// 空 = 全部已注册类型
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(flatten)]
    pub page: Option<Pagination>,
}

#[derive(Debug, Deserialize)]
pub struct TagQuery {
    pub identity_id: i64,
    /// 空 = 全部已注册类型
    #[serde(flatten)]
    pub page: Option<Pagination>,
}
///===========全局的id，好像不用区分类型==========
/// 给某个标签增删一批身份（identity_id 全局唯一，不用带 type）
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateTagIdentities {
    pub tag_id: i64,
    #[serde(default)]
    pub remove_identity_ids: HashSet<i64>,
    #[serde(default)]
    pub add_identity_ids: HashSet<i64>,
}

/// 给某个身份增删一批标签（identity_id 全局唯一，不用带 type）
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateIdentityTags {
    pub identity_id: i64,
    #[serde(default)]
    pub remove_tag_ids: HashSet<i64>,
    #[serde(default)]
    pub add_tag_ids: HashSet<i64>,
}
pub struct IdentityTagService;

impl IdentityTagService {
    ///==========更新tag 所属的identity==============
    pub async fn update_for_tag(
        pool: &SqlitePool,
        q: &UpdateTagIdentities,
    ) -> Result<(), ServiceError> {
        let mut tx = pool.begin().await.map_err(ServiceError::Db)?;
        if !q.remove_identity_ids.is_empty() {
            let mut qb = sqlx::QueryBuilder::new("DELETE FROM identity_tag WHERE tag_id = ");
            qb.push_bind(q.tag_id);
            qb.push(" AND identity_id IN (");
            let mut seq = qb.separated(", ");
            for id in &q.remove_identity_ids {
                seq.push_bind(*id);
            }
            qb.push(")");
            qb.build()
                .execute(&mut *tx)
                .await
                .map_err(ServiceError::Db)?;
        }

        //添加
        if !q.add_identity_ids.is_empty() {
            let mut qb = sqlx::QueryBuilder::new(
                "INSERT OR IGNORE INTO identity_tag (tag_id, identity_id) ",
            );
            qb.push_values(&q.add_identity_ids, |mut b, identity_id| {
                b.push_bind(q.tag_id).push_bind(*identity_id);
            });
            qb.build()
                .execute(&mut *tx)
                .await
                .map_err(ServiceError::Db)?;
        }
        tx.commit().await.map_err(ServiceError::Db)?;
        Ok(())
    }
    ///==========更新identity 所属的tag============
    pub async fn update_for_identity(
        pool: &SqlitePool,
        q: &UpdateIdentityTags,
    ) -> Result<(), ServiceError> {
        let mut tx = pool.begin().await.map_err(ServiceError::Db)?;

        // 删除：identity_id + tag_id 都确定，一条 SQL 批量删
        if !q.remove_tag_ids.is_empty() {
            let mut qb = sqlx::QueryBuilder::new("DELETE FROM identity_tag WHERE identity_id = ");
            qb.push_bind(q.identity_id);
            qb.push(" AND tag_id IN (");
            let mut sep = qb.separated(", ");
            for id in &q.remove_tag_ids {
                sep.push_bind(*id);
            }
            qb.push(")");
            qb.build()
                .execute(&mut *tx)
                .await
                .map_err(ServiceError::Db)?;
        }

        // 添加：批量 INSERT OR IGNORE，主键去重保证幂等
        if !q.add_tag_ids.is_empty() {
            let mut qb = sqlx::QueryBuilder::new(
                "INSERT OR IGNORE INTO identity_tag (identity_id, tag_id) ",
            );
            qb.push_values(&q.add_tag_ids, |mut b, tag_id| {
                b.push_bind(q.identity_id).push_bind(*tag_id);
            });
            qb.build()
                .execute(&mut *tx)
                .await
                .map_err(ServiceError::Db)?;
        }

        tx.commit().await.map_err(ServiceError::Db)?;
        Ok(())
    }

    /// 按标签反查，返回 { "node": [...], "note": [...] }
    pub async fn identities_of_tag(
        pool: &SqlitePool,
        q: &IdentityQuery,
    ) -> Result<HashMap<String, Value>, ServiceError> {
        let kinds = identity_kinds();

        // 选出要查的类型；未知类型直接报错
        let targets: Vec<&dyn IdentityKind> = if q.types.is_empty() {
            kinds.iter().map(|k| k.as_ref()).collect()
        } else {
            q.types
                .iter()
                .map(|t| {
                    kinds
                        .iter()
                        .find(|k| k.name() == t.as_str())
                        .map(|k| k.as_ref())
                        .ok_or_else(|| ServiceError::External(format!("未知类型: {t}")))
                })
                .collect::<Result<Vec<_>, _>>()?
        };

        let mut out = HashMap::new();
        for k in targets {
            let json = k.fetch_by_tag(pool, q.tag_id, q.page.as_ref()).await?;
            out.insert(k.name().to_string(), json);
        }
        Ok(out)
    }

    // ============ 反向：identity -> tags（统一逻辑，不需要 trait） ============
    /// 查某个身份的所有标签。identity_id 全局唯一，不关心它是 node 还是 note。
    pub async fn tags_of_identity(
        pool: &SqlitePool,
        q: &TagQuery,
    ) -> Result<Vec<Tag>, ServiceError> {
        let mut qb = sqlx::QueryBuilder::new(
            "SELECT t.id, t.name FROM tag t
             INNER JOIN identity_tag it ON it.tag_id = t.id
             WHERE it.identity_id = ",
        );
        qb.push_bind(q.identity_id);
        utils_build::push_pagination(&mut qb, q.page.as_ref(), &["t.name", "t.id"]);
        qb.build_query_as::<Tag>()
            .fetch_all(pool)
            .await
            .map_err(ServiceError::Db)
    }
}
