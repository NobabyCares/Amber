use super::service_error::ServiceError;
use super::utils_build;
use super::utils_build::Pagination;

use crate::model::note::Note;

use serde::Deserialize;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

/// 笔记查询结构
#[derive(Debug, Deserialize)]
pub struct NoteQuery {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub author: Option<String>,
    pub path: Option<String>,
    pub create_time: Option<String>,
    pub update_time: Option<String>,
    #[serde(flatten)]
    pub page: Option<Pagination>,
}

impl NoteQuery {
    const INIT_SQL: &str = "SELECT * FROM note WHERE 1=1";
    const ALLOWED_ORDER_BY: &[&str] = &["id", "name", "create_time", "update_time"];

    pub fn build_query(&self) -> QueryBuilder<'_, Sqlite> {
        let mut qb = QueryBuilder::new(Self::INIT_SQL);
        if let Some(id) = self.id {
            qb.push(" AND id = ").push_bind(id);
        }

        if let Some(name) = &self.name {
            qb.push(" AND name LIKE ").push_bind(format!("%{}%", name));
        }
        if let Some(path) = &self.path {
            qb.push(" AND path LIKE ").push_bind(format!("%{}%", path));
        }
        if let Some(author) = &self.author {
            qb.push(" AND author LIKE ")
                .push_bind(format!("%{}%", author));
        }
        if let Some(create_time) = &self.create_time {
            qb.push(" AND create_time LIKE ")
                .push_bind(format!("%{}%", create_time));
        }
        if let Some(update_time) = &self.update_time {
            qb.push(" AND update_time LIKE ")
                .push_bind(format!("%{}%", update_time));
        }
        utils_build::push_pagination(&mut qb, self.page.as_ref(), Self::ALLOWED_ORDER_BY);
        qb
    }
}

#[derive(Debug, Deserialize)]
pub struct InsertNoteQuery {
    pub name: String,
    pub path: String,
    pub author: String,
}

pub struct NoteService;

impl NoteService {
    pub async fn search_notes(pool: &SqlitePool, q: &NoteQuery) -> Result<Vec<Note>, ServiceError> {
        let mut qb = q.build_query();
        let note = qb.build_query_as::<Note>().fetch_all(pool).await?;
        Ok(note)
    }

    /// 插入或更新一条 note。
    ///
    /// 改造后 `note.id` 是 `identity.id` 的外键，不再自增：
    ///   1. 先按 path 查是否已存在（path 有 UNIQUE 索引）
    ///   2. 命中 -> 只 UPDATE，不碰 identity，避免产生孤儿 identity 行
    ///   3. 未命中 -> 先 INSERT identity 拿全局 id，再用该 id INSERT note
    pub async fn insert(pool: &SqlitePool, q: &InsertNoteQuery) -> Result<i64, ServiceError> {
        let note = Note::new(q.name.clone(), q.path.clone(), q.author.clone());

        // 1. 按 path 查已存在的 note.id
        let existing: Option<i64> = sqlx::query_scalar("SELECT id FROM note WHERE path = ?")
            .bind(&note.path)
            .fetch_optional(pool)
            .await
            .map_err(ServiceError::Db)?;

        // 2a. 命中：只更新字段，identity 不动（不会产生孤儿）
        //     注意 WHERE id = ? 必须带，否则会更新全表
        //     path 是查询键，不在 SET 里重复设置
        //     create_time 默认保留首次创建时间；如需刷新，把它加进 SET
        if let Some(id) = existing {
            sqlx::query(
                r#"UPDATE note SET
                    name        = ?,
                    author      = ?,
                    update_time = ?
                WHERE id = ?"#,
            )
            .bind(&note.name)
            .bind(&note.author)
            .bind(&note.update_time)
            .bind(id)
            .execute(pool)
            .await
            .map_err(ServiceError::Db)?;
            return Ok(id);
        }

        // 2b. 未命中：先向 identity 要全局 id，再插 note
        let identity_id: i64 =
            sqlx::query_scalar("INSERT INTO identity (type) VALUES ('note') RETURNING id")
                .fetch_one(pool)
                .await
                .map_err(ServiceError::Db)?;

        sqlx::query(
            r#"INSERT INTO note (
                id, name, author, path, create_time, update_time
            ) VALUES (?, ?, ?, ?, ?, ?)"#,
        )
        .bind(identity_id)
        .bind(&note.name)
        .bind(&note.author)
        .bind(&note.path)
        .bind(&note.create_time)
        .bind(&note.update_time)
        .execute(pool)
        .await
        .map_err(ServiceError::Db)?;

        Ok(identity_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::str::FromStr;

    async fn setup_pool() -> SqlitePool {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .expect("解析 sqlite uri 失败")
            .create_if_missing(true)
            .foreign_keys(true); // 真实库行为：外键开启
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .expect("链接内存 sqlite 失败");

        // 1. 类型字典
        sqlx::query(
            r#"CREATE TABLE identity_type (code TEXT PRIMARY KEY);
               INSERT INTO identity_type (code) VALUES ('node'), ('note');"#,
        )
        .execute(&pool)
        .await
        .expect("建 identity_type 失败");

        // 2. 共享身份表
        sqlx::query(
            r#"CREATE TABLE identity (
                id   INTEGER PRIMARY KEY AUTOINCREMENT,
                type TEXT    NOT NULL REFERENCES identity_type(code)
            );"#,
        )
        .execute(&pool)
        .await
        .expect("建 identity 失败");

        // 3. note（id 引用 identity，非自增）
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
        .expect("建 note 表失败");

        pool
    }

    async fn row_count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM note")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn identity_count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM identity")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    fn ins(name: &str, path: &str, author: &str) -> InsertNoteQuery {
        InsertNoteQuery {
            name: name.into(),
            path: path.into(),
            author: author.into(),
        }
    }

    // ===== insert =====

    #[tokio::test]
    async fn insert_note() {
        let pool = setup_pool().await;
        let id = NoteService::insert(&pool, &ins("笔记A", "/n/a.md", "作者A"))
            .await
            .unwrap();
        assert!(id > 0, "insert 应返回 identity 分配的 id");
        assert_eq!(row_count(&pool).await, 1);
        assert_eq!(identity_count(&pool).await, 1);
    }

    #[tokio::test]
    async fn insert_same_path_returns_same_id_without_orphan_identity() {
        let pool = setup_pool().await;

        let id1 = NoteService::insert(&pool, &ins("旧名", "/n/dup.md", "旧作者"))
            .await
            .unwrap();
        let id2 = NoteService::insert(&pool, &ins("新名", "/n/dup.md", "新作者"))
            .await
            .unwrap();

        assert_eq!(id1, id2, "同 path 应命中同一 id");
        assert_eq!(row_count(&pool).await, 1, "不应产生第二行 note");
        assert_eq!(
            identity_count(&pool).await,
            1,
            "命中原行时不应新增 identity（无孤儿）"
        );

        // 字段确被 UPDATE 覆盖
        let q = NoteQuery {
            id: Some(id1),
            name: None,
            author: None,
            path: None,
            create_time: None,
            update_time: None,
            page: None,
        };
        let found = NoteService::search_notes(&pool, &q).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "新名");
        assert_eq!(found[0].author, "新作者");
    }

    #[tokio::test]
    async fn insert_update_does_not_touch_other_rows() {
        let pool = setup_pool().await;
        let _a = NoteService::insert(&pool, &ins("A", "/n/a.md", "a"))
            .await
            .unwrap();
        let _b = NoteService::insert(&pool, &ins("B", "/n/b.md", "b"))
            .await
            .unwrap();

        // 再次插入 path=/n/a.md，只应改 A，不应改 B
        NoteService::insert(&pool, &ins("A2", "/n/a.md", "a2"))
            .await
            .unwrap();

        let all = NoteService::search_notes(
            &pool,
            &NoteQuery {
                id: None,
                name: None,
                author: None,
                path: None,
                create_time: None,
                update_time: None,
                page: None,
            },
        )
        .await
        .unwrap();
        let mut pairs: Vec<(String, String)> =
            all.into_iter().map(|n| (n.name, n.author)).collect();
        pairs.sort();
        assert_eq!(
            pairs,
            vec![
                ("A2".to_string(), "a2".to_string()),
                ("B".to_string(), "b".to_string()),
            ],
            "UPDATE 必须带 WHERE id，不能改到别的行"
        );
    }

    #[tokio::test]
    async fn insert_different_path_creates_new_rows() {
        let pool = setup_pool().await;
        let id1 = NoteService::insert(&pool, &ins("A", "/n/a.md", "a"))
            .await
            .unwrap();
        let id2 = NoteService::insert(&pool, &ins("B", "/n/b.md", "b"))
            .await
            .unwrap();

        assert_ne!(id1, id2);
        assert_eq!(row_count(&pool).await, 2);
        assert_eq!(identity_count(&pool).await, 2);
    }

    // ===== search =====

    #[tokio::test]
    async fn search_after_insert() {
        let pool = setup_pool().await;
        NoteService::insert(&pool, &ins("笔记A", "/n/a.md", "作者A"))
            .await
            .unwrap();

        let q = NoteQuery {
            id: None,
            name: Some("笔记".into()),
            author: None,
            path: None,
            create_time: None,
            update_time: None,
            page: None,
        };
        let found = NoteService::search_notes(&pool, &q).await.unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].name.contains("笔记A"));
    }

    #[tokio::test]
    async fn search_by_author_is_substring() {
        let pool = setup_pool().await;
        NoteService::insert(&pool, &ins("X", "/n/x.md", "张三"))
            .await
            .unwrap();
        NoteService::insert(&pool, &ins("Y", "/n/y.md", "李四"))
            .await
            .unwrap();

        let q = NoteQuery {
            id: None,
            name: None,
            author: Some("张".into()),
            path: None,
            create_time: None,
            update_time: None,
            page: None,
        };
        let found = NoteService::search_notes(&pool, &q).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "X");
    }
}
