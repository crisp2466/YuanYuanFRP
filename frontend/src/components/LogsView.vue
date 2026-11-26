<script setup lang="ts">
import { ref, computed } from "vue";
import { NButton, NInput, NSelect, NVirtualList } from "naive-ui";
import { Pause, Play, Trash2 } from "lucide-vue-next";
import { useStore } from "../store";
import { t } from "../i18n";

const store = useStore();
const { state } = store;

const search = ref("");
const level = ref("all");

const levelOptions = [
  { label: t("logs.level"), value: "all" },
  { label: "Info", value: "info" },
  { label: "Warning", value: "warning" },
  { label: "Error", value: "error" },
  { label: "Debug", value: "debug" },
];

const filteredLogs = computed(() => {
  const keyword = search.value.trim().toLowerCase();
  return state.logs.filter((log) => {
    if (level.value !== "all" && log.level !== level.value) return false;
    if (keyword && !log.message.toLowerCase().includes(keyword) && !log.time.toLowerCase().includes(keyword)) return false;
    return true;
  });
});
</script>

<template>
  <div class="logs-panel">
    <div class="logs-toolbar">
      <n-input v-model:value="search" :placeholder="t('logs.search')" clearable size="small" style="max-width: 260px" />
      <n-select v-model:value="level" :options="levelOptions" size="small" style="width: 120px" />
      <div style="flex: 1"></div>
      <n-button size="small" @click="store.toggleLogsPause">
        <template #icon>
          <Pause v-if="!state.logsPaused" :size="14" />
          <Play v-else :size="14" />
        </template>
        {{ state.logsPaused ? t("logs.resume") : t("logs.pause") }}
      </n-button>
      <n-button size="small" @click="store.clearLogs">
        <template #icon><Trash2 :size="14" /></template>
        {{ t("logs.clear") }}
      </n-button>
    </div>
    <div class="logs-body">
      <div v-if="filteredLogs.length === 0" class="empty">{{ t("logs.empty") }}</div>
      <n-virtual-list v-else :items="filteredLogs" :item-size="30" item-resizable>
        <template #default="{ item }">
          <div class="log-line" :class="item.level">
            <span class="log-time">{{ item.time }}</span>
            <span class="log-level">{{ item.level }}</span>
            <span>{{ item.message }}</span>
          </div>
        </template>
      </n-virtual-list>
    </div>
  </div>
</template>
