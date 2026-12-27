use sqlx::SqlitePool;
use tauri::State;

use crate::model::store_house::StoreHouse;
use crate::services::store_house_service::{StoreHouseQuery, StoreHouseService};

#[tauri::command]
pub async fn search_store_house(
    pool: State<'_, SqlitePool>,
    q: StoreHouseQuery,
) -> Result<Vec<StoreHouse>, String> {
    StoreHouseService::search_store_house(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}
