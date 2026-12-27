// ============ Service ============
use super::service_error::ServiceError;
use super::store_house_service::StoreHouseService;
use super::utils_build;
use super::utils_build::Pagination;
use crate::model::{node::Node, store_house::StoreHouse};
use crate::utils::file::{path_is_valid, scan_file};

use serde::Deserialize;
use sqlx::{QueryBuilder, Sqlite, SqlitePool, Transaction};

#[derive(Debug, Deserialize)]
pub struct CreateNodeQuery {
    pub name: String,
    pub path: Vec<String>,
    pub file_type: Vec<String>,
    pub file_size: u64,
}
#[derive(Debug, serde::Serialize)]
pub struct ScanResult {
    pub scanned: usize,
    pub inserted: usize,
    pub skipped: usize,
}

/// 节点查询
#[derive(Debug, Deserialize)]
pub struct NodeQuery {
    pub id: Option<i64>,
    #[serde(flatten)]
    pub page: Option<Pagination>,
    pub name: Option<String>,
    pub path: Option<String>,
    pub file_type: Option<String>,
    pub store_house_id: Option<i64>,
    pub keyword: Option<String>,
    pub hidden: Option<bool>,
}
impl NodeQuery {
    const TABLE_NAME: &str = "node";
    const ALLOWED_ORDER_BY: &[&str] = &["id", "name", "create_time"];

    pub fn build_query(&self) -> QueryBuilder<'_, Sqlite> {
        let mut qb = QueryBuilder::new(format!("SELECT * FROM {} WHERE 1=1", Self::TABLE_NAME));

        if let Some(id) = self.id {
            qb.push(" AND id = ").push_bind(id);
        }

        if let Some(name) = &self.name {
            qb.push(" AND name LIKE ").push_bind(format!("%{}%", name));
        }
        if let Some(path) = &self.path {
            qb.push(" AND path LIKE ").push_bind(format!("%{}%", path));
        }
        if let Some(ft) = &self.file_type {
            qb.push(" AND file_type = ").push_bind(ft);
        }
        if let Some(sh) = self.store_house_id {
            qb.push(" AND store_house_id = ").push_bind(sh);
        }
        if let Some(hidden) = self.hidden {
            qb.push(" AND hidden = ").push_bind(hidden);
        }
        if let Some(kw) = &self.keyword {
            let p = format!("%{}%", kw);
            qb.push(" AND (name LIKE ")
                .push_bind(p.clone())
                .push(" OR path LIKE ")
                .push_bind(p)
                .push(")");
        }

        utils_build::push_pagination(&mut qb, self.page.as_ref(), Self::ALLOWED_ORDER_BY);
        qb
    }
}
pub struct NodeService;

impl NodeService {
    pub async fn search_nodes(pool: &SqlitePool, q: &NodeQuery) -> Result<Vec<Node>, ServiceError> {
        let mut qb = q.build_query();
        let nodes = qb.build_query_as::<Node>().fetch_all(pool).await?;
        Ok(nodes)
    }

    pub async fn scan_and_save(
        pool: &SqlitePool,
        input: &CreateNodeQuery,
    ) -> Result<ScanResult, ServiceError> {
        if input.file_type.is_empty() {
            return Err(ServiceError::Validation("必须添加文件类型".into()));
        }
        path_is_valid(&input.path).map_err(ServiceError::Validation)?;

        let mut all_nodes: Vec<Node> = Vec::new();
        for p in input.path.clone() {
            let ft = input.file_type.clone();
            let fs = input.file_size;
            let nodes = tokio::task::spawn_blocking(move || scan_file(&p, &ft, fs))
                .await
                .map_err(|e| ServiceError::External(format!("扫描任务失败: {}", e)))?
                .map_err(ServiceError::Validation)?;
            all_nodes.extend(nodes);
        }
        let scanned = all_nodes.len();

        let mut tx = pool.begin().await.map_err(ServiceError::Db)?;

        let mut store_house = StoreHouse::new(input.name.clone(), input.path.clone());
        let store_house_id = StoreHouseService::ensure_id_tx(&mut tx, &store_house).await?;
        store_house.id = store_house_id;

        let mut inserted = 0usize;
        let skipped = 0usize;
        for node in &all_nodes {
            Self::insert_tx(&mut tx, node, store_house_id).await?;
            inserted += 1;
        }

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM node WHERE store_house_id = ?")
            .bind(store_house_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(ServiceError::Db)?;
        sqlx::query("UPDATE store_house SET count = ? WHERE id = ?")
            .bind(count)
            .bind(store_house_id)
            .execute(&mut *tx)
            .await
            .map_err(ServiceError::Db)?;

        tx.commit().await.map_err(ServiceError::Db)?;

        Ok(ScanResult {
            scanned,
            inserted,
            skipped,
        })
    }

    /// 插入或更新一个 node。
    ///
    /// 改造后 `node.id` 不再是自增列，而是 `identity.id` 的外键。
    /// 因此不能直接 INSERT 然后靠 AUTOINCREMENT：
    ///   1. 先按 `path` 查是否已存在（path 有 UNIQUE 索引，成本可忽略）
    ///   2. 命中 -> 只 UPDATE，不碰 identity，避免产生孤儿 identity 行
    ///   3. 未命中 -> 先 INSERT identity 拿全局 id，再用该 id INSERT node
    async fn insert_tx(
        tx: &mut Transaction<'_, Sqlite>,
        node: &Node,
        store_house_id: i64,
    ) -> Result<i64, ServiceError> {
        // 1. 按 path 查已存在的 node.id
        let existing: Option<i64> = sqlx::query_scalar("SELECT id FROM node WHERE path = ?")
            .bind(&node.path)
            .fetch_optional(&mut **tx)
            .await
            .map_err(ServiceError::Db)?;

        // 2a. 命中：只更新字段，identity 不动（不会产生孤儿）
        if let Some(id) = existing {
            sqlx::query(
                r#"UPDATE node SET
                    store_house_id = ?,
                    hidden         = ?,
                    name           = ?,
                    hash           = ?,
                    file_type      = ?,
                    total_minute   = ?,
                    score          = ?,
                    description    = ?,
                    last_time      = ?
                WHERE id = ?"#,
            )
            .bind(Some(store_house_id))
            .bind(node.hidden)
            .bind(&node.name)
            .bind(&node.hash)
            .bind(&node.file_type)
            .bind(node.total_minute)
            .bind(node.score)
            .bind(&node.description)
            .bind(node.last_time)
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(ServiceError::Db)?;

            return Ok(id);
        }

        // 2b. 未命中：先向 identity 要全局 id，再插 node
        let identity_id: i64 =
            sqlx::query_scalar("INSERT INTO identity (type) VALUES ('node') RETURNING id")
                .fetch_one(&mut **tx)
                .await
                .map_err(ServiceError::Db)?;

        sqlx::query(
            r#"INSERT INTO node (
                id, store_house_id, hidden, name, hash, path, file_type,
                create_time, total_minute, score, description, last_time
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(identity_id)
        .bind(Some(store_house_id))
        .bind(node.hidden)
        .bind(&node.name)
        .bind(&node.hash)
        .bind(&node.path)
        .bind(&node.file_type)
        .bind(&node.create_time)
        .bind(node.total_minute)
        .bind(node.score)
        .bind(&node.description)
        .bind(node.last_time)
        .execute(&mut **tx)
        .await
        .map_err(ServiceError::Db)?;

        Ok(identity_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::node::Node;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::str::FromStr;

    // ===== 建表：按真实 schema 顺序 identity_type -> identity -> node =====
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

        // 3. node（id 引用 identity，非自增）
        sqlx::query(
            r#"CREATE TABLE node (
                id              INTEGER PRIMARY KEY REFERENCES identity(id) ON DELETE CASCADE,
                store_house_id  INTEGER NOT NULL DEFAULT 0,
                hidden          INTEGER NOT NULL DEFAULT 0,
                name            TEXT    NOT NULL,
                hash            TEXT    NOT NULL DEFAULT '',
                path            TEXT    NOT NULL UNIQUE,
                file_type       TEXT    NOT NULL DEFAULT '',
                create_time     TEXT    NOT NULL,
                total_minute    INTEGER NOT NULL DEFAULT 0,
                score           INTEGER NOT NULL DEFAULT 0,
                description     TEXT,
                last_time       TEXT
            );"#,
        )
        .execute(&pool)
        .await
        .expect("建 node 表失败");

        pool
    }

    async fn row_count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM node")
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

    pub fn new_node(name: String, hash: String, path: String, file_type: String) -> Node {
        Node::new(name, hash, path, file_type)
    }

    // ===== 辅助函数 =====

    async fn tx_row_count(tx: &mut Transaction<'_, Sqlite>) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM node")
            .fetch_one(&mut **tx)
            .await
            .unwrap()
    }

    fn base_query() -> NodeQuery {
        NodeQuery {
            id: None,
            page: None,
            name: None,
            path: None,
            file_type: None,
            store_house_id: None,
            keyword: None,
            hidden: None,
        }
    }

    async fn names(pool: &SqlitePool, q: &NodeQuery) -> Vec<String> {
        let mut v: Vec<String> = NodeService::search_nodes(pool, q)
            .await
            .unwrap()
            .into_iter()
            .map(|n| n.name)
            .collect();
        v.sort();
        v
    }

    async fn seed(pool: &SqlitePool) {
        let mut tx = pool.begin().await.unwrap();
        let rows: [(&str, &str, &str, i64); 3] = [
            ("alpha", "/x/a.txt", "txt", 1),
            ("beta", "/y/b.rs", "rs", 2),
            ("alphabet", "/z/c.txt", "txt", 1),
        ];
        for (name, path, ft, shid) in rows {
            let n = new_node(name.into(), "h".into(), path.into(), ft.into());
            NodeService::insert_tx(&mut tx, &n, shid).await.unwrap();
        }
        tx.commit().await.unwrap();
    }

    // ===== insert_tx =====

    #[tokio::test]
    async fn insert_node() {
        let pool = setup_pool().await;
        let mut tx = pool.begin().await.unwrap();

        let q = new_node(
            "名字a".to_string(),
            "哈希 A".to_string(),
            "路径 A".to_string(),
            "类型 A".to_string(),
        );
        let id = NodeService::insert_tx(&mut tx, &q, 0).await.unwrap();
        tx.commit().await.unwrap();

        assert_eq!(id, 1, "首个 identity id 应为 1");
        assert_eq!(row_count(&pool).await, 1);
        assert_eq!(identity_count(&pool).await, 1, "identity 应有且仅有 1 行");
    }

    #[tokio::test]
    async fn insert_tx_same_path_returns_same_id_without_orphan_identity() {
        let pool = setup_pool().await;
        let mut tx = pool.begin().await.unwrap();

        let a = new_node("甲".into(), "h1".into(), "/dup/x".into(), "txt".into());
        let id1 = NodeService::insert_tx(&mut tx, &a, 0).await.unwrap();

        let b = new_node("乙".into(), "h2".into(), "/dup/x".into(), "txt".into());
        let id2 = NodeService::insert_tx(&mut tx, &b, 0).await.unwrap();

        let cnt = tx_row_count(&mut tx).await;
        let icnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM identity")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();

        assert_eq!(id1, id2, "同 path 应命中同一行、返回同一 id");
        assert_eq!(cnt, 1, "UPDATE 路径不应产生第二行 node");
        assert_eq!(icnt, 1, "命中原行时不应新增 identity（无孤儿）");
        assert_eq!(row_count(&pool).await, 1);
        assert_eq!(identity_count(&pool).await, 1);
    }

    #[tokio::test]
    async fn insert_tx_same_path_updates_fields() {
        let pool = setup_pool().await;

        let id1 = {
            let mut tx = pool.begin().await.unwrap();
            let old = new_node("旧名".into(), "h1".into(), "/up/x".into(), "txt".into());
            let id = NodeService::insert_tx(&mut tx, &old, 10).await.unwrap();
            tx.commit().await.unwrap();
            id
        };

        let id2 = {
            let mut tx = pool.begin().await.unwrap();
            let new = new_node("新名".into(), "h2".into(), "/up/x".into(), "rs".into());
            let id = NodeService::insert_tx(&mut tx, &new, 20).await.unwrap();
            tx.commit().await.unwrap();
            id
        };

        assert_eq!(id1, id2, "跨事务同 path 仍应命中同一 id");
        assert_eq!(row_count(&pool).await, 1, "覆盖不应新增行");
        assert_eq!(identity_count(&pool).await, 1, "覆盖不应新增 identity");

        let mut q20 = base_query();
        q20.store_house_id = Some(20);
        assert_eq!(names(&pool, &q20).await, vec!["新名".to_string()]);

        let mut q10 = base_query();
        q10.store_house_id = Some(10);
        assert_eq!(
            names(&pool, &q10).await,
            Vec::<String>::new(),
            "旧 store_house_id 应已被覆盖"
        );
    }

    #[tokio::test]
    async fn insert_tx_different_path_creates_new_rows() {
        let pool = setup_pool().await;
        let mut tx = pool.begin().await.unwrap();

        let a = new_node("A".into(), "h".into(), "/p/a".into(), "txt".into());
        let b = new_node("B".into(), "h".into(), "/p/b".into(), "txt".into());
        let id1 = NodeService::insert_tx(&mut tx, &a, 0).await.unwrap();
        let id2 = NodeService::insert_tx(&mut tx, &b, 0).await.unwrap();

        let cnt = tx_row_count(&mut tx).await;
        tx.commit().await.unwrap();

        assert_ne!(id1, id2, "不同 path 应是两行不同 id");
        assert_eq!(cnt, 2);
        assert_eq!(row_count(&pool).await, 2);
        assert_eq!(
            identity_count(&pool).await,
            2,
            "两条 node 对应两条 identity"
        );
    }

    #[tokio::test]
    async fn insert_tx_rolls_back_without_commit() {
        let pool = setup_pool().await;

        {
            let mut tx = pool.begin().await.unwrap();
            let a = new_node("临时".into(), "h".into(), "/rb/x".into(), "txt".into());
            let _ = NodeService::insert_tx(&mut tx, &a, 0).await.unwrap();
        }

        assert_eq!(row_count(&pool).await, 0, "未提交应回滚 node");
        assert_eq!(identity_count(&pool).await, 0, "未提交应回滚 identity");
    }

    // ===== search_nodes =====

    #[tokio::test]
    async fn search_by_name_is_substring() {
        let pool = setup_pool().await;
        seed(&pool).await;

        let mut q = base_query();
        q.name = Some("alph".into());
        assert_eq!(
            names(&pool, &q).await,
            vec!["alpha".to_string(), "alphabet".to_string()]
        );
    }

    #[tokio::test]
    async fn search_by_store_house_id() {
        let pool = setup_pool().await;
        seed(&pool).await;

        let mut q = base_query();
        q.store_house_id = Some(2);
        assert_eq!(names(&pool, &q).await, vec!["beta".to_string()]);
    }

    #[tokio::test]
    async fn search_by_file_type_is_exact() {
        let pool = setup_pool().await;
        seed(&pool).await;

        let mut q = base_query();
        q.file_type = Some("txt".into());
        assert_eq!(
            names(&pool, &q).await,
            vec!["alpha".to_string(), "alphabet".to_string()]
        );
    }

    #[tokio::test]
    async fn search_keyword_matches_name_or_path() {
        let pool = setup_pool().await;
        seed(&pool).await;

        let mut q = base_query();
        q.keyword = Some("b.rs".into());
        assert_eq!(names(&pool, &q).await, vec!["beta".to_string()]);
    }

    #[tokio::test]
    async fn search_by_hidden_true_returns_none() {
        let pool = setup_pool().await;
        seed(&pool).await;

        let mut q = base_query();
        q.hidden = Some(true);
        assert_eq!(names(&pool, &q).await, Vec::<String>::new());
    }

    #[tokio::test]
    async fn search_filters_are_combined_with_and() {
        let pool = setup_pool().await;
        seed(&pool).await;

        let mut q = base_query();
        q.name = Some("alph".into());
        q.store_house_id = Some(2);
        assert_eq!(names(&pool, &q).await, Vec::<String>::new());

        q.store_house_id = Some(1);
        assert_eq!(
            names(&pool, &q).await,
            vec!["alpha".to_string(), "alphabet".to_string()]
        );
    }

    // ===== scan_and_save 入参校验 =====

    #[tokio::test]
    async fn scan_rejects_empty_file_type() {
        let pool = setup_pool().await;
        let q = CreateNodeQuery {
            name: "仓库X".into(),
            path: vec!["/nonexistent".into()],
            file_type: vec![],
            file_size: 0,
        };
        let err = NodeService::scan_and_save(&pool, &q).await.unwrap_err();
        match err {
            ServiceError::Validation(_) => {}
            other => panic!("期望 Validation 错误，实际: {:?}", other),
        }
    }
}
