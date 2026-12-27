use log::info;
use std::path::PathBuf;
use std::sync::RwLock;
use tauri::{AppHandle, Manager};

/// 全局持有的笔记根目录
#[derive(Default)]
pub struct NoteRoot(RwLock<Option<PathBuf>>);

#[tauri::command]
pub async fn set_note_root(app: AppHandle, path: String) -> Result<String, String> {
    let root = PathBuf::from(&path);

    // 1. 基本校验：必须是绝对路径
    if !root.is_absolute() {
        return Err("路径必须是绝对路径".into());
    }

    // 2. 尝试创建目录（已存在则跳过）
    if !root.exists() {
        std::fs::create_dir_all(&root).map_err(|e| format!("创建目录失败: {}", e))?;
    }

    // 3. 验证可写性：写一个临时文件再删掉
    let test_file = root.join(".write_test");
    std::fs::write(&test_file, b"ok").map_err(|e| format!("目录不可写: {}", e))?;
    let _ = std::fs::remove_file(&test_file);

    // 4. 存入全局 State
    let state = app.state::<NoteRoot>();
    *state.0.write().unwrap() = Some(root.clone());
    info!("note 路径设置成功");
    Ok(root.to_string_lossy().to_string())
}

/// 内部使用：取出当前根目录
pub fn get_note_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.state::<NoteRoot>() // 不 let 绑定，临时值在整条语句末统一 drop
        .0
        .read()
        .map_err(|e| e.to_string())?
        .clone() // 在这里就已经拷成 owned PathBuf 了
        .ok_or_else(|| "笔记根目录未设置，请先调用 set_note_root".into())
}
