use std::fs;
use std::path::{Path, PathBuf};

use log::warn;

use super::error::PluginError;
use super::manifest::{self, PluginManifest};
use super::types::PluginInfo;
use crate::utils::plugin_path::{is_valid_kind, parse_plugin_number};

/// 单个插件实例的磁盘记录。`kind` 始终是所在目录名（损坏时也保留线索）。
#[derive(Debug, Clone)]
pub(crate) enum RecordStatus {
    Valid,
    Damaged(String),
}

#[derive(Debug, Clone)]
pub(crate) struct PluginRecord {
    pub(crate) index: u32,
    pub(crate) kind: String,
    pub(crate) root: PathBuf,
    pub(crate) manifest: Option<PluginManifest>,
    pub(crate) status: RecordStatus,
}

impl PluginRecord {
    pub(crate) fn is_valid(&self) -> bool {
        matches!(self.status, RecordStatus::Valid)
    }

    pub(crate) fn error(&self) -> Option<String> {
        match &self.status {
            RecordStatus::Valid => None,
            RecordStatus::Damaged(reason) => Some(reason.clone()),
        }
    }

    pub(crate) fn matches_kind(&self, kind: &str) -> bool {
        self.kind == kind
            || self
                .manifest
                .as_ref()
                .is_some_and(|manifest| manifest.kind == kind)
    }

    pub(crate) fn info(&self) -> PluginInfo {
        PluginInfo {
            index: self.index,
            kind: self.kind.clone(),
            manifest: self.manifest.clone(),
            valid: self.is_valid(),
            error: self.error(),
        }
    }
}

/// 确保插件根目录存在；拒绝把根目录做成符号链接或普通文件。
pub(crate) fn ensure_plugins_dir(plugins_dir: &Path) -> Result<(), PluginError> {
    match fs::symlink_metadata(plugins_dir) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(PluginError::validation(format!(
                    "插件根目录不能是符号链接: {}",
                    plugins_dir.display()
                )));
            }
            if !meta.is_dir() {
                return Err(PluginError::validation(format!(
                    "插件根路径不是目录: {}",
                    plugins_dir.display()
                )));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => fs::create_dir_all(plugins_dir)
            .map_err(|err| PluginError::io("创建插件根目录", plugins_dir, err)),
        Err(e) => Err(PluginError::io("检查插件根目录", plugins_dir, e)),
    }
}

/// 列出 `plugins/<编号>` 目录，按编号升序；忽略非目录、临时目录、非法编号目录。
pub(crate) fn list_number_dirs(plugins_dir: &Path) -> Result<Vec<(u32, PathBuf)>, PluginError> {
    ensure_plugins_dir(plugins_dir)?;
    let read_dir =
        fs::read_dir(plugins_dir).map_err(|e| PluginError::io("读取插件根目录", plugins_dir, e))?;
    let mut numbers = Vec::new();
    for entry in read_dir {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                warn!("读取插件根目录条目失败（{}）: {e}", plugins_dir.display());
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(e) => {
                warn!(
                    "读取插件目录条目类型失败（{}）: {e}",
                    entry.path().display()
                );
                continue;
            }
        };
        // file_type 不跟随符号链接：符号链接目录会被跳过，避免逃出插件根目录
        if !file_type.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            warn!("忽略非 UTF-8 的插件目录名: {}", entry.path().display());
            continue;
        };
        if let Some(number) = parse_plugin_number(&name) {
            numbers.push((number, entry.path()));
        }
    }
    numbers.sort_by_key(|(number, _)| *number);
    Ok(numbers)
}

/// 扫描磁盘目录与 manifest；不编译 WASM（启动扫描与懒加载阶段使用）。
/// 缺失/损坏的实例也会保留为 Damaged，方便刷新与前端展示。
pub(crate) fn scan_records(plugins_dir: &Path) -> Result<Vec<PluginRecord>, PluginError> {
    let numbers = list_number_dirs(plugins_dir)?;
    let mut records = Vec::new();

    for (index, number_dir) in numbers {
        let entries = match fs::read_dir(&number_dir) {
            Ok(entries) => entries,
            Err(e) => {
                return Err(PluginError::io("读取插件编号目录", &number_dir, e));
            }
        };

        let mut kind_dirs: Vec<(String, PathBuf)> = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    warn!("读取插件编号目录条目失败（{}）: {e}", number_dir.display());
                    continue;
                }
            };
            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(e) => {
                    warn!("读取插件条目类型失败（{}）: {e}", entry.path().display());
                    continue;
                }
            };
            // 符号链接不当作插件目录；其内容无法保证在插件根目录内
            if !file_type.is_dir() {
                continue;
            }
            let kind_name = entry.file_name().to_string_lossy().into_owned();
            kind_dirs.push((kind_name, entry.path()));
        }
        kind_dirs.sort_by(|a, b| a.0.cmp(&b.0));

        for (kind_name, root) in kind_dirs {
            let (manifest, status) = inspect_plugin_dir(&root, &kind_name);
            records.push(PluginRecord {
                index,
                kind: kind_name,
                root,
                manifest,
                status,
            });
        }
    }

    records.sort_by(|a, b| (a.index, &a.kind).cmp(&(b.index, &b.kind)));
    Ok(records)
}

fn inspect_plugin_dir(root: &Path, dir_kind: &str) -> (Option<PluginManifest>, RecordStatus) {
    if !is_valid_kind(dir_kind) {
        return (
            None,
            RecordStatus::Damaged(format!("插件目录名不是合法 kind: {dir_kind}")),
        );
    }

    let manifest = match manifest::load_manifest_file(root) {
        Ok(manifest) => manifest,
        Err(e) => return (None, RecordStatus::Damaged(e.to_string())),
    };

    if manifest.kind != dir_kind {
        return (
            Some(manifest.clone()),
            RecordStatus::Damaged(format!(
                "manifest.kind({}) 与目录名({dir_kind})不一致",
                manifest.kind
            )),
        );
    }

    match manifest::wasm_path_checked(root, &manifest) {
        Ok(_) => (Some(manifest), RecordStatus::Valid),
        Err(e) => (Some(manifest), RecordStatus::Damaged(e.to_string())),
    }
}
