use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::error::PluginError;
use crate::utils::plugin_path::is_valid_kind;

pub(crate) const MANIFEST_FILE: &str = "manifest.json";
pub(crate) const STYLE_FILE: &str = "style.css";
pub(crate) const UI_DIR: &str = "ui";
pub(crate) const UI_INDEX: &str = "index.html";

const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
pub(crate) const MAX_WASM_BYTES: u64 = 100 * 1024 * 1024;

/// 插件 manifest。严格使用新字段；多余字段由 serde 默认忽略，不拒绝。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// 同时用作目录名与 `<kind>.wasm` 文件名
    pub kind: String,
    /// 是否提供独立 UI iframe
    pub ui: bool,
    /// 是否成对标签：true 时 handle() 无参，false 时 handle(string)
    pub kind_close: bool,
}

impl PluginManifest {
    pub(crate) fn from_json(content: &str) -> Result<Self, PluginError> {
        let manifest: Self = serde_json::from_str(content)
            .map_err(|e| PluginError::validation(format!("manifest.json 解析失败: {e}")))?;
        manifest.validate()?;
        Ok(manifest)
    }

    fn validate(&self) -> Result<(), PluginError> {
        if self.id.trim().is_empty() {
            return Err(PluginError::validation("manifest.id 不能为空"));
        }
        if self.name.trim().is_empty() {
            return Err(PluginError::validation("manifest.name 不能为空"));
        }
        if self.version.trim().is_empty() {
            return Err(PluginError::validation("manifest.version 不能为空"));
        }
        if !is_valid_kind(&self.kind) {
            return Err(PluginError::validation(format!(
                "manifest.kind 非法: {:?}（只允许字母、数字、下划线、连字符，且不能是 Windows 保留名）",
                self.kind
            )));
        }
        Ok(())
    }

    pub(crate) fn wasm_file_name(&self) -> String {
        format!("{}.wasm", self.kind)
    }
}

/// 读取并校验 `<plugin_root>/manifest.json`（不检查目录名是否等于 kind，由扫描/导入各自检查）。
pub(crate) fn load_manifest_file(plugin_root: &Path) -> Result<PluginManifest, PluginError> {
    let path = plugin_root.join(MANIFEST_FILE);
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(PluginError::validation(format!("缺少 {MANIFEST_FILE}")));
        }
        Err(e) => return Err(PluginError::io("读取 manifest.json", &path, e)),
    };
    if meta.file_type().is_symlink() {
        return Err(PluginError::validation("manifest.json 不能是符号链接"));
    }
    if !meta.is_file() {
        return Err(PluginError::validation("manifest.json 不是普通文件"));
    }
    if meta.len() > MAX_MANIFEST_BYTES {
        return Err(PluginError::validation(format!(
            "manifest.json 过大（{} 字节，上限 {MAX_MANIFEST_BYTES} 字节）",
            meta.len()
        )));
    }
    let content =
        fs::read_to_string(&path).map_err(|e| PluginError::io("读取 manifest.json", &path, e))?;
    PluginManifest::from_json(&content)
}

/// 检查并返回插件 WASM 路径：必须与 manifest 同层、名为 `<kind>.wasm`、是普通文件且非符号链接。
pub(crate) fn wasm_path_checked(
    plugin_root: &Path,
    manifest: &PluginManifest,
) -> Result<PathBuf, PluginError> {
    let path = plugin_root.join(manifest.wasm_file_name());
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(PluginError::validation(format!(
                "缺少 WASM 文件 {}（必须与 manifest.json 同层）",
                manifest.wasm_file_name()
            )));
        }
        Err(e) => return Err(PluginError::io("读取 WASM 文件", &path, e)),
    };
    if meta.file_type().is_symlink() {
        return Err(PluginError::validation(format!(
            "{} 不能是符号链接",
            manifest.wasm_file_name()
        )));
    }
    if !meta.is_file() {
        return Err(PluginError::validation(format!(
            "{} 不是普通文件",
            manifest.wasm_file_name()
        )));
    }
    if meta.len() > MAX_WASM_BYTES {
        return Err(PluginError::validation(format!(
            "{} 过大（{} 字节，上限 {MAX_WASM_BYTES} 字节）",
            manifest.wasm_file_name(),
            meta.len()
        )));
    }
    Ok(path)
}
