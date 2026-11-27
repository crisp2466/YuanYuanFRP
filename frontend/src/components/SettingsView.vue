<script setup lang="ts">
import { ref, watch, computed } from "vue";
import { NCard, NForm, NFormItem, NSelect, NSwitch, NButton, NProgress } from "naive-ui";
import { RefreshCw, Download } from "lucide-vue-next";
import { useStore } from "../store";
import { t } from "../i18n";
import * as api from "../api";

const store = useStore();
const { state } = store;

const form = ref<api.Settings | null>(null);

watch(
  () => state.appState?.settings,
  (settings) => {
    if (settings) form.value = JSON.parse(JSON.stringify(settings));
  },
  { immediate: true },
);

watch(
  () => form.value?.theme,
  (theme) => {
    if (!theme) return;
    let resolved = theme;
    if (theme === "system") {
      resolved = window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
    }
    document.documentElement.setAttribute("data-theme", resolved);
  },
);

const themeOptions = [
  { label: t("settings.theme.system"), value: "system" },
  { label: t("settings.theme.dark"), value: "dark" },
  { label: t("settings.theme.light"), value: "light" },
];

const languageOptions = [
  { label: "简体中文", value: "zh-CN" },
  { label: "English", value: "en" },
];

const sourceOptions = [
  { label: t("settings.source.ghproxy"), value: "ghproxy" },
  { label: t("settings.source.github"), value: "github" },
];

const downloadStageLabel = computed(() => {
  const d = state.download;
  if (!d || !d.active) return "";
  if (d.stage === "downloading") return t("settings.downloading");
  if (d.stage === "verifying") return t("settings.downloadVerifying");
  if (d.stage === "extracting") return t("settings.downloadExtracting");
  return "";
});

function save() {
  if (form.value) store.updateSettings(form.value);
}
</script>

<template>
  <div class="settings-grid">
    <n-card :title="t('settings.appearance')" size="small" :bordered="false" class="settings-card">
      <n-form label-placement="top" size="small">
        <n-form-item :label="t('settings.theme')">
          <n-select v-model:value="form!.theme" :options="themeOptions" />
        </n-form-item>
        <n-form-item :label="t('settings.language')">
          <n-select v-model:value="form!.language" :options="languageOptions" />
        </n-form-item>
      </n-form>
    </n-card>

    <n-card :title="t('settings.behavior')" size="small" :bordered="false" class="settings-card">
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.closeToTray") }}</div>
        </div>
        <n-switch v-model:value="form!.closeToTray" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.autoStart") }}</div>
        </div>
        <n-switch v-model:value="form!.autoStart" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.autoReconnect") }}</div>
          <div class="settings-row-desc">{{ t("settings.autoReconnectDesc") }}</div>
        </div>
        <n-switch v-model:value="form!.autoReconnect" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.autoConnect") }}</div>
        </div>
        <n-switch v-model:value="form!.autoConnect" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.startMinimized") }}</div>
        </div>
        <n-switch v-model:value="form!.startMinimized" />
      </div>
    </n-card>

    <n-card :title="t('settings.update')" size="small" :bordered="false" class="settings-card">
      <div class="settings-row">
        <div class="settings-row-label">{{ t("settings.source") }}</div>
        <n-select v-model:value="form!.frpcSource" :options="sourceOptions" size="small" style="width: 200px" />
      </div>
      <div class="settings-row">
        <div class="settings-row-label">{{ t("settings.autoUpdate") }}</div>
        <n-switch v-model:value="form!.autoUpdate" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.version") }}</div>
          <div class="settings-row-desc">{{ state.appState?.runtime.version || "—" }}</div>
        </div>
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.latest") }}</div>
          <div class="settings-row-desc">{{ state.appState?.runtime.latestVersion || "—" }}</div>
        </div>
        <div style="display: flex; gap: 8px">
          <n-button size="small" :loading="state.busy" @click="store.checkForUpdate">
            <template #icon><RefreshCw :size="14" /></template>
            {{ t("settings.checkUpdate") }}
          </n-button>
          <n-button
            size="small"
            type="primary"
            :loading="state.busy"
            :disabled="!state.appState?.runtime.updateAvailable"
            @click="store.installUpdate"
          >
            <template #icon><Download :size="14" /></template>
            {{ t("settings.installUpdate") }}
          </n-button>
        </div>
      </div>
      <div v-if="state.download && (state.download.active || state.download.stage === 'error')" class="download-progress">
        <div class="download-progress-label">
          <span>{{ downloadStageLabel || (state.download.stage === "error" ? t("settings.downloadError") : "") }}</span>
          <span class="download-progress-pct">{{ state.download.percent }}%</span>
        </div>
        <n-progress
          type="line"
          :percentage="state.download.percent"
          :status="state.download.stage === 'error' ? 'error' : 'default'"
          :indicator-placement="'inside'"
          :height="16"
        />
        <div v-if="state.download.stage === 'error'" class="download-error">{{ state.download.error }}</div>
      </div>
    </n-card>

    <div style="grid-column: 1 / -1; display: flex; justify-content: flex-end">
      <n-button type="primary" :loading="state.busy" @click="save">{{ t("common.save") }}</n-button>
    </div>
  </div>
</template>
