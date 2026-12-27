<script setup lang="ts">
import { ref } from "vue";
import { tagApi } from "@/api";
import type { Tag, TagQuery } from "@/types";

// ============ 插入 ============

const insertName = ref("");
const insertResult = ref<string | null>(null);
const insertError = ref<string | null>(null);

async function doInsert() {
  insertResult.value = null;
  insertError.value = null;

  const name = insertName.value.trim();
  if (!name) return;

  try {
    const newTag: Tag = { id: 0, name };
    const id = await tagApi.insertTag(newTag);
    insertResult.value = `✅ 插入成功，id = ${id}`;
    insertName.value = "";
  } catch (e) {
    insertError.value = String(e);
  }
}

// ============ 查询 ============

const searchId = ref<number | null>(null);
const searchName = ref("");
const results = ref<Tag[]>([]);
const searchError = ref<string | null>(null);

function clearResults() {
  searchError.value = null;
  results.value = [];
}

// 按 id 查
async function searchById() {
  clearResults();
  if (searchId.value === null) return;

  try {
    const q: TagQuery = { id: searchId.value };
    results.value = await tagApi.searchTags(q);
  } catch (e) {
    searchError.value = String(e);
  }
}

// 按名称模糊查
async function searchByName() {
  clearResults();
  const name = searchName.value.trim();
  if (!name) return;

  try {
    const q: TagQuery = { name, limit: 50 };
    results.value = await tagApi.searchTags(q);
  } catch (e) {
    searchError.value = String(e);
  }
}

// 查全部
async function searchAll() {
  clearResults();

  try {
    const q: TagQuery = { limit: 50 };
    results.value = await tagApi.searchTags(q);
  } catch (e) {
    searchError.value = String(e);
  }
}
</script>

<template>
  <main style="padding: 20px; font-family: sans-serif; max-width: 700px">
    <h1>Tag 测试</h1>

    <!-- ========== 插入 ========== -->
    <section style="border: 1px solid #ccc; padding: 12px; margin-bottom: 16px">
      <h2>插入 Tag</h2>
      <div style="display: flex; gap: 8px">
        <input
          v-model="insertName"
          placeholder="标签名"
          @keyup.enter="doInsert"
          style="flex: 1"
        />
        <button @click="doInsert">插入</button>
      </div>

      <p v-if="insertResult" style="color: green">{{ insertResult }}</p>
      <p v-if="insertError" style="color: red">错误：{{ insertError }}</p>
    </section>

    <!-- ========== 查询 ========== -->
    <section style="border: 1px solid #ccc; padding: 12px">
      <h2>查询 Tag</h2>

      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input
          v-model.number="searchId"
          type="number"
          placeholder="ID"
          style="flex: 1"
        />
        <button @click="searchById">按 ID 查</button>
      </div>

      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input
          v-model="searchName"
          placeholder="名称关键字"
          @keyup.enter="searchByName"
          style="flex: 1"
        />
        <button @click="searchByName">按名称查</button>
      </div>

      <div style="margin-bottom: 8px">
        <button @click="searchAll">查询全部（前 50 条）</button>
      </div>

      <p v-if="searchError" style="color: red">错误：{{ searchError }}</p>
      <p v-if="results.length">共 {{ results.length }} 条</p>

      <table
        v-if="results.length"
        border="1"
        cellpadding="6"
        style="border-collapse: collapse; width: 100%"
      >
        <thead>
          <tr>
            <th style="width: 80px">id</th>
            <th>name</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="t in results" :key="t.id">
            <td>{{ t.id }}</td>
            <td>{{ t.name }}</td>
          </tr>
        </tbody>
      </table>

      <p v-else-if="!searchError" style="color: #888">暂无结果</p>
    </section>
  </main>
</template>
