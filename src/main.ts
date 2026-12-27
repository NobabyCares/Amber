import { createApp } from "vue";
import App from "./App.vue";
import { pluginRegistry } from "./plugins/plugin_registry";

async function bootstrap() {
  // ✅ 启动时拉插件清单
  await pluginRegistry.load();
  createApp(App).mount("#app");
}

bootstrap();
