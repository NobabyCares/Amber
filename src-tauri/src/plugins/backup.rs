use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use log::warn;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::error::PluginError;
use super::scan;

enum BackupEntry {
    Dir(String),
    File { arc_name: String, path: PathBuf },
}

/// 把整个 `plugins` 目录打成 zip；归档内路径带 `plugins/` 前缀，便于整体解压恢复。
/// 不跟随符号链接，跳过导入临时目录 `.import-*`。
pub(crate) fn backup_plugins(plugins_dir: &Path, target: &Path) -> Result<(), PluginError> {
    scan::ensure_plugins_dir(plugins_dir)?;

    if target.as_os_str().is_empty() {
        return Err(PluginError::validation("备份目标路径不能为空"));
    }
    let file_name = target
        .file_name()
        .ok_or_else(|| PluginError::validation("备份目标路径缺少文件名"))?;
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| PluginError::io("创建备份目标目录", parent, e))?;

    let parent_canon =
        fs::canonicalize(parent).map_err(|e| PluginError::io("解析备份目录", parent, e))?;
    let plugins_canon = fs::canonicalize(plugins_dir)
        .map_err(|e| PluginError::io("解析插件目录", plugins_dir, e))?;
    let target_abs = parent_canon.join(file_name);
    if target_abs.starts_with(&plugins_canon) {
        return Err(PluginError::validation("备份文件不能保存在插件目录内部"));
    }
    if target_abs.is_dir() {
        return Err(PluginError::validation(
            "备份目标不能是目录，请指定 zip 文件路径",
        ));
    }

    let mut entries = Vec::new();
    collect_entries(plugins_dir, "", &mut entries)?;

    let mut temp = tempfile::Builder::new()
        .prefix(".plugins-backup-")
        .suffix(".zip.tmp")
        .tempfile_in(&parent_canon)
        .map_err(|e| PluginError::io("创建备份临时文件", &parent_canon, e))?;

    {
        let mut zip = ZipWriter::new(temp.as_file_mut());
        let file_options =
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for entry in &entries {
            match entry {
                BackupEntry::Dir(arc_name) => {
                    zip.add_directory(arc_name.as_str(), file_options)
                        .map_err(|e| {
                            PluginError::external(format!("写入备份目录失败（{arc_name}）: {e}"))
                        })?;
                }
                BackupEntry::File { arc_name, path } => {
                    zip.start_file(arc_name.as_str(), file_options)
                        .map_err(|e| {
                            PluginError::external(format!("写入备份文件失败（{arc_name}）: {e}"))
                        })?;
                    let mut file =
                        File::open(path).map_err(|e| PluginError::io("读取待备份文件", path, e))?;
                    let mut buf = [0u8; 64 * 1024];
                    loop {
                        let read = file
                            .read(&mut buf)
                            .map_err(|e| PluginError::io("读取待备份文件", path, e))?;
                        if read == 0 {
                            break;
                        }
                        zip.write_all(&buf[..read])
                            .map_err(|e| PluginError::io("写入备份压缩包", &target_abs, e))?;
                    }
                }
            }
        }
        zip.finish()
            .map_err(|e| PluginError::external(format!("完成备份压缩包失败: {e}")))?;
    }

    temp.as_file()
        .sync_all()
        .map_err(|e| PluginError::io("刷盘备份文件", &target_abs, e))?;
    temp.persist(&target_abs)
        .map_err(|e| PluginError::io("保存备份文件", &target_abs, e.error))?;

    Ok(())
}

fn collect_entries(dir: &Path, rel: &str, out: &mut Vec<BackupEntry>) -> Result<(), PluginError> {
    let read_dir = fs::read_dir(dir).map_err(|e| PluginError::io("遍历待备份目录", dir, e))?;
    let mut entries: Vec<(String, PathBuf, fs::FileType)> = Vec::new();
    for entry in read_dir {
        let entry = entry.map_err(|e| PluginError::io("读取待备份目录条目", dir, e))?;
        let file_type = entry
            .file_type()
            .map_err(|e| PluginError::io("读取待备份条目类型", &entry.path(), e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if rel.is_empty() && (name.starts_with(".import-") || name.starts_with(".plugins-backup-"))
        {
            continue;
        }
        entries.push((name, entry.path(), file_type));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    for (name, path, file_type) in entries {
        if file_type.is_symlink() {
            warn!("备份跳过符号链接: {}", path.display());
            continue;
        }
        let arc_rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let arc_name = format!("plugins/{arc_rel}");
        if file_type.is_dir() {
            out.push(BackupEntry::Dir(arc_name));
            collect_entries(&path, &arc_rel, out)?;
        } else if file_type.is_file() {
            out.push(BackupEntry::File { arc_name, path });
        } else {
            warn!("备份跳过特殊文件: {}", path.display());
        }
    }
    Ok(())
}
