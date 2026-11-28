<script setup lang="ts">
import { computed } from "vue";
import { NButton, NEmpty, NPopconfirm } from "naive-ui";
import { t } from "../i18n";
import { useStore } from "../store";

const store = useStore();
const { state, processes } = store;

const rows = computed(() => {
  const byProfile = new Map(processes.value.map(process => [process.profileId, process]));
  return (state.appState?.profiles ?? []).map(profile => {
    const process = byProfile.get(profile.id);
    return {
      profile,
      process,
      status: process?.reconnecting ? "reconnecting" : process?.status ?? "stopped",
    };
  });
});
const runningCount = computed(() => processes.value.filter(process => process.running).length);
const canStop = computed(() => processes.value.some(process => process.running || process.reconnecting));
const canStart = computed(() => !!state.appState?.runtime.installed && !state.download?.active);
</script>

<template>
  <section class="section" :aria-label="t('nav.processes')">
    <div class="section-header">
      <p class="section-title" role="status">
        {{ t("processes.runningCount").replace("{count}", String(runningCount)) }}
      </p>
      <n-popconfirm
        :positive-text="t('processes.confirmStopAll')"
        :negative-text="t('common.cancel')"
        :positive-button-props="{ type: 'error' }"
        @positive-click="store.stopAll"
      >
        <template #trigger>
          <n-button size="small" :disabled="state.busy || !canStop">{{ t("processes.stopAll") }}</n-button>
        </template>
        {{ t("processes.stopAllConfirm") }}
      </n-popconfirm>
    </div>
    <div v-if="!rows.length" class="table">
      <n-empty :description="t('processes.empty')" style="padding: 40px" />
    </div>
    <div v-else class="table" role="table" :aria-label="t('nav.processes')">
      <div class="table-row table-head process-row" role="row">
        <div role="columnheader">{{ t("profiles.title") }}</div>
        <div role="columnheader">{{ t("processes.status") }}</div>
        <div role="columnheader">{{ t("dashboard.pid") }}</div>
        <div role="columnheader">{{ t("tunnels.actions") }}</div>
      </div>
      <div v-for="{ profile, process, status } in rows" :key="profile.id" class="table-row process-row" role="row">
        <div role="cell" :title="profile.name">{{ profile.name }}</div>
        <div role="cell" class="process-status">
          <span class="status-dot" :class="status" aria-hidden="true"></span>
          {{ t("dashboard.status." + status) }}
        </div>
        <div role="cell">{{ process?.pid || "—" }}</div>
        <div role="cell">
          <n-button v-if="process?.running || process?.reconnecting" size="small" :disabled="state.busy"
            :aria-label="`${t(process.reconnecting ? 'processes.cancelReconnect' : 'dashboard.stop')} ${profile.name}`"
            @click="store.stop(profile.id)"
          >
            {{ t(process.reconnecting ? "processes.cancelReconnect" : "dashboard.stop") }}
          </n-button>
          <n-button v-else size="small" :disabled="state.busy || !canStart"
            :aria-label="`${t('dashboard.start')} ${profile.name}`" @click="store.start(profile.id)"
          >
            {{ t("dashboard.start") }}
          </n-button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.section-title {
  margin: 0;
}

.process-row {
  grid-template-columns: minmax(0, 1fr) minmax(105px, 0.7fr) 76px minmax(124px, auto);
}

.process-status {
  display: flex;
  align-items: center;
  gap: 6px;
}
</style>
