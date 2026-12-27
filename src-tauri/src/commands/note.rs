use crate::model::note::Note;
use crate::services::file_service::{FileQuery, FileService, NoteData};
use crate::services::note_service::{InsertNoteQuery, NoteQuery, NoteService};

use sqlx::SqlitePool;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn load_note(app: AppHandle, q: FileQuery) -> Result<NoteData, String> {
    FileService::load_note(app, &q)
        .await
        .map_err(|e| e.to_string())
}

// 顺手把保存也暴露成 command，前端编辑完直接调
#[tauri::command]
pub async fn save_note(app: AppHandle, note: NoteData) -> Result<(), String> {
    FileService::save_note(app, note)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_notes(pool: State<'_, SqlitePool>, q: NoteQuery) -> Result<Vec<Note>, String> {
    NoteService::search_notes(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn insert(pool: State<'_, SqlitePool>, q: InsertNoteQuery) -> Result<i64, String> {
    NoteService::insert(&pool, &q)
        .await
        .map_err(|e| e.to_string())
}
