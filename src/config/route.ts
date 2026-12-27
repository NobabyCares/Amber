import type { Component } from "vue";

// 静态导入（打包时全部打进主包，简单但体积大）
import Home from "@/view/Home.vue";
import ScanImport from "@/view/ScanImport.vue"; // 原 Update.vue
import TagTest from "@/view/TagTest.vue"; // 原 Tag.vue
import NodeTagTest from "@/view/NodeTagTest.vue"; // 原 NodeTag.vue
import Search from "@/view/Search.vue";
import PluginDebug from "@/view/PluginDebug.vue"; // 原 Plugin.vue
import PluginSetting from "@/view/PluginSetting.vue"; // 原 PluginUI.vue
import TiptapTest from "@/view/TiptapTest.vue"; // 原 PluginUI.vue

export interface ViewConfig {
  key: string;
  label: string;
  component: Component;
}

export const route_view: ViewConfig[] = [
  // 把主页放在第一个，方便默认加载
  { key: "Home", label: "主页", component: Home },

  // 业务页面
  { key: "Search", label: "查询", component: Search },
  { key: "ScanImport", label: "扫描导入", component: ScanImport },
  // { key: "CodeMirrorEditor", label: "编辑器", component: CodeMirrorEditor },
  { key: "TiptapTest", label: "tiptap编辑器", component: TiptapTest },

  // 测试页面
  { key: "TagTest", label: "Tag 测试", component: TagTest },
  { key: "NodeTagTest", label: "NodeTag 测试", component: NodeTagTest },

  // 插件页面
  { key: "PluginDebug", label: "插件调试", component: PluginDebug },
  { key: "PluginSettings", label: "插件设置", component: PluginSetting },
];
