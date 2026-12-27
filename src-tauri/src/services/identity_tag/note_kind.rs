use super::super::utils_build;
use super::{IdentityKind, Pagination, ServiceError};
use crate::model::note::Note;

use async_trait::async_trait;
use serde_json::Value;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

pub struct NoteKind;

#[async_trait]
impl IdentityKind for NoteKind {
    fn name(&self) -> &'static str {
        "note"
    }

    async fn fetch_by_tag(
        &self,
        pool: &SqlitePool,
        tag_id: i64,
        page: Option<&Pagination>,
    ) -> Result<Value, ServiceError> {
        let mut qb = QueryBuilder::<'_, Sqlite>::new(
            "SELECT nt.* FROM identity_tag it
             INNER JOIN note nt ON nt.id = it.identity_id
             WHERE it.tag_id = ",
        );
        qb.push_bind(tag_id);
        utils_build::push_pagination(&mut qb, page, &["nt.id", "nt.name", "nt.author"]);

        let rows = qb
            .build_query_as::<Note>()
            .fetch_all(pool)
            .await
            .map_err(ServiceError::Db)?;

        serde_json::to_value(rows).map_err(|e| ServiceError::External(e.to_string()))
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::services::utils_build::Pagination; // 按你实际 Pagination 路径改
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::str::FromStr;

    async fn setup_pool() -> SqlitePool {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .expect("解析 sqlite uri 失败")
            .create_if_missing(true)
            .foreign_keys(true); // 开外键，和真实库一致
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("连接内存 sqlite 失败");

        // 1. 类型字典（必须最先）
        sqlx::query(
            r#"CREATE TABLE identity_type (code TEXT PRIMARY KEY);
               INSERT INTO identity_type (code) VALUES ('node'), ('note');"#,
        )
        .execute(&pool)
        .await
        .expect("建 identity_type 失败");

        // 2. 共享身份表（依赖 identity_type）
        sqlx::query(
            r#"CREATE TABLE identity (
                id   INTEGER PRIMARY KEY AUTOINCREMENT,
                type TEXT    NOT NULL REFERENCES identity_type(code)
            );"#,
        )
        .execute(&pool)
        .await
        .expect("建 identity 失败");

        // 3. tag（identity_tag 依赖它）
        sqlx::query(
            r#"CREATE TABLE tag (
                id   INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT    NOT NULL UNIQUE
            );"#,
        )
        .execute(&pool)
        .await
        .expect("建 tag 失败");

        // 4. note（依赖 identity）
        sqlx::query(
            r#"CREATE TABLE note (
                id          INTEGER PRIMARY KEY REFERENCES identity(id) ON DELETE CASCADE,
                name        TEXT    NOT NULL,
                author      TEXT    NOT NULL,
                path        TEXT    NOT NULL UNIQUE,
                create_time TEXT    NOT NULL,
                update_time TEXT    NOT NULL
            );"#,
        )
        .execute(&pool)
        .await
        .expect("建 note 失败");

        // 5. identity_tag（依赖 identity + tag）
        sqlx::query(
            r#"CREATE TABLE identity_tag (
                identity_id INTEGER NOT NULL,
                tag_id      INTEGER NOT NULL,
                PRIMARY KEY (identity_id, tag_id),
                FOREIGN KEY (identity_id) REFERENCES identity(id) ON DELETE CASCADE,
                FOREIGN KEY (tag_id)      REFERENCES tag(id)      ON DELETE CASCADE
            );"#,
        )
        .execute(&pool)
        .await
        .expect("建 identity_tag 失败");

        pool
    }

    // ---------- 造数 helper ----------

    /// 新建一个 note 类型的 identity，返回 identity.id
    async fn new_note(pool: &SqlitePool, name: &str, author: &str) -> i64 {
        let iid: i64 =
            sqlx::query_scalar("INSERT INTO identity (type) VALUES ('note') RETURNING id")
                .fetch_one(pool)
                .await
                .unwrap();

        sqlx::query(
            "INSERT INTO note (id, name, author, path, create_time, update_time)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(iid)
        .bind(name)
        .bind(author)
        .bind(format!("/note/{}.md", name))
        .bind("2026-01-01T00:00:00Z")
        .bind("2026-01-01T00:00:00Z")
        .execute(pool)
        .await
        .unwrap();

        iid
    }

    /// 只建 identity 行、不建 note 行，用来模拟"node 类型实体"
    async fn new_bare_identity(pool: &SqlitePool, ty: &str) -> i64 {
        sqlx::query_scalar("INSERT INTO identity (type) VALUES (?) RETURNING id")
            .bind(ty)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn new_tag(pool: &SqlitePool, name: &str) -> i64 {
        sqlx::query_scalar("INSERT INTO tag (name) VALUES (?) RETURNING id")
            .bind(name)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn link(pool: &SqlitePool, identity_id: i64, tag_id: i64) {
        sqlx::query("INSERT INTO identity_tag (identity_id, tag_id) VALUES (?, ?)")
            .bind(identity_id)
            .bind(tag_id)
            .execute(pool)
            .await
            .unwrap();
    }

    fn arr(v: &serde_json::Value) -> &Vec<serde_json::Value> {
        v.as_array().expect("fetch_by_tag 应返回 JSON 数组")
    }
    // ---------- 测试 ----------

    /// 1. 命中：tag 下有一个 note，返回数组含该 note 且字段正确
    #[tokio::test]
    async fn fetch_by_tag_returns_linked_note() {
        let pool = setup_pool().await;
        let tag = new_tag(&pool, "rust").await;
        let note_id = new_note(&pool, "学习笔记", "张三").await;
        link(&pool, note_id, tag).await;

        let v = NoteKind
            .fetch_by_tag(&pool, tag, None)
            .await
            .expect("查询失败");
        let items = arr(&v);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], note_id);
        assert_eq!(items[0]["name"], "学习笔记");
        assert_eq!(items[0]["author"], "张三");
        assert!(items[0]["path"].is_string());
    }
    /// 2. 类型过滤：同一 tag 下挂了 note 和一个非 note 的 identity，只返回 note
    #[tokio::test]
    async fn fetch_by_tag_only_returns_note_type() {
        let pool = setup_pool().await;
        let tag = new_tag(&pool, "混合").await;
        let note_id = new_note(&pool, "笔记", "作者").await;
        let node_like = new_bare_identity(&pool, "node").await; // identity 是 node，但无 note 行
        link(&pool, note_id, tag).await;
        link(&pool, node_like, tag).await;

        let v = NoteKind.fetch_by_tag(&pool, tag, None).await.unwrap();
        let items = arr(&v);
        assert_eq!(
            items.len(),
            1,
            "node 类型的 identity 不应出现在 note 结果里"
        );
        assert_eq!(items[0]["id"], note_id);
    }

    /// 3. 无关联：tag 存在但没有 note 关联，返回空数组（不是 null）
    #[tokio::test]
    async fn fetch_by_tag_empty_returns_empty_array() {
        let pool = setup_pool().await;
        let tag = new_tag(&pool, "空标签").await;

        let v = NoteKind.fetch_by_tag(&pool, tag, None).await.unwrap();
        assert!(v.is_array(), "必须返回数组，不能是 null");
        assert!(arr(&v).is_empty());
    }

    /// 4. 多 note：全部返回，顺序由 ORDER BY nt.id 决定（升序）
    #[tokio::test]
    async fn fetch_by_tag_returns_all_in_order() {
        let pool = setup_pool().await;
        let tag = new_tag(&pool, "多").await;
        let a = new_note(&pool, "A", "a").await;
        let b = new_note(&pool, "B", "b").await;
        let c = new_note(&pool, "C", "c").await;
        link(&pool, a, tag).await;
        link(&pool, b, tag).await;
        link(&pool, c, tag).await;

        let v = NoteKind.fetch_by_tag(&pool, tag, None).await.unwrap();
        let ids: Vec<i64> = arr(&v).iter().map(|x| x["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, vec![a, b, c], "应按 nt.id 升序");
    }

    /// 5. 分页：3 条 note，page_size=2，page=1 只返回 2 条
    ///    依赖 Pagination 的字段名，按你实际定义改构造方式
    #[tokio::test]
    async fn fetch_by_tag_respects_pagination() {
        let pool = setup_pool().await;
        let tag = new_tag(&pool, "分页").await;
        for i in 0..3 {
            let id = new_note(&pool, &format!("N{i}"), "a").await;
            link(&pool, id, tag).await;
        }

        let page = Pagination {
            limit: Some(2),
            offset: Some(1),
            order_by: None,
        };

        let v = NoteKind
            .fetch_by_tag(&pool, tag, Some(&page))
            .await
            .unwrap();
        assert_eq!(arr(&v).len(), 2, "page_size=2 应只返回 2 条");
    }
}
