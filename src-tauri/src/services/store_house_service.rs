use super::service_error::ServiceError;
use super::utils_build;
use super::utils_build::Pagination;

use crate::model::store_house::StoreHouse;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::{QueryBuilder, Sqlite, SqlitePool, Transaction}; // 加 Transaction
/// StoreHouse 查询
#[derive(Debug, Deserialize)]
pub struct StoreHouseQuery {
    pub id: Option<i64>,
    #[serde(flatten)]
    pub page: Option<Pagination>,
    pub name: Option<String>,
}

impl StoreHouseQuery {
    // 【修复点1：原来 FROM tags 是复制粘贴漏改，这里应为 store_house；常量名 SELETC 拼错已改为 SELECT_SQL】
    const INIT_SQL: &str = "SELECT * FROM store_house WHERE 1=1";
    // 这里及下方 INSERT 的列名都要同步改成 create_time。
    const ALLOWED_ORDER_BY: &[&str] = &["id", "name", "count", "create_time"];

    pub fn build_query(&self) -> QueryBuilder<'_, Sqlite> {
        let mut qb = QueryBuilder::new(Self::INIT_SQL);
        // 2. StoreHouseInput 业务条件
        if let Some(id) = self.id {
            qb.push(" AND id = ").push_bind(id);
        }

        if let Some(name) = &self.name {
            qb.push(" AND name LIKE ").push_bind(format!("%{}%", name));
        }

        let page_ref = self.page.as_ref();
        utils_build::push_pagination(&mut qb, page_ref, Self::ALLOWED_ORDER_BY);
        qb
    }
}

#[derive(sqlx::FromRow)]
pub struct StoreHouseRow {
    pub id: i64,
    pub name: String,
    pub count: i64,
    pub path: String,
    pub create_time: DateTime<Utc>,
}

// 【修复点8：原来用 unwrap_or_default() 把 JSON 解析失败静默吞成空数组，前端无从排查。
//  这里改成 TryFrom，把解析错误如实转成 ServiceError::External，让调用方拿到真实失败原因。】
impl TryFrom<StoreHouseRow> for StoreHouse {
    type Error = ServiceError;

    fn try_from(row: StoreHouseRow) -> Result<Self, Self::Error> {
        let path: Vec<String> = serde_json::from_str(&row.path).map_err(|e| {
            ServiceError::External(format!("仓库[{}] path 字段 JSON 解析失败: {}", row.id, e))
        })?;

        Ok(StoreHouse {
            id: row.id,
            count: row.count,
            name: row.name,
            path,
            create_time: row.create_time,
        })
    }
}

pub struct StoreHouseService;

impl StoreHouseService {
    pub async fn search_store_house(
        pool: &SqlitePool,
        q: &StoreHouseQuery,
    ) -> Result<Vec<StoreHouse>, ServiceError> {
        let mut qb = q.build_query();
        let rows = qb
            .build_query_as::<StoreHouseRow>()
            .fetch_all(pool)
            .await
            .map_err(ServiceError::Db)?;
        // 任一行解析失败都会让整个查询如实报错（不再静默丢路径）
        rows.into_iter().map(StoreHouse::try_from).collect()
    }
    /// 唯一插入入口：仓库存在就返回现有 id，不存在就插入。
    /// 单条 ON CONFLICT 原子完成，无"先查后插"竞态；调用方一律在事务里用它。
    pub async fn ensure_id_tx(
        tx: &mut Transaction<'_, Sqlite>,
        sh: &StoreHouse,
    ) -> Result<i64, ServiceError> {
        let path_json =
            serde_json::to_string(&sh.path).map_err(|e| ServiceError::External(e.to_string()))?;

        let id = sqlx::query_scalar::<_, i64>(
            r#"
        INSERT INTO store_house (name, count, path, create_time)
        VALUES (?, 0, ?, ?)
        ON CONFLICT(name) DO UPDATE SET name = excluded.name
        RETURNING id
        "#,
        )
        .bind(sh.name.clone())
        .bind(&path_json)
        .bind(sh.create_time)
        .fetch_one(&mut **tx)
        .await
        .map_err(ServiceError::Db)?;

        Ok(id)
    }

    /// 按 id 更新 store_house（name, count, path）
    #[allow(dead_code)] // 目前仅测试使用，保留给仓库编辑功能
    pub async fn update(pool: &SqlitePool, sh: &StoreHouse) -> Result<(), ServiceError> {
        let path_json =
            serde_json::to_string(&sh.path).map_err(|e| ServiceError::External(e.to_string()))?;

        let res = sqlx::query("UPDATE store_house SET name = ?, count = ?, path = ? WHERE id = ?")
            .bind(&sh.name)
            .bind(sh.count)
            .bind(&path_json)
            .bind(sh.id)
            .execute(pool)
            .await
            .map_err(ServiceError::Db)?;

        if res.rows_affected() == 0 {
            return Err(ServiceError::NotFound(format!("仓库[{}] 不存在", sh.id)));
        }
        Ok(())
    }
}

// store_house_service.rs 的单元测试（tests 模块替换版）
// 把本文件内容替换你源码末尾 #[cfg(test)] mod tests { ... } 整块即可运行。
//
// 运行：  cargo test --lib store_house
//
// 依赖（Cargo.toml [dev-dependencies] 需有）：
//   tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
//   sqlx  = { version = "0.8", features = ["sqlite", "chrono", "runtime-tokio"] }
//   chrono 已是普通依赖

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::store_house::StoreHouse;
    use chrono::Utc;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions}; // SqliteConnectOptions：不是 SqliteConnectionOptions
    use sqlx::{Sqlite, Transaction};
    use std::str::FromStr;

    // 每个测试单独建一个内存库，互不污染。
    // 关键：内存 sqlite 用 max_connections(1)，否则每个连接是各自独立的空库。
    async fn setup_pool() -> SqlitePool {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .expect("解析 sqlite uri 失败")
            .create_if_missing(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts) // connect_with：不是 conect_with
            .await
            .expect("连接内存 sqlite 失败");

        sqlx::query(
            r#"CREATE TABLE store_house (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                count INTEGER NOT NULL DEFAULT 0,
                path TEXT NOT NULL,
                create_time TEXT NOT NULL)"#,
        )
        .execute(&pool)
        .await
        .expect("建表 store_house 表失败");
        pool
    }

    fn make_sh(name: &str, path: Vec<String>) -> StoreHouse {
        StoreHouse {
            id: 0,
            name: name.to_string(),
            count: 0,
            path,
            create_time: Utc::now(),
        }
    }

    // 事务内查行数：必须用 &mut **tx，不能走 pool（见下方陷阱说明）。
    async fn tx_row_count(tx: &mut Transaction<'_, Sqlite>) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM store_house")
            .fetch_one(&mut **tx)
            .await
            .unwrap()
    }

    async fn pool_row_count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM store_house")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    // 1) ensure_id_tx：全新仓库 → 插入一行并返回自增 id
    #[tokio::test]
    async fn ensure_id_tx_inserts_new() {
        let pool = setup_pool().await;
        let mut tx = pool.begin().await.unwrap();

        let sh = make_sh("仓库A", vec!["/a/1".into(), "/a/2".into()]);
        let id = StoreHouseService::ensure_id_tx(&mut tx, &sh).await.unwrap();

        assert!(id > 0, "应返回有效的自增 id");
        assert_eq!(tx_row_count(&mut tx).await, 1);

        tx.commit().await.unwrap();
    }

    // 2) ensure_id_tx：同名再来一次 → 幂等，返回同一 id，不新增行
    //    这正是 ON CONFLICT(name) DO UPDATE 的设计目的，必须覆盖。
    // 测试1：事务内幂等（你现有的，逻辑没问题，保留）
    #[tokio::test]
    async fn ensure_id_tx_is_idempotent_on_name() {
        let pool = setup_pool().await;
        let mut tx = pool.begin().await.unwrap();

        let a = make_sh("仓库A", vec!["/a/1".into()]);
        let id1 = StoreHouseService::ensure_id_tx(&mut tx, &a).await.unwrap();

        let a2 = make_sh("仓库A", vec!["/a/99".into()]);
        let id2 = StoreHouseService::ensure_id_tx(&mut tx, &a2).await.unwrap();

        // 在 commit 前用 tx 查行数
        let cnt = tx_row_count(&mut tx).await;
        tx.commit().await.unwrap();

        assert_eq!(id1, id2, "同名应返回同一个 id");
        assert_eq!(cnt, 1, "事务内不应产生第二行");
    }

    // 测试2：跨事务幂等（你真正想测的）
    #[tokio::test]
    async fn ensure_id_tx_is_idempotent_across_transactions() {
        let pool = setup_pool().await;

        // 第一个事务：插入并提交
        let id1 = {
            let mut tx = pool.begin().await.unwrap();
            let a = make_sh("仓库A", vec!["/a/1".into()]);
            let id = StoreHouseService::ensure_id_tx(&mut tx, &a).await.unwrap();
            tx.commit().await.unwrap();
            id
        };

        // 第二个事务：同名不同 path，应命中已提交的行
        let id2 = {
            let mut tx = pool.begin().await.unwrap();
            let a2 = make_sh("仓库A", vec!["/a/99".into()]);
            let id = StoreHouseService::ensure_id_tx(&mut tx, &a2).await.unwrap();
            tx.commit().await.unwrap();
            id
        };

        assert_eq!(id1, id2, "跨事务同名应返回同一个 id");
        assert_eq!(pool_row_count(&pool).await, 1, "不应产生第二行");
    }

    // 3) ensure_id_tx：不 commit 而 drop → 自动回滚，库里留不下脏数据
    //    这一条能直接反驳"事务函数没法单测"：事务本身就是隔离手段。
    #[tokio::test]
    async fn ensure_id_tx_rolls_back_when_not_committed() {
        let pool = setup_pool().await;

        {
            let mut tx = pool.begin().await.unwrap();
            let sh = make_sh("仓库B", vec!["/b".into()]);
            StoreHouseService::ensure_id_tx(&mut tx, &sh).await.unwrap();
            // 故意不 commit，作用域结束 tx 被 drop → sqlx 默认 rollback
        }

        assert_eq!(pool_row_count(&pool).await, 0, "未提交的事务应被回滚");
    }

    // 4) 提交后用 search_store_house 验证写入真实落库（按 name 过滤）
    #[tokio::test]
    async fn search_after_ensure() {
        let pool = setup_pool().await;
        let mut tx = pool.begin().await.unwrap();

        StoreHouseService::ensure_id_tx(&mut tx, &make_sh("仓库C", vec!["/c".into()]))
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let q = StoreHouseQuery {
            id: None,
            page: None,
            name: Some("仓库C".into()),
        };
        let got = StoreHouseService::search_store_house(&pool, &q)
            .await
            .unwrap();

        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "仓库C");
        assert_eq!(got[0].path, vec!["/c".to_string()]);
    }

    // 5) update：改 name / count / path；查不到 id 时报 NotFound
    #[tokio::test]
    async fn update_existing_and_missing() {
        let pool = setup_pool().await;
        let mut tx = pool.begin().await.unwrap();
        let id = StoreHouseService::ensure_id_tx(&mut tx, &make_sh("仓库D", vec!["/d".into()]))
            .await
            .unwrap();
        tx.commit().await.unwrap();

        // 命中更新
        let sh = StoreHouse {
            id,
            name: "仓库D改名".into(),
            count: 7,
            path: vec!["/d/new".into()],
            create_time: Utc::now(),
        };
        StoreHouseService::update(&pool, &sh).await.unwrap();

        let q = StoreHouseQuery {
            id: Some(id),
            page: None,
            name: None,
        };
        let got = StoreHouseService::search_store_house(&pool, &q)
            .await
            .unwrap();
        assert_eq!(got[0].name, "仓库D改名");
        assert_eq!(got[0].count, 7);

        // 不存在的 id → NotFound
        let miss = StoreHouse {
            id: 99999,
            name: "X".into(),
            count: 0,
            path: vec![],
            create_time: Utc::now(),
        };
        let err = StoreHouseService::update(&pool, &miss).await.unwrap_err();
        assert!(matches!(err, ServiceError::NotFound(_)), "应返回 NotFound");
    }
}
