use std::path::{Path, PathBuf};

use super::plugin_entry::PluginEntry;
use super::plugin_error::PluginError;
use super::plugin_manifest::PluginManifest;
use super::plugin_schema::PluginSchema;

/// 加载单个插件目录。
///
/// 返回：
/// - `Ok(Some(entry))`：加载成功
/// - `Ok(None)`：这个插件被跳过（manifest 缺失/解析失败/wasm 不存在/路径越界/schema 解析失败/DB 初始化失败），原因已打日志
pub fn load_one(base_path: &Path) -> Result<Option<PluginEntry>, PluginError> {
    let manifest_path = base_path.join("manifest.json");
    if !manifest_path.exists() {
        return Ok(None);
    }

    let content = match std::fs::read_to_string(&manifest_path) {
        Ok(s) => s,
        Err(e) => {
            log::warn!("读取 {} 失败: {}", manifest_path.display(), e);
            return Ok(None);
        }
    };

    let mut manifest: PluginManifest = match serde_json::from_str(&content) {
        Ok(m) => m,
        Err(e) => {
            log::warn!("⚠️ 解析 {} 失败: {}", manifest_path.display(), e);
            return Ok(None);
        }
    };

    // ==== 插件目录 canonicalize，作为后续路径校验基准 ====
    let plugin_dir_canon = match base_path.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            log::warn!("⚠️ 插件目录规范化失败: {}", e);
            return Ok(None);
        }
    };

    // ==== wasm 路径：canonicalize + 越界校验 ====
    let wasm_raw = base_path.join(&manifest.entry);
    if !wasm_raw.exists() {
        log::warn!("⚠️ wasm 不存在: {}", wasm_raw.display());
        return Ok(None);
    }
    let wasm_path = match wasm_raw.canonicalize() {
        Ok(p) if p.starts_with(&plugin_dir_canon) => p,
        _ => {
            log::warn!("⚠️ 插件 {} wasm 路径越界", manifest.kind);
            return Ok(None);
        }
    };
    Ok(Some(PluginEntry {
        manifest,
        wasm_path,
    }))
}

/// 扫描插件根目录，加载所有合法插件。
pub fn scan_all(plugins_dir: &Path) -> Result<Vec<PluginEntry>, PluginError> {
    if !plugins_dir.exists() {
        // 得益于 From<std::io::Error>，这里可以直接 ?
        std::fs::create_dir_all(plugins_dir)?;
    }

    let dir_entries = std::fs::read_dir(plugins_dir)?;

    let mut plugins = Vec::new();
    for entry in dir_entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        match load_one(&path)? {
            Some(p) => plugins.push(p),
            None => continue, // 跳过原因已在 load_one 里打日志
        }
    }
    Ok(plugins)
}
