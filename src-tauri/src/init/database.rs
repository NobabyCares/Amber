use sqlx::sqlite::SqliteConnectOptions;
use sqlx::sqlite::{SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use std::path::Path;
use std::str::FromStr;

use log::{info, warn};
use tauri::Manager;
use tauri::Wry;

/// 编译期内嵌 `src-tauri/sql` 下的全部迁移，按文件名版本号顺序执行并记录到 `_sqlx_migrations`
static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./sql");

/// 初始化数据库并注册到 App State
pub async fn init_database_state(app: &tauri::AppHandle<Wry>) -> Result<(), String> {
    let db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取 app_data_dir 失败: {}", e))?
        .join("read_note.db");

    info!("数据库路径: {}", db_path.display());

    let pool = init_database(&db_path).await?;

    app.manage(pool);
    info!("✅ 数据库初始化完成");
    Ok(())
}

async fn init_database(db_path: &Path) -> Result<SqlitePool, String> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建数据库目录失败: {}", e))?;
    }

    let mut pool = connect(db_path).await?;

    // 旧开发库（有表但没有迁移记录）直接丢弃重建，不写兼容脚本
    if has_legacy_schema(&pool).await? {
        warn!(
            "⚠️ 检测到旧版数据库（无迁移记录），重建: {}",
            db_path.display()
        );
        pool.close().await;
        remove_db_files(db_path)?;
        pool = connect(db_path).await?;
    }

    MIGRATOR
        .run(&pool)
        .await
        .map_err(|e| format!("执行数据库迁移失败: {}", e))?;

    Ok(pool)
}

async fn connect(db_path: &Path) -> Result<SqlitePool, String> {
    let url = format!("sqlite://{}?mode=rwc", db_path.to_string_lossy());

    let opts = SqliteConnectOptions::from_str(&url)
        .map_err(|e| format!("数据库连接串非法: {}", e))?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_secs(5));

    SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await
        .map_err(|e| format!("连接数据库失败: {}", e))
}

/// 库里已有用户表但没有 `_sqlx_migrations`，说明是迁移机制之前建的旧库
async fn has_legacy_schema(pool: &SqlitePool) -> Result<bool, String> {
    let tables: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name != '_sqlx_migrations'",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| format!("读取数据库表信息失败: {}", e))?;

    if tables == 0 {
        return Ok(false);
    }

    let has_migrations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master
         WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| format!("读取迁移表信息失败: {}", e))?;

    Ok(has_migrations == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrate_creates_expected_schema() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("read_note.db");

        let pool = init_database(&db_path).await.unwrap();

        // 之前漂移掉的两列必须存在
        sqlx::query("SELECT hidden FROM node LIMIT 1")
            .fetch_optional(&pool)
            .await
            .unwrap();
        sqlx::query("SELECT create_time FROM store_house LIMIT 1")
            .fetch_optional(&pool)
            .await
            .unwrap();
        // note 绑定列存在
        sqlx::query("SELECT node_id FROM note LIMIT 1")
            .fetch_optional(&pool)
            .await
            .unwrap();
        // 旧表已不存在
        let legacy: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('nodes','tags','node_tags','notes')",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(legacy, 0);

        pool.close().await;
    }

    #[tokio::test]
    async fn legacy_db_without_migration_table_is_rebuilt() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("read_note.db");

        // 造一个旧库：有表、没有 _sqlx_migrations
        let legacy_pool = connect(&db_path).await.unwrap();
        sqlx::query("CREATE TABLE legacy_table (id INTEGER PRIMARY KEY)")
            .execute(&legacy_pool)
            .await
            .unwrap();
        legacy_pool.close().await;

        let pool = init_database(&db_path).await.unwrap();

        let legacy: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'legacy_table'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(legacy, 0, "旧库应被删除重建");

        let applied: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(applied, 1);

        pool.close().await;
    }
}

fn remove_db_files(db_path: &Path) -> Result<(), String> {
    let mut targets = vec![db_path.to_path_buf()];
    let mut wal = db_path.as_os_str().to_os_string();
    wal.push("-wal");
    targets.push(wal.into());
    let mut shm = db_path.as_os_str().to_os_string();
    shm.push("-shm");
    targets.push(shm.into());

    for path in targets {
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("删除旧数据库文件 {} 失败: {}", path.display(), e))?;
        }
    }
    Ok(())
}
