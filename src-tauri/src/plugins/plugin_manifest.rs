use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: Option<String>,
    pub description: Option<String>,
    // 标签名，如 <hello_wasm /> 对应 kind="hello_wasm"
    pub kind: String,
    // wasm 文件名（相对插件目录）
    pub entry: String,
    // 是否闭合,针对<xxx/>(true),<xx></xx>(false)
    pub kind_close: bool,
}
