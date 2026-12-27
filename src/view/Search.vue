<script setup lang="ts">
import { ref } from "vue";
import { nodeApi, storeHouseApi } from "@/api";
import type { Node, StoreHouse, NodeQuery, StoreHouseQuery } from "@/types";

type QueryType = "node" | "store_house";

const queryType = ref<QueryType>("node");
const idInput = ref<number | null>(null);
const keyword = ref("");
const error = ref<string | null>(null);

const nodeResults = ref<Node[]>([]);
const shResults = ref<StoreHouse[]>([]);

function clearResults() {
  error.value = null;
  nodeResults.value = [];
  shResults.value = [];
}

async function searchById() {
  clearResults();
  if (idInput.value === null) return;

  try {
    if (queryType.value === "node") {
      const q: NodeQuery = { id: idInput.value };
      nodeResults.value = await nodeApi.searchNodes(q);
    } else {
      const q: StoreHouseQuery = { id: idInput.value };
      shResults.value = await storeHouseApi.searchStoreHouse(q);
    }
  } catch (e) {
    error.value = String(e);
  }
}

async function searchByKeyword() {
  clearResults();
  if (!keyword.value.trim()) return;

  try {
    if (queryType.value === "node") {
      const q: NodeQuery = { keyword: keyword.value.trim(), limit: 50 };
      nodeResults.value = await nodeApi.searchNodes(q);
    } else {
      const q: StoreHouseQuery = { name: keyword.value.trim(), limit: 50 };
      shResults.value = await storeHouseApi.searchStoreHouse(q);
    }
  } catch (e) {
    error.value = String(e);
  }
}
</script>

<template>
  <main style="padding: 20px; font-family: sans-serif">
    <h1>查询</h1>

    <div style="display: flex; gap: 8px; margin-bottom: 12px">
      <button
        @click="
          queryType = 'node';
          clearResults();
        "
        :style="{
          border: queryType === 'node' ? '2px solid #396cd8' : '1px solid #ccc',
          background: queryType === 'node' ? '#e8f0ff' : 'transparent',
        }"
      >
        Node
      </button>
      <button
        @click="
          queryType = 'store_house';
          clearResults();
        "
        :style="{
          border:
            queryType === 'store_house'
              ? '2px solid #396cd8'
              : '1px solid #ccc',
          background: queryType === 'store_house' ? '#e8f0ff' : 'transparent',
        }"
      >
        StoreHouse
      </button>
    </div>

    <div
      style="display: flex; flex-direction: column; gap: 8px; max-width: 700px"
    >
      <div>
        <label>
          ID
          <input v-model.number="idInput" type="number" placeholder="输入 id" />
        </label>
        <button @click="searchById">按 ID 查</button>
      </div>

      <div>
        <label>
          关键字
          <input
            v-model="keyword"
            placeholder="name 或 path"
            @keyup.enter="searchByKeyword"
          />
        </label>
        <button @click="searchByKeyword">搜索</button>
      </div>
    </div>

    <p v-if="error" style="color: red">错误：{{ error }}</p>

    <!-- Node 结果 -->
    <template v-if="queryType === 'node'">
      <p v-if="nodeResults.length">共 {{ nodeResults.length }} 条</p>
      <table
        v-if="nodeResults.length"
        border="1"
        cellpadding="6"
        style="border-collapse: collapse; margin-top: 10px"
      >
        <thead>
          <tr>
            <th>id</th>
            <th>name</th>
            <th>path</th>
            <th>file_type</th>
            <th>crate_time</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="n in nodeResults" :key="n.id">
            <td>{{ n.id }}</td>
            <td>{{ n.name }}</td>
            <td>{{ n.path }}</td>
            <td>{{ n.file_type }}</td>
            <td>{{ new Date(n.crate_time).toLocaleString() }}</td>
          </tr>
        </tbody>
      </table>
    </template>

    <!-- StoreHouse 结果 -->
    <template v-else>
      <p v-if="shResults.length">共 {{ shResults.length }} 条</p>
      <table
        v-if="shResults.length"
        border="1"
        cellpadding="6"
        style="border-collapse: collapse; margin-top: 10px"
      >
        <thead>
          <tr>
            <th>id</th>
            <th>name</th>
            <th>path</th>
            <th>count</th>
            <th>crate_time</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="s in shResults" :key="s.id">
            <td>{{ s.id }}</td>
            <td>{{ s.name }}</td>
            <td>{{ s.path.join(", ") }}</td>
            <td>{{ s.count }}</td>
            <td>{{ new Date(s.crate_time).toLocaleString() }}</td>
          </tr>
        </tbody>
      </table>
    </template>
  </main>
</template>
