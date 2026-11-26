<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from "vue";
import { NButton, NTag, NProgress } from "naive-ui";
import { Play, Square, RotateCcw, Download } from "lucide-vue-next";
import { useStore } from "../store";
import { t } from "../i18n";

const store = useStore();
const { state, activeProfile } = store;

const now = ref(Date.now());
let timer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  timer = setInterval(() => {
    now.value = Date.now();
  }, 1000);
});
onUnmounted(() => {
  if (timer) clearInterval(timer);
});

const statusLabel = computed(() => {
  const status = state.appState?.status ?? "stopped";
  return t(`dashboard.status.${status}`);
});

const uptime = computed(() => {
  const started = state.appState?.runtime.startedAt;
  if (!started || !state.appState?.running) return "—";
  const ms = now.value - new Date(started).getTime();
  if (Number.isNaN(ms) || ms < 0) return "—";
  const s = Math.floor(ms / 1000);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  if (h > 0) return `${h}h ${m}m ${sec}s`;
  if (m > 0) return `${m}m ${sec}s`;
  return `${sec}s`;
});

const recentLogs = computed(() => state.logs.slice(-6).reverse());

function statusTagType(status: string) {
  if (status === "running") return "success";
  if (status === "error") return "error";
  if (status === "starting" || status === "stopping" || status === "installing") return "warning";
  return "default";
}
</script>

<template>
  <div>
    <div class="hero">
      <div>
        <h1 class="hero-title">{{ activeProfile ? activeProfile.name : t("dashboard.noActive") }}</h1>
        <div class="hero-sub">
          {{ activeProfile ? `${activeProfile.serverAddr}:${activeProfile.serverPort}` : "" }}
        </div>
        <div style="margin-top: 10px">
          <n-tag :type="statusTagType(state.appState?.status ?? 'stopped')" round size="small">
            {{ statusLabel }}
          </n-tag>
        </div>
      </div>
      <div class="hero-actions">
        <n-button
          v-if="state.appState?.running"
          type="error"
          :loading="state.busy"
          @click="store.stop"
        >
          <template #icon><Square :size="16" /></template>
          {{ t("dashboard.stop") }}
        </n-button>
        <n-button
          v-else
          type="primary"
          :loading="state.busy"
          :disabled="!activeProfile"
          @click="store.start"
        >
          <template #icon><Play :size="16" /></template>
          {{ t("dashboard.start") }}
        </n-button>
        <n-button :loading="state.busy" :disabled="!activeProfile" @click="store.restart">
          <template #icon><RotateCcw :size="16" /></template>
          {{ t("dashboard.restart") }}
        </n-button>
      </div>
    </div>

    <div v-if="state.appState && !state.appState.runtime.installed" class="stat-card" style="margin-top: 16px; border-color: rgba(255, 204, 107, 0.4)">
      <div style="display: flex; justify-content: space-between; align-items: center; gap: 12px">
        <div>
          <div class="stat-label">{{ t("dashboard.notInstalled") }}</div>
          <div class="stat-value">{{ state.appState.runtime.latestVersion || "—" }}</div>
        </div>
        <n-button v-if="!state.download?.active" type="primary" :loading="state.busy" @click="store.installUpdate">
          <template #icon><Download :size="16" /></template>
          {{ t("dashboard.installNow") }}
        </n-button>
      </div>
      <div v-if="state.download?.active" class="download-progress" style="margin-top: 12px">
        <div class="download-progress-label">
          <span>{{ t("settings.downloading") }}</span>
          <span class="download-progress-pct">{{ state.download.percent }}%</span>
        </div>
        <n-progress
          type="line"
          :percentage="state.download.percent"
          :indicator-placement="'inside'"
          :height="14"
        />
      </div>
    </div>

    <div class="stat-grid">
      <div class="stat-card">
        <div class="stat-label">{{ t("dashboard.proxies") }}</div>
        <div class="stat-value">{{ activeProfile?.proxies.length ?? 0 }}</div>
      </div>
      <div class="stat-card">
        <div class="stat-label">{{ t("dashboard.pid") }}</div>
        <div class="stat-value">{{ state.appState?.runtime.pid || "—" }}</div>
      </div>
      <div class="stat-card">
        <div class="stat-label">{{ t("dashboard.uptime") }}</div>
        <div class="stat-value">{{ uptime }}</div>
      </div>
      <div class="stat-card">
        <div class="stat-label">frpc</div>
        <div class="stat-value">{{ state.appState?.runtime.version || "—" }}</div>
      </div>
    </div>

    <div class="section">
      <div class="section-header">
        <div class="section-title">{{ t("logs.title") }}</div>
        <n-button size="tiny" quaternary @click="store.setView('logs'); store.loadLogs()">
          {{ t("nav.logs") }}
        </n-button>
      </div>
      <div class="logs-body" style="height: 180px; border: 1px solid var(--yy-border); border-radius: var(--yy-radius-sm)">
        <div v-if="recentLogs.length === 0" class="empty">{{ t("logs.empty") }}</div>
        <div v-for="log in recentLogs" :key="log.id" class="log-line" :class="log.level">
          <span class="log-time">{{ log.time }}</span>
          <span class="log-level">{{ log.level }}</span>
          <span>{{ log.message }}</span>
        </div>
      </div>
    </div>
  </div>
</template>
