<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { NButton, NProgress } from "naive-ui";
import { ArrowRight, Download, Plus, RotateCw } from "lucide-vue-next";
import { useStore } from "../store";
import { getLanguage, t } from "../i18n";

const store = useStore();
const { state, activeProfile, processes, hasRunningProcesses } = store;

const now = ref(Date.now());
let timer: ReturnType<typeof setInterval> | undefined;

onMounted(() => {
  timer = setInterval(() => {
    now.value = Date.now();
  }, 1000);
});
onUnmounted(() => {
  if (timer !== undefined) clearInterval(timer);
});

const status = computed(() => {
  const process = processes.value.find((item) => item.profileId === activeProfile.value?.id);
  return process?.reconnecting ? "reconnecting" : state.appState?.status ?? "stopped";
});
const running = computed(() => state.appState?.running ?? false);
const runtime = computed(() => state.appState?.runtime);
const profileCount = computed(() => state.appState?.profiles.length ?? 0);
const downloadActive = computed(() => state.download?.active ?? false);
const downloadError = computed(() => state.download?.stage === "error" ? state.download.error : "");

const server = computed(() => {
  const profile = activeProfile.value;
  if (!profile) return "";
  const address = profile.serverAddr;
  const host = address.includes(":") && !address.startsWith("[") ? "[" + address + "]" : address;
  return host + ":" + profile.serverPort;
});

const duration = computed(() => {
  const startedAt = runtime.value?.startedAt;
  if (!startedAt || !running.value) return "—";
  const elapsed = Math.floor((now.value - Date.parse(startedAt)) / 1000);
  if (!Number.isFinite(elapsed)) return "—";
  const seconds = Math.max(0, elapsed);
  return [
    Math.floor(seconds / 3600),
    Math.floor((seconds % 3600) / 60),
    seconds % 60,
  ].map((value) => String(value).padStart(2, "0")).join(":");
});

const activeTunnels = computed(() => activeProfile.value?.proxies.filter((proxy) => !proxy.disabled).length ?? 0);
const latestLogs = computed(() => {
  const formatter = new Intl.DateTimeFormat(getLanguage(), { timeStyle: "medium", hourCycle: "h23" });
  return state.logs.slice(-5).reverse().map((log) => {
    const date = Date.parse(log.time);
    return { ...log, localTime: Number.isFinite(date) ? formatter.format(date) : log.time };
  });
});

const downloadLabel = computed(() => {
  switch (state.download?.stage) {
    case "verifying":
      return t("settings.downloadVerifying");
    case "extracting":
      return t("settings.downloadExtracting");
    default:
      return t("settings.downloading");
  }
});
</script>

<template>
  <div class="dashboard">
    <section class="connection-panel" aria-labelledby="connection-title" :aria-busy="!state.loaded">
      <div v-if="state.loaded" class="connection-main">
        <div class="connection-copy">
          <div v-if="activeProfile" class="connection-status" :class="status" role="status">
            <span class="status-dot" :class="status" aria-hidden="true"></span>
            {{ t("dashboard.status." + status) }}
          </div>
          <h2 id="connection-title">{{ activeProfile?.name || t("dashboard.noActive") }}</h2>
          <p v-if="activeProfile" class="connection-endpoint">{{ server }}</p>
          <p v-else-if="profileCount" class="connection-instruction">{{ t("dashboard.selectProfile") }}</p>
        </div>
        <div v-if="activeProfile" class="connection-actions">
          <n-button
            v-if="running"
            size="small"
            secondary
            :title="t('dashboard.restart')"
            :aria-label="t('dashboard.restart')"
            :disabled="state.busy || downloadActive"
            @click="store.restart()"
          >
            <template #icon><RotateCw :size="15" aria-hidden="true" /></template>
            {{ t("dashboard.restart") }}
          </n-button>
          <n-button
            v-if="running"
            size="small"
            type="primary"
            :disabled="state.busy"
            @click="store.stop()"
          >
            {{ t("dashboard.stop") }}
          </n-button>
          <n-button
            v-else
            size="small"
            type="primary"
            :disabled="state.busy || downloadActive || !runtime?.installed"
            :title="runtime?.installed ? undefined : t('dashboard.notInstalled')"
            @click="store.start()"
          >
            {{ t("dashboard.start") }}
          </n-button>
        </div>
        <n-button v-else-if="!profileCount" size="small" type="primary" :disabled="state.busy" @click="store.openProfileNew">
          <template #icon><Plus :size="16" aria-hidden="true" /></template>
          {{ t("profiles.add") }}
        </n-button>
      </div>
      <dl v-if="activeProfile" class="connection-metrics">
        <div>
          <dt>{{ t("dashboard.proxies") }}</dt>
          <dd>{{ activeTunnels }}<span v-if="activeTunnels !== activeProfile.proxies.length"> / {{ activeProfile.proxies.length }}</span></dd>
        </div>
        <div>
          <dt>{{ t("dashboard.uptime") }}</dt>
          <dd>{{ duration }}</dd>
        </div>
        <div>
          <dt>{{ t("dashboard.pid") }}</dt>
          <dd>{{ runtime?.pid || "—" }}</dd>
        </div>
        <div>
          <dt>frpc</dt>
          <dd>{{ runtime?.version || "—" }}</dd>
        </div>
      </dl>
    </section>

    <section
      v-if="runtime && (!runtime.installed || downloadActive || state.download?.stage === 'error')"
      class="install-panel"
      aria-labelledby="install-title"
    >
      <div class="install-summary">
        <Download :size="17" :stroke-width="1.75" aria-hidden="true" />
        <div class="install-copy">
          <h2 id="install-title">
            {{ downloadActive
              ? downloadLabel
              : state.download?.stage === "error"
                ? t("settings.downloadError")
                : t("dashboard.notInstalled") }}
          </h2>
          <p v-if="downloadError" class="download-error" role="alert">{{ downloadError }}</p>
        </div>
        <n-button
          v-if="!downloadActive"
          size="small"
          :type="runtime.installed ? 'default' : 'primary'"
          :disabled="state.busy || hasRunningProcesses"
          @click="store.installUpdate"
        >
          {{ runtime.installed ? t("settings.installUpdate") : t("dashboard.installNow") }}
        </n-button>
        <span v-else class="download-progress-pct">{{ state.download?.percent }}%</span>
      </div>
      <n-progress
        v-if="downloadActive"
        type="line"
        :percentage="state.download?.percent || 0"
        :show-indicator="false"
        :height="4"
      />
    </section>

    <section class="activity-section" aria-labelledby="activity-title">
      <div class="section-header">
        <h2 id="activity-title" class="section-title">{{ t("dashboard.recentLogs") }}</h2>
        <button type="button" class="text-button" @click="store.setView('logs')">
          {{ t("dashboard.viewLogs") }}
          <ArrowRight :size="14" aria-hidden="true" />
        </button>
      </div>
      <div class="activity-list">
        <p v-if="latestLogs.length === 0" class="empty">{{ t("logs.empty") }}</p>
        <div v-for="log in latestLogs" :key="log.id" class="log-line" :class="log.level">
          <time class="log-time" :datetime="log.time" :title="log.time">{{ log.localTime }}</time>
          <span class="log-level">{{ t("logs.level." + log.level) }}</span>
          <span class="activity-message" :title="log.message">{{ log.message }}</span>
        </div>
      </div>
    </section>
  </div>
</template>
