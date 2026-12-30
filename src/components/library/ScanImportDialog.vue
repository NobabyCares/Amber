<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { ElMessage } from "element-plus";
import { open } from "@tauri-apps/plugin-dialog";
import { Delete, FolderOpened } from "@element-plus/icons-vue";
import { useLibraryStore } from "@/stores/library";

const props = defineProps<{ modelValue: boolean }>();
const emit = defineEmits<{
  "update:modelValue": [value: boolean];
  imported: [];
}>();

const library = useLibraryStore();
const visible = computed({
  get: () => props.modelValue,
  set: (v: boolean) => emit("update:modelValue", v),
});

const form = reactive({
  name: "",
  paths: [] as string[],
  fileTypes: "pdf, epub, txt, md",
  minSizeKb: 0,
});
const submitting = ref(false);
const formError = ref("");

watch(visible, (open_) => {
  if (open_) {
    formError.value = "";
  }
});

function baseName(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

async function pickFolders() {
  try {
    const selected = await open({
      directory: true,
      multiple: true,
      title: "选择要扫描的文件夹",
    });
    if (!selected) return;
    const list = Array.isArray(selected) ? selected : [selected];
    for (const p of list) {
      if (!form.paths.includes(p)) form.paths.push(p);
    }
    if (!form.name && form.paths.length) {
      form.name = baseName(form.paths[0]);
    }
  } catch (e) {
    ElMessage.error(String(e));
  }
}

function removePath(path: string) {
  form.paths = form.paths.filter((p) => p !== path);
}

function parseTypes(raw: string): string[] {
  return raw
    .split(/[,，\s]+/)
    .map((s) => s.trim().replace(/^\./, "").toLowerCase())
    .filter(Boolean);
}

async function submit() {
  formError.value = "";
  const name = form.name.trim();
  if (!name) {
    formError.value = "请填写仓库名称";
    return;
  }
  if (!form.paths.length) {
    formError.value = "请至少选择一个文件夹";
    return;
  }
  const fileType = parseTypes(form.fileTypes);
  if (!fileType.length) {
    formError.value = "请至少填写一种文件类型（留空视为全部，当前后端要求非空）";
    return;
  }
  submitting.value = true;
  try {
    const result = await library.scanImport({
      name,
      path: [...form.paths],
      file_type: fileType,
      file_size: Math.max(0, Math.floor(form.minSizeKb || 0)),
    });
    ElMessage.success(
      `扫描完成：发现 ${result.scanned}，导入 ${result.inserted}，跳过 ${result.skipped}`,
    );
    visible.value = false;
    form.name = "";
    form.paths = [];
    emit("imported");
  } catch (e) {
    formError.value = String(e);
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <el-dialog v-model="visible" title="扫描导入" width="560px" :close-on-click-modal="false">
    <div class="form">
      <label class="field">
        <span class="field-label">仓库名称</span>
        <el-input v-model="form.name" placeholder="例如：我的电子书" maxlength="60" />
      </label>

      <div class="field">
        <span class="field-label">文件夹</span>
        <div class="paths">
          <div v-for="p in form.paths" :key="p" class="path-row">
            <span class="ellipsis" :title="p">{{ p }}</span>
            <el-button text size="small" :icon="Delete" @click="removePath(p)" />
          </div>
          <el-button :icon="FolderOpened" @click="pickFolders">选择文件夹</el-button>
        </div>
      </div>

      <label class="field">
        <span class="field-label">文件类型</span>
        <el-input v-model="form.fileTypes" placeholder="逗号分隔，如 pdf, epub, txt, md" />
      </label>

      <label class="field">
        <span class="field-label">最小体积（KB，0 表示不限）</span>
        <el-input-number v-model="form.minSizeKb" :min="0" :step="100" controls-position="right" />
      </label>

      <p v-if="formError" class="error">{{ formError }}</p>
    </div>

    <template #footer>
      <el-button @click="visible = false">取消</el-button>
      <el-button type="primary" :loading="submitting" @click="submit">开始扫描</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.field-label {
  font-size: 13px;
  color: var(--text-secondary);
}
.paths {
  display: flex;
  flex-direction: column;
  gap: 6px;
  align-items: flex-start;
}
.path-row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 4px 4px 4px 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  font-size: 13px;
  color: var(--text-secondary);
}
.path-row .ellipsis {
  flex: 1;
}
.error {
  margin: 0;
  color: var(--danger);
  font-size: 13px;
}
</style>
