<script setup lang="ts">
import { ref, computed, watch } from "vue";
import { NButton, NInput, NPopconfirm, NVirtualList } from "naive-ui";
import { ArrowDown, Pause, Play, Trash2 } from "lucide-vue-next";
import { useStore } from "../store";
import { getLanguage, t } from "../i18n";

const store = useStore();
const { state } = store;

const search = ref("");
const level = ref("all");
const follow = ref(true);
const list = ref<InstanceType<typeof NVirtualList> | null>(null);

const levels = ["all", "info", "warning", "error", "debug"];
const timestampFormatter = computed(() => new Intl.DateTimeFormat(getLanguage(), {
  dateStyle: "short",
  timeStyle: "medium",
  hourCycle: "h23",
}));

const filteredLogs = computed(() => {
  const keyword = search.value.trim().toLowerCase();
  return state.logs
    .filter((log) => level.value === "all" || log.level === level.value)
    .map((log) => {
      const date = Date.parse(log.time);
      const localTime = Number.isFinite(date) ? timestampFormatter.value.format(date) : log.time;
      return { ...log, localTime };
    })
    .filter((log) => !keyword || [log.message, log.time, log.localTime, log.level, t(`logs.level.${log.level}`)]
      .some((value) => value.toLowerCase().includes(keyword)));
});

const latestId = computed(() => filteredLogs.value.at(-1)?.id);

function scrollToLatest() {
  if (latestId.value !== undefined) list.value?.scrollTo({ key: latestId.value, position: "bottom" });
}

watch([list, latestId], () => {
  if (follow.value && !state.logsPaused) scrollToLatest();
}, { flush: "post" });

function toggleFollow() {
  follow.value = !follow.value;
  if (follow.value) scrollToLatest();
}
</script>

<template>
  <div class="logs-panel">
    <div class="logs-toolbar">
      <div class="log-filters">
        <n-input v-model:value="search" :placeholder="t('logs.search')" :input-props="{ 'aria-label': t('logs.search') }" clearable size="small" />
        <select v-model="level" class="field-select" :aria-label="t('logs.level')">
          <option v-for="value in levels" :key="value" :value="value">{{ t(`logs.level.${value}`) }}</option>
        </select>
      </div>
      <div class="log-actions">
        <n-button size="small" :secondary="follow" :aria-pressed="follow" @click="toggleFollow">
          <template #icon><ArrowDown :size="14" /></template>
          {{ t("logs.follow") }}
        </n-button>
        <n-button size="small" @click="store.toggleLogsPause">
          <template #icon>
            <Pause v-if="!state.logsPaused" :size="14" />
            <Play v-else :size="14" />
          </template>
          {{ state.logsPaused ? t("logs.resume") : t("logs.pause") }}
        </n-button>
        <n-popconfirm
          :positive-text="t('logs.clearAction')"
          :negative-text="t('common.cancel')"
          @positive-click="store.clearLogs"
        >
          <template #trigger>
            <n-button size="small" :loading="state.logsClearing" :disabled="!state.logs.length && !state.pendingLogs.length">
              <template #icon><Trash2 :size="14" /></template>
              {{ t("logs.clear") }}
            </n-button>
          </template>
          {{ t("logs.clearConfirm") }}
        </n-popconfirm>
      </div>
    </div>
    <div class="logs-body log-results">
      <div v-if="filteredLogs.length === 0" class="empty">
        {{ t(state.logs.length ? "logs.noMatches" : "logs.empty") }}
      </div>
      <n-virtual-list v-else ref="list" :items="filteredLogs" key-field="id" :item-size="24" item-resizable>
        <template #default="{ item }">
          <div class="log-line" :class="item.level">
            <time class="log-time" :datetime="item.time" :title="item.time">{{ item.localTime }}</time>
            <span class="log-level">{{ t(`logs.level.${item.level}`) }}</span>
            <span>{{ item.message }}</span>
          </div>
        </template>
      </n-virtual-list>
    </div>
    <footer class="log-summary">
      <span>{{ t('logs.count').replace('{shown}', String(filteredLogs.length)).replace('{total}', String(state.logs.length)) }}</span>
      <span v-if="state.logsPaused">{{ t('logs.pending').replace('{count}', String(state.pendingLogs.length)) }}</span>
    </footer>
  </div>
</template>

<style scoped>
.logs-toolbar {
  flex-wrap: wrap;
  justify-content: space-between;
}
.log-filters,
.log-actions {
  display: flex;
  gap: 8px;
}
.log-filters {
  flex: 1 1 250px;
  max-width: 390px;
}
.log-results {
  min-height: 0;
  overflow: hidden;
  user-select: text;
}
.log-summary {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 12px;
  border-top: 1px solid var(--yy-border);
  color: var(--yy-text-muted);
  font-size: 12px;
}
</style>
