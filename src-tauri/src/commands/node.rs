use sqlx::SqlitePool;
use tauri::State;

use crate::model::node::Node;
use crate::services::node_service::{CreateNodeQuery, NodeQuery, NodeService, ScanResult};

#[tauri::command]
pub async fn search_nodes(pool: State<'_, SqlitePool>, q: NodeQuery) -> Result<Vec<Node>, String> {
    NodeService::search_nodes(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn upload_node(
    pool: State<'_, SqlitePool>,
    q: CreateNodeQuery,
) -> Result<ScanResult, String> {
    NodeService::scan_and_save(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}
