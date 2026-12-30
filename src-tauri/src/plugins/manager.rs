use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use log::{info, warn};
use tokio::io::AsyncReadExt;

use super::backup;
use super::error::PluginError;
use super::manifest::{self, STYLE_FILE, UI_INDEX};
use super::scan::{self, PluginRecord, RecordStatus};
use super::types::{DispatchResult, PluginArgs, PluginConfig, PluginInfo};
use super::wasm_host::{self, CompiledPlugin, WasmHost};
use super::zip_import;
use crate::utils::plugin_ui_protocol;

/// 样式文件体积上限 1 MiB（每次读取最新内容，不缓存）
const MAX_STYLE_BYTES: u64 = 1024 * 1024;

/// 插件生命周期管理器：
/// - 启动只扫描目录/manifest，WASM 按需编译并缓存；
/// - 导入与刷新时编译并校验导出/签名，失败标记 Damaged；
/// - 同一 `kind` 的实例通过编号目录区分，默认选择编号最小的有效实例。
pub(crate) struct PluginManager {
    plugins_dir: PathBuf,
    host: WasmHost,
    entries: RwLock<Vec<PluginRecord>>,
    components: RwLock<HashMap<PathBuf, Arc<CompiledPlugin>>>,
    mutation_lock: Mutex<()>,
    generation: AtomicU64,
    config: PluginConfig,
}

impl PluginManager {
    pub(crate) fn new(plugins_dir: PathBuf) -> Result<Self, PluginError> {
        Self::with_config(plugins_dir, PluginConfig::default())
    }

    pub(crate) fn with_config(
        plugins_dir: PathBuf,
        config: PluginConfig,
    ) -> Result<Self, PluginError> {
        scan::ensure_plugins_dir(&plugins_dir)?;
        let host = WasmHost::new()?;
        info!(
            "PluginManager 初始化完成，插件目录: {}",
            plugins_dir.display()
        );
        Ok(Self {
            plugins_dir,
            host,
            entries: RwLock::new(Vec::new()),
            components: RwLock::new(HashMap::new()),
            mutation_lock: Mutex::new(()),
            generation: AtomicU64::new(0),
            config,
        })
    }

    fn lock_mutations(&self) -> Result<std::sync::MutexGuard<'_, ()>, PluginError> {
        self.mutation_lock
            .lock()
            .map_err(|_| PluginError::external("插件操作锁不可用"))
    }

    fn read_entries(&self) -> Result<Vec<PluginRecord>, PluginError> {
        self.entries
            .read()
            .map(|guard| guard.clone())
            .map_err(|_| PluginError::external("插件注册表读锁不可用"))
    }

    /// 启动扫描：只读取编号目录、manifest 与核心文件是否存在，不编译 WASM。
    pub(crate) fn initial_scan(&self) -> Result<Vec<PluginInfo>, PluginError> {
        let _guard = self.lock_mutations()?;
        let records = scan::scan_records(&self.plugins_dir)?;
        let infos = records.iter().map(PluginRecord::info).collect();
        let count = records.len();
        *self
            .entries
            .write()
            .map_err(|_| PluginError::external("插件注册表写锁不可用"))? = records;
        self.components
            .write()
            .map_err(|_| PluginError::external("插件组件缓存写锁不可用"))?
            .clear();
        self.generation.fetch_add(1, Ordering::SeqCst);
        info!("插件初始扫描完成，共 {count} 个实例");
        Ok(infos)
    }

    pub(crate) fn list(&self) -> Result<Vec<PluginInfo>, PluginError> {
        Ok(self
            .read_entries()?
            .iter()
            .map(PluginRecord::info)
            .collect())
    }

    /// 刷新：重新读取目录/manifest，并编译校验每个有效实例的 WASM；失败的标记为损坏。
    pub(crate) fn refresh(&self) -> Result<Vec<PluginInfo>, PluginError> {
        let _guard = self.lock_mutations()?;
        let mut records = scan::scan_records(&self.plugins_dir)?;
        let mut compiled_map = HashMap::new();

        for record in &mut records {
            if !record.is_valid() {
                continue;
            }
            let Some(manifest) = record.manifest.clone() else {
                record.status = RecordStatus::Damaged("缺少 manifest".to_string());
                continue;
            };
            match wasm_host::compile_component(self.host.engine(), &record.root, &manifest) {
                Ok(compiled) => {
                    compiled_map.insert(record.root.clone(), Arc::new(compiled));
                }
                Err(e) => {
                    let reason = e.to_string();
                    warn!(
                        "插件 {}（编号 {}）刷新校验失败: {reason}",
                        record.kind, record.index
                    );
                    record.status = RecordStatus::Damaged(reason);
                }
            }
        }

        let infos = records.iter().map(PluginRecord::info).collect();
        let valid_count = records.iter().filter(|r| r.is_valid()).count();
        *self
            .entries
            .write()
            .map_err(|_| PluginError::external("插件注册表写锁不可用"))? = records;
        *self
            .components
            .write()
            .map_err(|_| PluginError::external("插件组件缓存写锁不可用"))? = compiled_map;
        self.generation.fetch_add(1, Ordering::SeqCst);
        info!("插件刷新完成，共 {valid_count} 个有效实例");
        Ok(infos)
    }

    /// 导入 zip：解压到临时目录，校验 manifest/WASM/签名后替换同 kind 或分配新编号。
    pub(crate) fn import_zip(&self, zip_path: &Path) -> Result<PluginInfo, PluginError> {
        let _guard = self.lock_mutations()?;
        let outcome = zip_import::import_zip(&self.plugins_dir, zip_path, self.host.engine())?;
        let new_record = outcome.record.clone();
        let new_root = new_record.root.clone();
        let new_kind = new_record.kind.clone();

        {
            let mut entries = self
                .entries
                .write()
                .map_err(|_| PluginError::external("插件注册表写锁不可用"))?;
            entries.retain(|record| {
                record.kind != new_kind && !outcome.removed_roots.contains(&record.root)
            });
            entries.push(new_record.clone());
            entries.sort_by(|a, b| (a.index, &a.kind).cmp(&(b.index, &b.kind)));
        }
        {
            let mut components = self
                .components
                .write()
                .map_err(|_| PluginError::external("插件组件缓存写锁不可用"))?;
            components.retain(|root, _| {
                root != &new_root
                    && root != &new_record.root
                    && !outcome.removed_roots.contains(root)
            });
            components.insert(new_root, outcome.compiled);
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(new_record.info())
    }

    /// 根据 kind + 可选编号选出目标实例；未指定编号时取编号最小的有效实例。
    fn select_record(&self, kind: &str, index: Option<u32>) -> Result<PluginRecord, PluginError> {
        let records = self.read_entries()?;
        if let Some(index) = index {
            let at_index: Vec<&PluginRecord> = records
                .iter()
                .filter(|record| record.index == index)
                .collect();
            if at_index.is_empty() {
                return Err(PluginError::not_found(format!(
                    "未找到编号为 {index} 的插件"
                )));
            }
            let found = at_index
                .into_iter()
                .find(|record| record.matches_kind(kind))
                .ok_or_else(|| {
                    PluginError::not_found(format!("编号 {index} 的插件类型不是 {kind}"))
                })?;
            ensure_usable(found)
        } else {
            let mut matching: Vec<&PluginRecord> = records
                .iter()
                .filter(|record| record.matches_kind(kind))
                .collect();
            if matching.is_empty() {
                return Err(PluginError::not_found(format!("未找到插件: {kind}")));
            }
            matching.sort_by_key(|record| record.index);
            if let Some(valid) = matching.iter().find(|record| record.is_valid()) {
                return Ok((*valid).clone());
            }
            let first = matching[0];
            Err(PluginError::validation(format!(
                "插件 {kind}（编号 {}）已损坏: {}",
                first.index,
                first.error().unwrap_or_else(|| "未知错误".to_string())
            )))
        }
    }

    fn mark_damaged(&self, root: &Path, reason: String) {
        if let Ok(mut entries) = self.entries.write() {
            for record in entries.iter_mut() {
                if record.root == root {
                    record.status = RecordStatus::Damaged(reason.clone());
                }
            }
        } else {
            warn!("标记插件损坏状态失败：插件注册表写锁不可用");
        }
        if let Ok(mut components) = self.components.write() {
            components.remove(root);
        } else {
            warn!("移除损坏插件组件缓存失败：缓存写锁不可用");
        }
    }

    /// 懒加载：缓存命中直接复用 Component；未命中在 blocking 线程编译并校验。
    async fn compiled_for(
        &self,
        record: &PluginRecord,
        manifest: &manifest::PluginManifest,
    ) -> Result<Arc<CompiledPlugin>, PluginError> {
        {
            let components = self
                .components
                .read()
                .map_err(|_| PluginError::external("插件组件缓存读锁不可用"))?;
            if let Some(compiled) = components.get(&record.root).cloned() {
                return Ok(compiled);
            }
        }

        let generation = self.generation.load(Ordering::SeqCst);
        let engine = self.host.engine().clone();
        let root = record.root.clone();
        let manifest_clone = manifest.clone();
        let compile_result = tokio::task::spawn_blocking(move || {
            wasm_host::compile_component(&engine, &root, &manifest_clone)
        })
        .await
        .map_err(|e| PluginError::external(format!("编译插件任务失败: {e}")))?;

        match compile_result {
            Ok(compiled) => {
                let compiled = Arc::new(compiled);
                if self.generation.load(Ordering::SeqCst) == generation {
                    self.components
                        .write()
                        .map_err(|_| PluginError::external("插件组件缓存写锁不可用"))?
                        .insert(record.root.clone(), compiled.clone());
                }
                Ok(compiled)
            }
            Err(e) => {
                if self.generation.load(Ordering::SeqCst) == generation {
                    self.mark_damaged(&record.root, e.to_string());
                }
                Err(e)
            }
        }
    }

    /// 调用 `handle` 并返回 `{ html, css }`；每次调用都会创建全新 Store 与 WASI 上下文。
    pub(crate) async fn dispatch(&self, args: &PluginArgs) -> Result<DispatchResult, PluginError> {
        let record = self.select_record(&args.kind, args.index)?;
        let manifest = record.manifest.clone().ok_or_else(|| {
            PluginError::validation(format!("插件 {} 缺少有效 manifest", args.kind))
        })?;
        let compiled = self.compiled_for(&record, &manifest).await?;
        let css = self.read_or_create_style(&record.root).await?;
        let html = self
            .host
            .dispatch(
                &compiled,
                &manifest,
                &record.root,
                &args.content,
                &self.config,
            )
            .await?;
        Ok(DispatchResult { html, css })
    }

    /// 每次读取最新 style.css；文件缺失时创建空文件并返回空串。
    pub(crate) async fn get_style(&self, args: &PluginArgs) -> Result<String, PluginError> {
        let record = self.select_record(&args.kind, args.index)?;
        self.read_or_create_style(&record.root).await
    }

    async fn read_or_create_style(&self, plugin_root: &Path) -> Result<String, PluginError> {
        let style_path = plugin_root.join(STYLE_FILE);
        match tokio::fs::symlink_metadata(&style_path).await {
            Ok(meta) => {
                let content = read_style_checked(&style_path, &meta).await?;
                Ok(content)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                match tokio::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&style_path)
                    .await
                {
                    Ok(_) => Ok(String::new()),
                    Err(create_err) if create_err.kind() == std::io::ErrorKind::AlreadyExists => {
                        let meta = tokio::fs::symlink_metadata(&style_path)
                            .await
                            .map_err(|e| PluginError::io("读取插件样式", &style_path, e))?;
                        read_style_checked(&style_path, &meta).await
                    }
                    Err(create_err) => {
                        Err(PluginError::io("创建插件样式", &style_path, create_err))
                    }
                }
            }
            Err(e) => Err(PluginError::io("读取插件样式", &style_path, e)),
        }
    }

    /// 生成插件独立 UI 的 iframe 地址；ui:false 或缺少 ui/index.html 时返回中文错误。
    pub(crate) async fn ui_url(
        &self,
        kind: &str,
        index: Option<u32>,
    ) -> Result<String, PluginError> {
        let record = self.select_record(kind, index)?;
        let manifest = record
            .manifest
            .clone()
            .ok_or_else(|| PluginError::validation(format!("插件 {kind} 缺少有效 manifest")))?;
        if !manifest.ui {
            return Err(PluginError::validation(format!(
                "插件 {} 未启用 UI",
                manifest.kind
            )));
        }
        let plugin_root_canon = tokio::fs::canonicalize(&record.root)
            .await
            .map_err(|e| PluginError::io("定位插件目录", &record.root, e))?;
        let ui_root = record.root.join(manifest::UI_DIR);
        let ui_root_canon = tokio::fs::canonicalize(&ui_root).await.map_err(|_| {
            PluginError::validation(format!(
                "插件 {} 缺少 {} 目录",
                manifest.kind,
                manifest::UI_DIR
            ))
        })?;
        if !ui_root_canon.starts_with(&plugin_root_canon) {
            return Err(PluginError::validation(format!(
                "插件 {} 的 {} 目录越界或为符号链接",
                manifest.kind,
                manifest::UI_DIR
            )));
        }
        let entry_path = ui_root_canon.join(UI_INDEX);
        let entry_canon = tokio::fs::canonicalize(&entry_path).await.map_err(|_| {
            PluginError::validation(format!(
                "插件 {} 缺少 UI 入口 {}/{}",
                manifest.kind,
                manifest::UI_DIR,
                UI_INDEX
            ))
        })?;
        let meta = tokio::fs::metadata(&entry_canon)
            .await
            .map_err(|e| PluginError::io("检查插件 UI 入口", &entry_canon, e))?;
        if !entry_canon.starts_with(&ui_root_canon) || !meta.is_file() {
            return Err(PluginError::validation(format!(
                "插件 {} 的 UI 入口不合法",
                manifest.kind
            )));
        }
        Ok(plugin_ui_protocol::ui_entry_url(
            record.index,
            &manifest.kind,
        ))
    }

    /// 手动备份：把整个 plugins 目录打成 zip 到前端选择的路径（不做恢复）。
    pub(crate) fn backup_plugins(&self, target: &Path) -> Result<String, PluginError> {
        let _guard = self.lock_mutations()?;
        backup::backup_plugins(&self.plugins_dir, target)?;
        Ok(target.to_string_lossy().into_owned())
    }
}

fn ensure_usable(record: &PluginRecord) -> Result<PluginRecord, PluginError> {
    if record.is_valid() {
        Ok(record.clone())
    } else {
        Err(PluginError::validation(format!(
            "插件 {}（编号 {}）已损坏: {}",
            record.kind,
            record.index,
            record.error().unwrap_or_else(|| "未知错误".to_string())
        )))
    }
}

async fn read_style_checked(
    style_path: &Path,
    meta: &std::fs::Metadata,
) -> Result<String, PluginError> {
    if meta.file_type().is_symlink() {
        return Err(PluginError::validation("插件 style.css 不能是符号链接"));
    }
    if !meta.is_file() {
        return Err(PluginError::validation("插件 style.css 不是普通文件"));
    }
    if meta.len() > MAX_STYLE_BYTES {
        return Err(PluginError::validation(format!(
            "插件 style.css 过大（{} 字节，上限 {MAX_STYLE_BYTES} 字节）",
            meta.len()
        )));
    }
    let mut file = tokio::fs::File::open(style_path)
        .await
        .map_err(|e| PluginError::io("打开插件样式", style_path, e))?;
    let mut content = String::new();
    file.read_to_string(&mut content)
        .await
        .map_err(|e| PluginError::io("读取插件样式", style_path, e))?;
    Ok(content)
}
