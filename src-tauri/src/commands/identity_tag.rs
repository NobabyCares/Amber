use crate::model::tag::Tag;
use crate::services::identity_tag::{
    IdentityQuery, IdentityTagService, TagQuery, UpdateIdentityTags, UpdateTagIdentities,
};

use std::collections::HashMap;

use serde_json::Value;
use sqlx::SqlitePool;
use tauri::State;

///========node -> tags=========
#[tauri::command]
pub async fn get_tags(pool: State<'_, SqlitePool>, q: TagQuery) -> Result<Vec<Tag>, String> {
    IdentityTagService::tags_of_identity(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}
///========tag -> node ============
#[tauri::command]
pub async fn get_identity(
    pool: State<'_, SqlitePool>,
    q: IdentityQuery,
) -> Result<HashMap<String, Value>, String> {
    IdentityTagService::identities_of_tag(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}
///更新 tag 所属的identity
#[tauri::command]
pub async fn update_for_tag(
    pool: State<'_, SqlitePool>,
    q: UpdateTagIdentities,
) -> Result<(), String> {
    IdentityTagService::update_for_tag(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_for_identity(
    pool: State<'_, SqlitePool>,
    q: UpdateIdentityTags,
) -> Result<(), String> {
    IdentityTagService::update_for_identity(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}
