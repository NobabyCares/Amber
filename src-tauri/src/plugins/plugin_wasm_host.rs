use std::path::Path;

use log::{error, info};
use wasmtime::component::{Component, Linker, ResourceTable};
use wasmtime::{Engine, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

use super::plugin_error::PluginError;

const HANDLE: &str = "handle";
/// p2 下 Store 的宿主状态：WasiCtx + ResourceTable
pub struct HostState {
    pub ctx: WasiCtx,
    pub table: ResourceTable,
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.ctx,
            table: &mut self.table,
        }
    }
}

pub struct PluginWasmHost {
    engine: Engine,
}

impl PluginWasmHost {
    pub fn new() -> Result<Self, PluginError> {
        let mut config = Config::new();
        config.async_support(true);

        let engine = Engine::new(&config).map_err(|e| {
            error!("创建 Wasmtime Engine 失败: {e}");
            PluginError::custom(format!("创建 Wasmtime Engine 失败: {e}"))
        })?;

        info!("Wasmtime Engine 创建成功");
        Ok(Self { engine })
    }

    ///执行wasm地方，不关注其他，只关注路径和参数
    pub async fn dispatch(
        &self,
        wasm_path: &Path,
        args: Option<&[u8]>,
    ) -> Result<String, PluginError> {
        // 1. 加载组件（不是 Module）
        let component = Component::from_file(&self.engine, wasm_path)?;

        let parent = wasm_path
            .parent()
            .ok_or_else(|| PluginError::custom("wasm_path 无父目录"))?;

        // 3. 构造 WasiCtx（p2 用 build()，不是 build_p1()）
        let mut wasi_builder = WasiCtxBuilder::new();

        wasi_builder.preopened_dir(
            parent,
            ".",
            wasmtime_wasi::FsPerms::ReadWrite, // 目录+文件统一权限
        )?;

        let state = HostState {
            ctx: wasi_builder.build(),
            table: ResourceTable::new(),
        };
        let mut store = Store::new(&self.engine, state);

        // 4. 建 component Linker 并挂 WASI p2
        let mut linker: Linker<HostState> = Linker::new(&self.engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;

        // 5. 实例化组件
        let instance = linker.instantiate_async(&mut store, &component).await?;

        let func = instance
            .get_func(&mut store, HANDLE)
            .ok_or_else(|| PluginError::custom("组件未导出 handle 函数"))?;

        // 2. 按参数分派调用
        let mut results = [wasmtime::component::Val::String(String::new())];
        match args {
            None => {
                // () -> string
                func.call_async(&mut store, &[], &mut results).await?;
            }
            Some(s) => {
                let s = String::from_utf8_lossy(s).into_owned();
                func.call_async(&mut store, &[Val::String(s)], &mut results)
                    .await?;
            }
        };

        match results.into_iter().next() {
            Some(wasmtime::component::Val::String(s)) => Ok(s),
            _ => Err(PluginError::custom("handle 返回值不是 string")),
        }
    }
}
