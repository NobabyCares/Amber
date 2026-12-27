use super::plugin_args::PluginArgs;
use super::plugin_entry::PluginEntry;
use super::plugin_error::PluginError;
use super::plugin_manifest::PluginManifest;
use super::plugin_scanner;
use super::plugin_wasm_host::PluginWasmHost;

use log::{error, info, warn};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;

const STYLE_CSS: &str = "style.css";

pub struct PluginManager {
    host: PluginWasmHost,
    entries: RwLock<HashMap<String, PluginEntry>>,
    plugins_dir: PathBuf,
}

impl PluginManager {
    pub fn new(plugins_dir: PathBuf) -> Result<Self, PluginError> {
        let host = PluginWasmHost::new()?;
        info!(
            "PluginManager 初始化完成，插件目录: {}",
            plugins_dir.display()
        );
        Ok(Self {
            host,
            entries: RwLock::new(HashMap::new()),
            plugins_dir,
        })
    }

    /// 清空缓存并重新扫描全部插件，用于显式刷新。
    pub fn refresh(&self) -> Result<Vec<PluginManifest>, PluginError> {
        let loaded = plugin_scanner::scan_all(&self.plugins_dir)?;
        let mut manifests = Vec::with_capacity(loaded.len());

        let mut map = self.entries.write().map_err(|e| {
            error!("获取 entries 写锁失败（锁中毒）: {e}");
            PluginError::custom("PluginManager entries 写锁不可用")
        })?;

        map.clear();
        for entry in loaded {
            manifests.push(entry.manifest.clone());
            map.insert(entry.manifest.kind.clone(), entry);
        }
        info!("插件缓存已刷新，共 {} 个插件", manifests.len());
        Ok(manifests)
    }

    /// 懒加载：缓存未命中时扫描目录填充，命中则直接返回。
    fn ensure_entry(&self, kind: &str) -> Result<PluginEntry, PluginError> {
        {
            let map = self.entries.read().map_err(|e| {
                error!("获取 entries 读锁失败（锁中毒）: {e}");
                PluginError::custom("PluginManager entries 读锁不可用")
            })?;
            if let Some(entry) = map.get(kind) {
                return Ok(entry.clone());
            }
        }

        // 未命中：扫描并填充缓存
        warn!("插件 {kind} 未在缓存中，触发懒加载扫描");
        let loaded = plugin_scanner::scan_all(&self.plugins_dir)?;

        let mut map = self.entries.write().map_err(|e| {
            error!("获取 entries 写锁失败（锁中毒）: {e}");
            PluginError::custom("PluginManager entries 写锁不可用")
        })?;

        // 双重检查，避免并发下重复扫描覆盖
        if let Some(entry) = map.get(kind) {
            return Ok(entry.clone());
        }

        let count = loaded.len();
        for entry in loaded {
            map.insert(entry.manifest.kind.clone(), entry);
        }
        info!("懒加载扫描完成，缓存填充 {count} 个插件");

        map.get(kind).cloned().ok_or_else(|| {
            error!("懒加载后仍未找到插件: {kind}");
            PluginError::custom(format!("未找到插件: {kind}"))
        })
    }

    pub async fn dispatch(&self, args: &PluginArgs) -> Result<String, PluginError> {
        let entry = self.ensure_entry(&args.kind)?;

        // 根据 kind_close 校验并准备参数
        let arg_str = match (entry.manifest.kind_close, &args.payload) {
            (true, None) => None,
            (true, Some(_)) => {
                return Err(PluginError::custom("kind_close=true，handle 不接受参数"));
            }
            (false, Some(payload)) => Some(payload.clone()),
            (false, None) => {
                return Err(PluginError::custom("kind_close=false，handle 需要参数"));
            }
        };

        let wasm_path = entry_wasm_path(&entry)?;
        self.host.dispatch(&wasm_path, arg_str.as_deref()).await
    }

    pub fn get_style(&self, args: &PluginArgs) -> Result<String, PluginError> {
        let entry = self.ensure_entry(&args.kind)?;

        let css_path = entry.path.join(STYLE_CSS);
        if css_path.exists() {
            Ok(std::fs::read_to_string(&css_path)?)
        } else {
            Ok(String::new())
        }
    }
}

/// 按你的目录约定拼出 wasm 文件路径。
/// 若 entry 上已有 wasm_path() 方法，可直接替换为 entry.wasm_path()。
fn entry_wasm_path(entry: &PluginEntry) -> Result<PathBuf, PluginError> {
    let wasm_path = entry.path.join(&entry.manifest.kind).join(".wasm");
    if !wasm_path.exists() {
        error!("插件 wasm 文件不存在: {}", wasm_path.display());
        return Err(PluginError::custom(format!(
            "插件 wasm 文件不存在: {}",
            wasm_path.display()
        )));
    }
    Ok(wasm_path)
}
