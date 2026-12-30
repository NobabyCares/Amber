import { createRouter, createWebHashHistory } from "vue-router";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/library" },
    {
      path: "/library/:nodeId?",
      name: "library",
      component: () => import("@/views/LibraryView.vue"),
    },
    {
      path: "/tags/:tagId?",
      name: "tags",
      component: () => import("@/views/TagsView.vue"),
    },
    {
      path: "/search",
      name: "search",
      component: () => import("@/views/SearchView.vue"),
    },
    {
      path: "/notes/:id?",
      name: "notes",
      component: () => import("@/views/NoteView.vue"),
    },
    {
      path: "/settings",
      name: "settings",
      component: () => import("@/views/SettingsView.vue"),
    },
    {
      path: "/plugins",
      name: "plugins",
      component: () => import("@/views/PluginsView.vue"),
    },
    {
      path: "/plugin-ui/:kind/:index",
      name: "plugin-ui",
      component: () => import("@/views/PluginUiView.vue"),
    },
    { path: "/:pathMatch(.*)*", redirect: "/library" },
  ],
});

export default router;
