use serde::{Deserialize, Serialize};

/// 标签解析后的参数，传给 wasm 的 `handle`。
///
/// 宿主只负责两件事：
/// - `kind`：调哪个插件
/// - `content`：标签之间的**原始文本**（不解析内部结构）
///
/// 内部子标签（如 `<path>...</path>`）的解析是**插件自己的事**，
/// 宿主不关心、不校验、不拆分。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginArgs {
    /// 插件标识，如 "hello_wasm_para"
    pub kind: String,

    /// 标签之间的原始内容。
    /// - 单标签 `<xxx />`：空串
    /// - 成对标签 `<xxx><path>bbb</path>asdasd</xxx>`：`"<path>bbb</path>asdasd"`（原样）
    #[serde(default)]
    pub content: String,
}
