#[cfg(feature = "plugins")]
use super::plugin;
use super::{identity_tag, node, note, store_house, tag};
use crate::init::note as note_root_cmd;

#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

/// 集中注册所有 Tauri 命令，供 lib.rs 调用
pub fn handlers() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        greet,
        // ============ Node ============
        node::upload_node,
        node::search_nodes,
        // ============ StoreHouse ============
        store_house::search_store_house,
        // ============ Tag ============
        tag::insert_tag,
        tag::search_tags,
        // ============ IdentityTag ============
        identity_tag::get_tags,
        identity_tag::get_identity,
        identity_tag::update_for_tag,
        identity_tag::update_for_identity,
        // ============ Note ============
        note::search_notes,
        note::insert,
        note::load_note,
        note::save_note,
        note_root_cmd::set_note_root,
        // ============ Plugin（feature = "plugins" 时再注册） ============
        #[cfg(feature = "plugins")]
        plugin::list_plugins,
        #[cfg(feature = "plugins")]
        plugin::refresh_plugins,
        #[cfg(feature = "plugins")]
        plugin::import_plugin,
        #[cfg(feature = "plugins")]
        plugin::dispatch_dynamic_tag,
        #[cfg(feature = "plugins")]
        plugin::get_plugin_style,
        #[cfg(feature = "plugins")]
        plugin::get_plugin_ui_url,
        #[cfg(feature = "plugins")]
        plugin::backup_plugins,
        #[cfg(feature = "plugins")]
        plugin::get_webview2_status,
    ]
}
