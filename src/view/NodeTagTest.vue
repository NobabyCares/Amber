<script setup lang="ts">
import { ref, onMounted } from "vue";
import { nodeApi, tagApi, nodeTagApi } from "@/api";
import type { Node, Tag } from "@/types";

// ============ 状态 ============

const nodes = ref<Node[]>([]);
const tags = ref<Tag[]>([]);
const error = ref<string | null>(null);

// 选中
const selectedNode = ref<Node | null>(null);
const selectedNodeTags = ref<Tag[]>([]);

// 输入
const newNodeTag = ref("");
const newNodeName = ref("");
const newNodePath = ref("/tmp/test");

// ============ 基础操作 ============

async function loadAll() {
  error.value = null;
  try {
    // ✅ 走 api 层，使用扁平的 NodeQuery / TagQuery
    nodes.value = await nodeApi.searchNodes({ limit: 50 });
    tags.value = await tagApi.searchTags({ limit: 100 });
  } catch (e) {
    error.value = String(e);
  }
}

async function createNode() {
  error.value = null;
  if (!newNodeName.value.trim()) return;
  try {
    // ✅ uploadNode 参数结构就是 CreateNodeQuery
    await nodeApi.uploadNode({
      name: newNodeName.value,
      path: [newNodePath.value],
      file_type: ["txt"],
      file_size: 0,
    });
    newNodeName.value = "";
    await loadAll();
  } catch (e) {
    error.value = String(e);
  }
}
async function createTag() {
  error.value = null;
  if (!newNodeTag.value.trim()) return;
  try {
    await tagApi.insertTag({ id: 0, name: newNodeTag.value });
    newNodeTag.value = "";
    await loadAll();
  } catch (e) {
    error.value = String(e);
  }
}

// ============ 给当前节点加/删标签 ============

async function addTagToNode(tagName: string) {
  if (!selectedNode.value) return;
  error.value = null;
  try {
    // ✅ 后端 command 叫 update_nodes，参数是 query: UpdateNodeTagsQuery
    await nodeTagApi.updateNodes({
      node_id: selectedNode.value.id,
      add_tags: [tagName],
      remove_tags: [],
    });
    await selectNode(selectedNode.value); // 刷新
  } catch (e) {
    error.value = String(e);
  }
}

async function removeTagFromNode(tagName: string) {
  if (!selectedNode.value) return;
  error.value = null;
  try {
    await nodeTagApi.updateNodes({
      node_id: selectedNode.value.id,
      add_tags: [],
      remove_tags: [tagName],
    });
    await selectNode(selectedNode.value);
  } catch (e) {
    error.value = String(e);
  }
}

// ============ 通过 tag 查 nodes ============

const selectedTag = ref<Tag | null>(null);
const selectedTagNodes = ref<Node[]>([]);

// ============ 查询 ============
async function selectNode(node: Node) {
  selectedNode.value = node;
  selectedNodeTags.value = []; // ★ 加上这行！请求前先清空，防止报错时旧数据渲染崩溃
  try {
    selectedNodeTags.value = await nodeTagApi.getTags({ node_id: node.id });
  } catch (e) {
    error.value = String(e);
  }
}

async function selectTag(tag: Tag) {
  selectedTag.value = tag;
  selectedTagNodes.value = []; // ★ 加上这行！
  try {
    selectedTagNodes.value = await nodeTagApi.getNodes({ tag_id: tag.id });
  } catch (e) {
    error.value = String(e);
  }
}

async function addNodeToTag(nodeId: number) {
  if (!selectedTag.value) return;
  try {
    // ✅ 后端 command 叫 update_tags，参数是 query: UpdateTagNodesQuery
    await nodeTagApi.updateTags({
      tag_id: selectedTag.value.id,
      add_node_ids: [nodeId],
      remove_node_ids: [],
    });
    await selectTag(selectedTag.value);
  } catch (e) {
    error.value = String(e);
  }
}

async function removeNodeFromTag(nodeId: number) {
  if (!selectedTag.value) return;
  try {
    await nodeTagApi.updateTags({
      tag_id: selectedTag.value.id,
      add_node_ids: [],
      remove_node_ids: [nodeId],
    });
    await selectTag(selectedTag.value);
  } catch (e) {
    error.value = String(e);
  }
}

// ============ 初始化 ============

onMounted(loadAll);
</script>

<template>
  <main style="padding: 16px; font-family: sans-serif; max-width: 1200px">
    <h1>Node & Tag 测试</h1>

    <p v-if="error" style="color: red">错误：{{ error }}</p>

    <!-- ========== 创建区域 ========== -->
    <section style="display: flex; gap: 16px; margin-bottom: 16px">
      <div style="border: 1px solid #ccc; padding: 8px; flex: 1">
        <h3>新建 Node</h3>
        <input v-model="newNodeName" placeholder="节点名" />
        <input v-model="newNodePath" placeholder="路径" />
        <button @click="createNode">创建</button>
      </div>

      <div style="border: 1px solid #ccc; padding: 8px; flex: 1">
        <h3>新建 Tag</h3>
        <input v-model="newNodeTag" placeholder="标签名" />
        <button @click="createTag">创建</button>
      </div>

      <div style="border: 1px solid #ccc; padding: 8px; flex: 1">
        <h3>刷新</h3>
        <button @click="loadAll">重新加载</button>
      </div>
    </section>

    <!-- ========== 主体：三栏 ========== -->
    <section
      style="display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 12px"
    >
      <!-- 左：Node 列表 -->
      <div style="border: 1px solid #ccc; padding: 8px">
        <h3>Nodes（点击选中）</h3>
        <ul style="list-style: none; padding: 0">
          <li
            v-for="n in nodes"
            :key="n.id"
            @click="selectNode(n)"
            :style="{
              cursor: 'pointer',
              padding: '4px',
              background: selectedNode?.id === n.id ? '#e8f0ff' : 'transparent',
            }"
          >
            #{{ n.id }} {{ n.name }}
          </li>
        </ul>
      </div>

      <!-- 中：当前 Node 的 Tag 操作 -->
      <div style="border: 1px solid #ccc; padding: 8px">
        <h3>
          {{
            selectedNode ? `Node #${selectedNode.id} 的 Tags` : "选中一个 Node"
          }}
        </h3>

        <template v-if="selectedNode">
          <!-- 当前标签 -->
          <div style="margin-bottom: 8px">
            <strong>当前：</strong>
            <span
              v-for="t in selectedNodeTags"
              :key="t.id"
              style="
                display: inline-block;
                background: #eef;
                padding: 2px 8px;
                margin: 2px;
                border-radius: 4px;
              "
            >
              {{ t.name }}
              <button
                @click="removeTagFromNode(t.name)"
                style="margin-left: 4px; cursor: pointer"
              >
                ×
              </button>
            </span>
            <span v-if="!selectedNodeTags.length" style="color: #999"
              >（无标签）</span
            >
          </div>

          <!-- 添加标签 -->
          <div>
            <strong>添加：</strong>
            <button
              v-for="t in tags"
              :key="t.id"
              @click="addTagToNode(t.name)"
              style="margin: 2px"
            >
              + {{ t.name }}
            </button>
          </div>
        </template>
      </div>

      <!-- 右：Tag 列表 + 当前 Tag 的 Node 操作 -->
      <div style="border: 1px solid #ccc; padding: 8px">
        <h3>Tags（点击选中）</h3>
        <ul style="list-style: none; padding: 0">
          <li
            v-for="t in tags"
            :key="t.id"
            @click="selectTag(t)"
            :style="{
              cursor: 'pointer',
              padding: '4px',
              background: selectedTag?.id === t.id ? '#e8f0ff' : 'transparent',
            }"
          >
            #{{ t.id }} {{ t.name }}
          </li>
        </ul>

        <template v-if="selectedTag">
          <hr />
          <h4>Tag "{{ selectedTag.name }}" 下的节点</h4>
          <ul style="list-style: none; padding: 0">
            <li v-for="n in selectedTagNodes" :key="n.id">
              #{{ n.id }} {{ n.name }}
              <button @click="removeNodeFromTag(n.id)">×</button>
            </li>
          </ul>

          <div>
            <strong>添加节点：</strong>
            <button
              v-for="n in nodes"
              :key="n.id"
              @click="addNodeToTag(n.id)"
              style="margin: 2px"
            >
              + {{ n.name }}
            </button>
          </div>
        </template>
      </div>
    </section>
  </main>
</template>
