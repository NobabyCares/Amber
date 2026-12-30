use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use log::{info, warn};
use wasmtime::component::types::{ComponentItem, Type};
use wasmtime::component::{Component, ComponentExportIndex, Linker, ResourceTable, Val};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder, Trap};
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

use super::error::PluginError;
use super::manifest::{self, PluginManifest};
use super::types::PluginConfig;

pub(crate) const API_EXPORT: &str = "hello:wasm/api";
pub(crate) const HANDLE_EXPORT: &str = "handle";

/// epoch 中断线程的推进间隔；超时精度约为 1 个 tick（20ms）。
const EPOCH_TICK: Duration = Duration::from_millis(20);
const MAX_TABLE_ELEMENTS: usize = 100_000;
const MAX_INSTANCES: usize = 20;
const MAX_TABLES: usize = 20;
const MAX_MEMORIES: usize = 4;

/// 编译并校验过导出接口/签名的组件。
#[derive(Debug)]
pub(crate) struct CompiledPlugin {
    component: Component,
    handle_index: ComponentExportIndex,
}

struct HostState {
    ctx: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.ctx,
            table: &mut self.table,
        }
    }
}

/// 负责 WASM Engine、epoch 超时推进与单次调用隔离。
pub(crate) struct WasmHost {
    engine: Engine,
    ticker_stop: Arc<AtomicBool>,
    ticker: Option<JoinHandle<()>>,
}

impl WasmHost {
    pub(crate) fn new() -> Result<Self, PluginError> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        config.wasm_component_model(true);

        let engine = Engine::new(&config)
            .map_err(|e| PluginError::external(format!("创建 WASM 引擎失败: {e}")))?;

        let ticker_stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = ticker_stop.clone();
        let engine_for_ticker = engine.clone();
        let ticker = thread::Builder::new()
            .name("plugin-epoch-ticker".to_string())
            .spawn(move || {
                while !stop_for_thread.load(Ordering::Relaxed) {
                    thread::sleep(EPOCH_TICK);
                    engine_for_ticker.increment_epoch();
                }
            })
            .map_err(|e| PluginError::external(format!("启动 WASM 超时线程失败: {e}")))?;

        info!("WASM 插件宿主引擎初始化完成");
        Ok(Self {
            engine,
            ticker_stop,
            ticker: Some(ticker),
        })
    }

    pub(crate) fn engine(&self) -> &Engine {
        &self.engine
    }

    /// 实例化并调用 `hello:wasm/api#handle`。每次调用新建 Store 与 WASI 上下文，彼此隔离。
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn dispatch(
        &self,
        compiled: &CompiledPlugin,
        manifest: &PluginManifest,
        plugin_root: &Path,
        input: &str,
        config: &PluginConfig,
    ) -> Result<String, PluginError> {
        if !manifest.kind_close && input.len() > config.max_input_bytes {
            return Err(PluginError::validation(format!(
                "标签内容过大（{} 字节，上限 {} 字节）",
                input.len(),
                config.max_input_bytes
            )));
        }

        let root_canon = tokio::fs::canonicalize(plugin_root)
            .await
            .map_err(|e| PluginError::io("定位插件目录", plugin_root, e))?;

        let mut wasi_builder = WasiCtxBuilder::new();
        // 只把插件自身目录 preopen 为 "."，可读写改；不开启网络、不继承环境变量/参数
        wasi_builder
            .preopened_dir(&root_canon, ".", FsPerms::ReadWrite)
            .map_err(|e| PluginError::external(format!("挂载插件目录失败: {e}")))?;

        let limits = StoreLimitsBuilder::new()
            .memory_size(config.max_memory_bytes)
            .table_elements(MAX_TABLE_ELEMENTS)
            .instances(MAX_INSTANCES)
            .tables(MAX_TABLES)
            .memories(MAX_MEMORIES)
            .build();
        let state = HostState {
            ctx: wasi_builder.build(),
            table: ResourceTable::new(),
            limits,
        };
        let mut store = Store::new(&self.engine, state);
        store.limiter(|state| &mut state.limits);

        // 以 epoch tick 计算 deadline，外加 tokio timeout 兜底异步等待
        let tick_ms = EPOCH_TICK.as_millis() as u64;
        let timeout_ms = config.call_timeout.as_millis().max(1) as u64;
        let ticks = timeout_ms.div_ceil(tick_ms).max(1) + 1;
        store.set_epoch_deadline(ticks);

        let timeout = config.call_timeout;
        let call = async {
            let mut linker: Linker<HostState> = Linker::new(&self.engine);
            wasmtime_wasi::p2::add_to_linker_async(&mut linker)
                .map_err(|e| PluginError::external(format!("挂载 WASI 接口失败: {e}")))?;

            let instance = linker
                .instantiate_async(&mut store, &compiled.component)
                .await
                .map_err(|e| PluginError::external(format!("WASM 实例化失败: {e}")))?;

            let func = instance
                .get_func(&mut store, compiled.handle_index)
                .ok_or_else(|| PluginError::validation("WASM 缺少 handle 导出函数"))?;

            let mut results = [Val::String(String::new())];
            let call_result = if manifest.kind_close {
                func.call_async(&mut store, &[], &mut results).await
            } else {
                func.call_async(&mut store, &[Val::String(input.to_string())], &mut results)
                    .await
            };
            call_result.map_err(|e| map_call_error(e, timeout))?;

            match results.into_iter().next() {
                Some(Val::String(html)) => {
                    if html.len() > config.max_output_bytes {
                        return Err(PluginError::external(format!(
                            "插件输出过大（{} 字节，上限 {} 字节）",
                            html.len(),
                            config.max_output_bytes
                        )));
                    }
                    Ok(html)
                }
                _ => Err(PluginError::external("handle 返回值不是 string")),
            }
        };

        tokio::time::timeout(timeout, call)
            .await
            .map_err(|_| timeout_error(timeout))?
    }
}

impl Drop for WasmHost {
    fn drop(&mut self) {
        self.ticker_stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.ticker.take()
            && handle.join().is_err()
        {
            warn!("WASM 超时线程异常退出");
        }
    }
}

fn timeout_error(timeout: Duration) -> PluginError {
    PluginError::timeout(format!("执行超过 {} 毫秒", timeout.as_millis()))
}

fn map_call_error(err: wasmtime::Error, timeout: Duration) -> PluginError {
    if let Some(Trap::Interrupt) = err.downcast_ref::<Trap>() {
        return timeout_error(timeout);
    }
    PluginError::external(format!("WASM 执行失败: {err}"))
}

/// 在导入/刷新阶段编译 WASM 并校验导出接口与签名，不等到调用时才发现契约不符。
pub(crate) fn compile_component(
    engine: &Engine,
    plugin_root: &Path,
    manifest: &PluginManifest,
) -> Result<CompiledPlugin, PluginError> {
    let wasm_path = manifest::wasm_path_checked(plugin_root, manifest)?;
    let component = Component::from_file(engine, &wasm_path).map_err(|e| {
        PluginError::validation(format!("WASM 编译失败（{}）: {e}", wasm_path.display()))
    })?;

    let component_type = component.component_type();
    let api = component_type
        .get_export(engine, API_EXPORT)
        .ok_or_else(|| PluginError::validation(format!("WASM 缺少导出接口 {API_EXPORT}")))?;
    let ComponentItem::ComponentInstance(api_instance) = api.ty else {
        return Err(PluginError::validation(format!(
            "WASM 导出 {API_EXPORT} 不是接口实例"
        )));
    };
    let handle = api_instance
        .get_export(engine, HANDLE_EXPORT)
        .ok_or_else(|| {
            PluginError::validation(format!(
                "WASM 接口 {API_EXPORT} 缺少导出函数 {HANDLE_EXPORT}"
            ))
        })?;
    let ComponentItem::ComponentFunc(func) = handle.ty else {
        return Err(PluginError::validation(format!(
            "WASM 导出 {API_EXPORT}#{HANDLE_EXPORT} 不是函数"
        )));
    };

    let params: Vec<Type> = func.params().map(|(_, ty)| ty).collect();
    let results: Vec<Type> = func.results().collect();

    let params_ok = if manifest.kind_close {
        params.is_empty()
    } else {
        params.len() == 1 && params[0] == Type::String
    };
    if !params_ok {
        let expected = if manifest.kind_close {
            "()"
        } else {
            "(string)"
        };
        return Err(PluginError::validation(format!(
            "WASM handle 函数参数签名不符合契约：kind_close={} 需要 {expected}，实际为 ({})",
            manifest.kind_close,
            format_types(&params)
        )));
    }
    if results.len() != 1 || results[0] != Type::String {
        return Err(PluginError::validation(format!(
            "WASM handle 函数返回值签名不符合契约：需要 string，实际为 ({})",
            format_types(&results)
        )));
    }

    let api_index = component
        .get_export_index(None, API_EXPORT)
        .ok_or_else(|| PluginError::validation(format!("WASM 缺少导出接口 {API_EXPORT}")))?;
    let handle_index = component
        .get_export_index(Some(&api_index), HANDLE_EXPORT)
        .ok_or_else(|| {
            PluginError::validation(format!(
                "WASM 接口 {API_EXPORT} 缺少导出函数 {HANDLE_EXPORT}"
            ))
        })?;

    Ok(CompiledPlugin {
        component,
        handle_index,
    })
}

fn format_types(types: &[Type]) -> String {
    types
        .iter()
        .map(|ty| format!("{ty:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}
