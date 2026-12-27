use super::service_error::ServiceError;
use super::utils_build;
use super::utils_build::Pagination;

use crate::model::tag::Tag;

use serde::Deserialize;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

/// Tag 查询
#[derive(Debug, Deserialize)]
pub struct TagQuery {
    pub id: Option<i64>,
    #[serde(flatten)]
    pub page: Option<Pagination>,
    pub name: Option<String>,
}

impl TagQuery {
    const INIT_SQL: &str = "SELECT * FROM tag WHERE 1=1";
    const ALLOWED_ORDER_BY: &[&str] = &["id", "name"];
    pub fn build_query(&self) -> QueryBuilder<'_, Sqlite> {
        let mut qb = QueryBuilder::new(Self::INIT_SQL);
        if let Some(id) = self.id {
            qb.push(" AND id = ").push_bind(id);
        }
        if let Some(name) = &self.name {
            qb.push(" AND name LIKE").push_bind(format!("%{}%", name));
        }

        let page = self.page.as_ref();
        utils_build::push_pagination(&mut qb, page, Self::ALLOWED_ORDER_BY);
        qb
    }
}

pub struct TagService;

impl TagService {
    pub async fn insert(pool: &SqlitePool, tag: &Tag) -> Result<i64, ServiceError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO tag (name) VALUES (?)
         ON CONFLICT(name) DO UPDATE SET name = excluded.name
         RETURNING id",
        )
        .bind(&tag.name)
        .fetch_one(pool)
        .await
        .map_err(ServiceError::Db)?;
        Ok(id)
    }

    pub async fn search_tags(pool: &SqlitePool, q: &TagQuery) -> Result<Vec<Tag>, ServiceError> {
        let mut qb = q.build_query();

        let tags = qb
            .build_query_as::<Tag>()
            .fetch_all(pool)
            .await
            .map_err(ServiceError::Db)?;

        Ok(tags)
    }
}

// ============================================================================
// 单元测试（cargo test 即可跑，无需启动 Tauri 窗口）
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tag::Tag;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::str::FromStr;

    /// 建一个“每个测试各自独立”的内存库。两个关键点，正是前几轮反复确认的前提：
    ///
    /// 1) `max_connections(1)`：`sqlite::memory:` 下，连接池的**每条连接都是一个
    ///    全新的独立空库**。不锁成单连接的话，A 连接插进去的数据 B 连接根本看不见，
    ///    测试会随机失败。单连接后所有查询共用同一个内存库。
    ///
    /// 2) `tags.name` 必须 `UNIQUE`：`insert()` 用的是 `ON CONFLICT(name)`，
    ///    没有这个唯一约束，upsert 分支要么直接报错、要么根本不去重。
    ///    测试里把这张表按最终 DDL 显式建出来，等于顺带验证了“UNIQUE 前提没被漏掉”。
    async fn setup_pool() -> SqlitePool {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .expect("解析 sqlite uri 失败")
            .create_if_missing(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("连接内存 sqlite 失败");

        sqlx::query(
            r#"CREATE TABLE tag (
                   id   INTEGER PRIMARY KEY AUTOINCREMENT,
                   name TEXT NOT NULL UNIQUE
               )"#,
        )
        .execute(&pool)
        .await
        .expect("建 tag 表失败");
        pool
    }

    fn tag(name: &str) -> Tag {
        // insert 里不读 id（表用 AUTOINCREMENT），这里给 0 占位。
        // 如果你的 model::tag::Tag 除了 id/name 还有其它必填字段，按实际补全即可。
        Tag {
            id: 0,
            name: name.to_string(),
        }
    }

    async fn row_count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM tag")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    fn names_of(v: &[Tag]) -> Vec<&str> {
        v.iter().map(|t| t.name.as_str()).collect()
    }

    // ---------------- insert：幂等 upsert ----------------

    #[tokio::test]
    async fn insert_returns_new_id() {
        let pool = setup_pool().await;
        let id = TagService::insert(&pool, &tag("rust")).await.unwrap();
        assert_eq!(id, 1, "首条自增 id 应为 1");
        assert_eq!(row_count(&pool).await, 1);
    }

    #[tokio::test]
    async fn insert_is_idempotent_on_same_name() {
        let pool = setup_pool().await;
        let id1 = TagService::insert(&pool, &tag("rust")).await.unwrap();
        let id2 = TagService::insert(&pool, &tag("rust")).await.unwrap();
        // 重名走 ON CONFLICT 复用，返回同一个 id，且不会新增行
        assert_eq!(id1, id2, "重名应复用同一 id");
        assert_eq!(row_count(&pool).await, 1, "重名不应插入第二条");
    }

    #[tokio::test]
    async fn insert_distinct_names_get_distinct_ids() {
        let pool = setup_pool().await;
        let a = TagService::insert(&pool, &tag("rust")).await.unwrap();
        let b = TagService::insert(&pool, &tag("go")).await.unwrap();
        assert_ne!(a, b);
        assert_eq!(row_count(&pool).await, 2);
    }

    // ---------------- search：过滤 / 分页 / 排序 / 安全 ----------------

    #[tokio::test]
    async fn search_name_like_is_substring() {
        let pool = setup_pool().await;
        for n in ["rust", "rustlang", "golang"] {
            TagService::insert(&pool, &tag(n)).await.unwrap();
        }
        let q = TagQuery {
            id: None,
            page: None,
            name: Some("rust".into()),
        };
        let hits = TagService::search_tags(&pool, &q).await.unwrap();
        // LIKE '%rust%' 命中 rust / rustlang，不含 golang；默认按 id 升序
        assert_eq!(names_of(&hits), vec!["rust", "rustlang"]);
    }

    #[tokio::test]
    async fn search_filter_by_id() {
        let pool = setup_pool().await;
        let keep = TagService::insert(&pool, &tag("keep")).await.unwrap();
        TagService::insert(&pool, &tag("drop")).await.unwrap();
        let q = TagQuery {
            id: Some(keep),
            page: None,
            name: None,
        };
        let hits = TagService::search_tags(&pool, &q).await.unwrap();
        assert_eq!(names_of(&hits), vec!["keep"]);
    }

    #[tokio::test]
    async fn search_pagination_limit_offset() {
        let pool = setup_pool().await;
        for i in 1..=5 {
            TagService::insert(&pool, &tag(&format!("t{i}")))
                .await
                .unwrap();
        }
        let p1 = TagQuery {
            id: None,
            page: Some(Pagination {
                limit: Some(2),
                offset: Some(0),
                order_by: None,
            }),
            name: None,
        };
        let v1 = TagService::search_tags(&pool, &p1).await.unwrap();
        assert_eq!(names_of(&v1), vec!["t1", "t2"], "第一页");

        let p2 = TagQuery {
            id: None,
            page: Some(Pagination {
                limit: Some(2),
                offset: Some(2),
                order_by: None,
            }),
            name: None,
        };
        let v2 = TagService::search_tags(&pool, &p2).await.unwrap();
        assert_eq!(names_of(&v2), vec!["t3", "t4"], "第二页");
    }

    #[tokio::test]
    async fn search_order_by_desc() {
        let pool = setup_pool().await;
        for n in ["b", "a", "c"] {
            TagService::insert(&pool, &tag(n)).await.unwrap();
        }
        let q = TagQuery {
            id: None,
            page: Some(Pagination {
                limit: None,
                offset: None,
                order_by: Some("-name".into()),
            }),
            name: None,
        };
        let v = TagService::search_tags(&pool, &q).await.unwrap();
        assert_eq!(names_of(&v), vec!["c", "b", "a"], "- 前缀应倒序");
    }

    #[tokio::test]
    async fn order_by_whitelist_blocks_injection() {
        let pool = setup_pool().await;
        TagService::insert(&pool, &tag("x")).await.unwrap();
        // 非法列名 / 注入串被 ALLOWED_ORDER_BY 白名单挡下，回退默认列，不报错也不炸库
        let q = TagQuery {
            id: None,
            page: Some(Pagination {
                limit: None,
                offset: None,
                order_by: Some("evil; DROP TABLE tag;".into()),
            }),
            name: None,
        };
        let v = TagService::search_tags(&pool, &q).await.unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(row_count(&pool).await, 1, "表应仍在，未被注入破坏");
    }

    #[tokio::test]
    async fn empty_when_no_match() {
        let pool = setup_pool().await;
        TagService::insert(&pool, &tag("rust")).await.unwrap();
        let q = TagQuery {
            id: None,
            page: None,
            name: Some("zzz".into()),
        };
        let v = TagService::search_tags(&pool, &q).await.unwrap();
        assert!(v.is_empty());
    }

    // ---------------- flatten 反序列化（验证上一轮的平铺分页决策）----------------

    #[test]
    fn query_deserializes_flat_pagination() {
        // 前端平铺传参 {"limit":2,"name":"ru"}：limit 应被 flatten 进 page
        let q: TagQuery = serde_json::from_str(r#"{"limit":2,"name":"ru"}"#).unwrap();
        assert_eq!(q.name.as_deref(), Some("ru"));
        let page = q.page.expect("flatten 后 page 应有值");
        assert_eq!(page.limit, Some(2));
    }
}
