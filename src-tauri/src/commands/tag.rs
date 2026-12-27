use sqlx::SqlitePool;
use tauri::State;

use crate::model::tag::Tag;
use crate::services::tag_service::{TagQuery, TagService};

#[tauri::command]
pub async fn insert_tag(pool: State<'_, SqlitePool>, tag: Tag) -> Result<i64, String> {
    TagService::insert(&pool, &tag)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_tags(pool: State<'_, SqlitePool>, q: TagQuery) -> Result<Vec<Tag>, String> {
    TagService::search_tags(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}
