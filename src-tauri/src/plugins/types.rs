use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::manifest::PluginManifest;

/// 调用插件时的参数。
///
/// - `index`：可选插件编号；不传时默认选择该 `kind` 下编号最小的**有效**实例。
/// - `kind`：插件类型（目录名与 `<kind>.wasm` 前缀）。
/// - `content`：`kind_close=false` 时原样传给 `handle` 的标签内容；`kind_close=true` 时忽略。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginArgs {
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub content: String,
}

/// dispatch 返回给前端的对象；html 由前端再清洗，css 写入 Shadow DOM 的 style。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DispatchResult {
    pub html: String,
    pub css: String,
}

/// 插件实例列表项（包含损坏状态，供前端展示）。
#[derive(Debug, Clone, Serialize)]
pub struct PluginInfo {
    pub index: u32,
    pub kind: String,
    pub manifest: Option<PluginManifest>,
    pub valid: bool,
    pub error: Option<String>,
}

/// 插件运行时限制；默认值写入 docs/plugin.md，测试可通过 `with_config` 缩短超时。
#[derive(Debug, Clone)]
pub struct PluginConfig {
    /// 单次 `handle` 调用（含实例化）超时，默认 5 秒。
    pub call_timeout: Duration,
    /// 每个 Store 的线性内存上限，默认 64 MiB。
    pub max_memory_bytes: usize,
    /// `handle` 返回 HTML 的字节上限，默认 2 MiB。
    pub max_output_bytes: usize,
    /// `kind_close=false` 时传入标签内容的字节上限，默认 10 MiB。
    pub max_input_bytes: usize,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            call_timeout: Duration::from_secs(5),
            max_memory_bytes: 64 * 1024 * 1024,
            max_output_bytes: 2 * 1024 * 1024,
            max_input_bytes: 10 * 1024 * 1024,
        }
    }
}
