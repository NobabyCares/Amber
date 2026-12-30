use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use log::{info, warn};
use zip::ZipArchive;

use super::error::PluginError;
use super::manifest::{self, MANIFEST_FILE};
use super::scan::{self, PluginRecord, RecordStatus};
use super::wasm_host::{self, CompiledPlugin};
use crate::utils::plugin_path::is_windows_reserved_name;

/// zip 包本身体积上限 100 MiB
const MAX_ZIP_FILE_BYTES: u64 = 100 * 1024 * 1024;
/// 单个条目解压后上限 100 MiB
const MAX_SINGLE_FILE_BYTES: u64 = 100 * 1024 * 1024;
/// 整个 zip 解压总量上限 200 MiB
const MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 200 * 1024 * 1024;
/// 条目数上限
const MAX_ZIP_ENTRIES: usize = 2000;

pub(crate) struct ImportOutcome {
    pub(crate) record: PluginRecord,
    pub(crate) compiled: std::sync::Arc<CompiledPlugin>,
    /// 被替换/清理的旧插件根目录，供 manager 清理缓存与注册表
    pub(crate) removed_roots: Vec<PathBuf>,
}

struct EntryMeta {
    index: usize,
    segments: Vec<String>,
    is_dir: bool,
    declared_size: u64,
}

/// 安全解压 zip，校验 manifest/WASM/签名后原子替换或分配编号安装。
///
/// 规则：
/// - 插件根 = zip 中唯一 `manifest.json` 所在目录层（平铺或套目录均可）；
/// - 只复制该层内容到编号目录 `plugins/<编号>/<kind>/`；
/// - 同 kind 已存在则沿用最小编号替换，否则使用当前最大编号 + 1；
/// - 先在同盘临时目录解压并完成编译/签名校验，再 rename 到位。
pub(crate) fn import_zip(
    plugins_dir: &Path,
    zip_path: &Path,
    engine: &wasmtime::Engine,
) -> Result<ImportOutcome, PluginError> {
    scan::ensure_plugins_dir(plugins_dir)?;

    let zip_meta =
        fs::metadata(zip_path).map_err(|e| PluginError::io("读取插件 zip", zip_path, e))?;
    if !zip_meta.is_file() {
        return Err(PluginError::validation(format!(
            "插件 zip 不是文件: {}",
            zip_path.display()
        )));
    }
    if zip_meta.len() > MAX_ZIP_FILE_BYTES {
        return Err(PluginError::validation(format!(
            "zip 文件过大（{} 字节，上限 {MAX_ZIP_FILE_BYTES} 字节）",
            zip_meta.len()
        )));
    }

    let file = File::open(zip_path).map_err(|e| PluginError::io("打开插件 zip", zip_path, e))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| PluginError::validation(format!("zip 文件损坏或格式不受支持: {e}")))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(PluginError::validation(format!(
            "zip 条目数过多（{}，上限 {MAX_ZIP_ENTRIES}）",
            archive.len()
        )));
    }

    // 第一遍只读元数据：校验路径安全、符号链接、声明大小，并定位唯一 manifest 层
    let mut entries: Vec<EntryMeta> = Vec::with_capacity(archive.len());
    let mut total_declared: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive
            .by_index_raw(i)
            .map_err(|e| PluginError::validation(format!("读取 zip 条目失败: {e}")))?;
        let raw_name = entry.name().to_string();
        let segments = validate_entry_name(&raw_name)?;

        let mode = entry.unix_mode();
        if entry.is_symlink() || mode.is_some_and(is_symlink_mode) {
            return Err(PluginError::validation(format!(
                "zip 不允许包含符号链接: {raw_name}"
            )));
        }
        if mode.is_some_and(is_special_file_mode) {
            return Err(PluginError::validation(format!(
                "zip 不允许包含特殊文件: {raw_name}"
            )));
        }

        let is_dir = entry.is_dir() || raw_name.ends_with('/');
        if !is_dir {
            let size = entry.size();
            if size > MAX_SINGLE_FILE_BYTES {
                return Err(PluginError::validation(format!(
                    "zip 单个文件过大（{raw_name}: {size} 字节，上限 {MAX_SINGLE_FILE_BYTES} 字节）"
                )));
            }
            total_declared = total_declared
                .checked_add(size)
                .ok_or_else(|| PluginError::validation("zip 解压总大小溢出"))?;
            if total_declared > MAX_TOTAL_UNCOMPRESSED_BYTES {
                return Err(PluginError::validation(format!(
                    "zip 解压后总大小过大（上限 {MAX_TOTAL_UNCOMPRESSED_BYTES} 字节）"
                )));
            }
        }

        entries.push(EntryMeta {
            index: i,
            segments,
            is_dir,
            declared_size: entry.size(),
        });
    }

    let manifest_layers: Vec<&EntryMeta> = entries
        .iter()
        .filter(|meta| {
            !meta.is_dir && meta.segments.last().map(String::as_str) == Some(MANIFEST_FILE)
        })
        .collect();
    let manifest_entry = match manifest_layers.as_slice() {
        [] => {
            return Err(PluginError::validation(format!(
                "zip 中缺少 {MANIFEST_FILE}，无法确定插件根目录"
            )));
        }
        [only] => *only,
        _ => {
            return Err(PluginError::validation(format!(
                "zip 中存在多个 {MANIFEST_FILE}，无法确定唯一的插件根目录"
            )));
        }
    };
    let root_prefix: Vec<String> =
        manifest_entry.segments[..manifest_entry.segments.len() - 1].to_vec();

    // 临时目录放在 plugins 根下，保证 rename 与目标同盘；前缀 .import- 不会被扫描为编号目录
    let tempdir = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(plugins_dir)
        .map_err(|e| PluginError::io("创建插件导入临时目录", plugins_dir, e))?;
    let staging = tempdir.path().join("plugin");
    fs::create_dir(&staging).map_err(|e| PluginError::io("创建插件暂存目录", &staging, e))?;

    // 第二遍真正解压：只取插件根层，限制实际写入字节数
    let mut seen_files: HashSet<PathBuf> = HashSet::new();
    let mut total_written: u64 = 0;
    for meta in &entries {
        if meta.segments.len() < root_prefix.len()
            || meta.segments[..root_prefix.len()] != root_prefix[..]
        {
            continue;
        }
        let relative = &meta.segments[root_prefix.len()..];
        if relative.is_empty() {
            continue;
        }
        let relative_path: PathBuf = relative.iter().collect();
        let dest = staging.join(&relative_path);
        if !dest.starts_with(&staging) {
            return Err(PluginError::validation("zip 条目路径越界"));
        }

        if meta.is_dir {
            fs::create_dir_all(&dest).map_err(|e| PluginError::io("创建解压目录", &dest, e))?;
            continue;
        }
        if !seen_files.insert(relative_path) {
            return Err(PluginError::validation(format!(
                "zip 中存在重复文件: {}",
                meta.segments.join("/")
            )));
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| PluginError::io("创建解压父目录", parent, e))?;
        }
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)
            .map_err(|e| PluginError::io("创建解压文件", &dest, e))?;

        let mut zip_file = archive
            .by_index(meta.index)
            .map_err(|e| PluginError::validation(format!("解压 zip 条目失败: {e}")))?;
        let mut buf = [0u8; 64 * 1024];
        let mut written: u64 = 0;
        loop {
            let read = zip_file
                .read(&mut buf)
                .map_err(|e| PluginError::validation(format!("读取 zip 条目失败: {e}")))?;
            if read == 0 {
                break;
            }
            written = written
                .checked_add(read as u64)
                .ok_or_else(|| PluginError::validation("zip 解压大小溢出"))?;
            total_written = total_written
                .checked_add(read as u64)
                .ok_or_else(|| PluginError::validation("zip 解压总大小溢出"))?;
            if written > MAX_SINGLE_FILE_BYTES || total_written > MAX_TOTAL_UNCOMPRESSED_BYTES {
                return Err(PluginError::validation("zip 解压内容超过大小限制"));
            }
            output
                .write_all(&buf[..read])
                .map_err(|e| PluginError::io("写入解压文件", &dest, e))?;
        }
        if written != meta.declared_size {
            return Err(PluginError::validation(format!(
                "zip 条目大小与声明不一致: {}",
                meta.segments.join("/")
            )));
        }
    }

    // 校验插件核心文件并编译 WASM、校验导出与签名（不通过则临时目录自动清理）
    let manifest = manifest::load_manifest_file(&staging)?;
    let compiled = std::sync::Arc::new(wasm_host::compile_component(engine, &staging, &manifest)?);

    // 决定编号：同 kind 保留最小编号并替换（清理重复 kind 目录），否则最大编号 + 1
    let existing = scan::scan_records(plugins_dir)?;
    let same_kind: Vec<PluginRecord> = existing
        .into_iter()
        .filter(|record| record.matches_kind(&manifest.kind))
        .collect();
    let max_number = scan::list_number_dirs(plugins_dir)?
        .into_iter()
        .map(|(number, _)| number)
        .max()
        .unwrap_or(0);
    let preserved_index = same_kind.iter().map(|record| record.index).min();
    let target_index = match preserved_index {
        Some(index) => index,
        None => max_number
            .checked_add(1)
            .ok_or_else(|| PluginError::validation("插件编号已达到上限，无法分配新编号"))?,
    };
    let removed_roots: Vec<PathBuf> = same_kind.into_iter().map(|record| record.root).collect();

    let number_dir = plugins_dir.join(target_index.to_string());
    fs::create_dir_all(&number_dir)
        .map_err(|e| PluginError::io("创建插件编号目录", &number_dir, e))?;
    let final_root = number_dir.join(&manifest.kind);

    // 把将被替换的旧目录移到临时目录暂存，新目录 rename 成功后再随 TempDir 清理；失败可回滚
    let old_backup_dir = tempdir.path().join("old");
    fs::create_dir(&old_backup_dir)
        .map_err(|e| PluginError::io("创建插件旧版本暂存目录", &old_backup_dir, e))?;
    let mut moved_old: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (i, old_root) in removed_roots.iter().enumerate() {
        if fs::symlink_metadata(old_root).is_err() {
            continue;
        }
        let backup = old_backup_dir.join(format!("old-{i}"));
        if let Err(e) = fs::rename(old_root, &backup) {
            restore_old_roots(&moved_old);
            return Err(PluginError::io("移除旧插件目录", old_root, e));
        }
        moved_old.push((old_root.clone(), backup));
    }

    if fs::symlink_metadata(&final_root).is_ok() {
        // 同 kind 旧目录已移至暂存区；此时仍存在说明是未知目录或符号链接，兜底拒绝覆盖
        restore_old_roots(&moved_old);
        return Err(PluginError::validation(format!(
            "目标插件目录已存在且不在已知插件列表中: {}",
            final_root.display()
        )));
    }

    if let Err(e) = fs::rename(&staging, &final_root) {
        restore_old_roots(&moved_old);
        return Err(PluginError::io("安装插件目录", &final_root, e));
    }

    // 清理重复 kind 留下的空编号目录；目录非空说明还有其他插件，保留编号目录
    for old_root in &removed_roots {
        if let Some(parent) = old_root.parent()
            && parent != number_dir
            && let Err(e) = fs::remove_dir(parent)
            && e.kind() != std::io::ErrorKind::NotFound
            && e.kind() != std::io::ErrorKind::DirectoryNotEmpty
        {
            warn!("清理旧插件空编号目录失败（{}）: {e}", parent.display());
        }
    }

    info!(
        "插件 {} 导入完成，编号 {}，目录 {}",
        manifest.kind,
        target_index,
        final_root.display()
    );

    Ok(ImportOutcome {
        record: PluginRecord {
            index: target_index,
            kind: manifest.kind.clone(),
            root: final_root,
            manifest: Some(manifest),
            status: RecordStatus::Valid,
        },
        compiled,
        removed_roots,
    })
}

fn restore_old_roots(moved_old: &[(PathBuf, PathBuf)]) {
    for (old_root, backup) in moved_old.iter().rev() {
        if let Err(e) = fs::rename(backup, old_root) {
            warn!(
                "回滚旧插件目录失败（{} -> {}）: {e}",
                backup.display(),
                old_root.display()
            );
        }
    }
}

/// 校验并拆分 zip 条目路径；拒绝：
/// - 空路径、绝对路径、盘符/ADS 冒号、反斜杠、NUL；
/// - `.` / `..` / 空路径段；
/// - Windows 保留设备名、结尾点/空格（跨平台解压后的潜在非法名）。
fn validate_entry_name(raw: &str) -> Result<Vec<String>, PluginError> {
    if raw.is_empty() {
        return Err(PluginError::validation("zip 包含空路径条目"));
    }
    if raw.contains('\0') || raw.contains('\\') || raw.contains(':') {
        return Err(PluginError::validation(format!(
            "zip 条目包含非法字符: {raw}"
        )));
    }
    if raw.starts_with('/') {
        return Err(PluginError::validation(format!(
            "zip 不允许绝对路径: {raw}"
        )));
    }
    if raw.ends_with("//") {
        return Err(PluginError::validation(format!(
            "zip 条目路径包含空段: {raw}"
        )));
    }
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(PluginError::validation(format!("zip 条目路径非法: {raw}")));
    }

    let mut segments = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(PluginError::validation(format!(
                "zip 条目路径越界或含非法段: {raw}"
            )));
        }
        if segment.ends_with('.') || segment.ends_with(' ') {
            return Err(PluginError::validation(format!(
                "zip 条目名称不能以点或空格结尾: {raw}"
            )));
        }
        if is_windows_reserved_name(segment) {
            return Err(PluginError::validation(format!(
                "zip 条目使用系统保留名: {raw}"
            )));
        }
        segments.push(segment.to_string());
    }
    Ok(segments)
}

fn is_symlink_mode(mode: u32) -> bool {
    (mode & 0o170000) == 0o120000
}

fn is_special_file_mode(mode: u32) -> bool {
    let file_type = mode & 0o170000;
    file_type != 0 && file_type != 0o100000 && file_type != 0o040000
}
