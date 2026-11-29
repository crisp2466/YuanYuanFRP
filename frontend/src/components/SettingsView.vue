<script setup lang="ts">
import { ref, watch, computed, onMounted } from "vue";
import { NCard, NSwitch, NButton, NProgress, NModal } from "naive-ui";
import { RefreshCw, Download, Check } from "lucide-vue-next";
import { getVersion } from "@tauri-apps/api/app";
import { useStore } from "../store";
import { t } from "../i18n";
import { DEFAULT_THEME_COLOR, DEFAULT_THEME_STYLE } from "../theme";
import { MATERIAL_PALETTES, THEME_COLORS } from "../material-data";
import * as api from "../api";

const store = useStore();
const { state, hasRunningProcesses } = store;

const form = ref<api.Settings | null>(null);
const appVersion = ref("");
const checkingAppUpdate = ref(false);
const appUpdateIssue = ref<"check" | "open">();
const canConfigureLogin = !api.isTauriApp() || navigator.userAgent.includes("Windows");

onMounted(async () => {
  if (!api.isTauriApp()) return;
  try {
    appVersion.value = await getVersion();
  } catch {
    appVersion.value = "";
  }
  void loadFrpcVersions();
});

// 只在首次拿到后端设置时初始化草稿；主题自动保存会推送新 state，
// 若每次都重置 form 会清掉用户尚未保存的其他改动。
watch(
  () => state.appState?.settings,
  (settings, previous) => {
    if (!settings) return;
    if (!form.value) {
      form.value = { ...settings };
      return;
    }
    for (const key of ["autoInstallFrpc", "autoCheckAppUpdates"] as const) {
      if (form.value[key] === previous?.[key]) form.value[key] = settings[key];
    }
    form.value.autoUpdate = settings.autoUpdate;
  },
  { immediate: true },
);

const selectedTheme = computed(() => state.themeOverride ?? state.appState?.settings.theme ?? "dark");
const selectedThemeStyle = computed(() => state.themeStyleOverride ?? state.appState?.settings.themeStyle ?? DEFAULT_THEME_STYLE);
const selectedThemeColor = computed(() => state.themeColorOverride ?? state.appState?.settings.themeColor ?? DEFAULT_THEME_COLOR);
const paletteOptions = computed(() => {
  const mode = state.resolvedTheme === "dark" ? "dark" : "light";
  return THEME_COLORS.map((value) => {
    const roles = MATERIAL_PALETTES[value][mode];
    return { value, label: t(`settings.color.${value}`), color: roles.primary, onColor: roles.onPrimary };
  });
});
const hasChanges = computed(() => {
  const draft = form.value;
  const saved = state.appState?.settings;
  const autoSaved: (keyof api.Settings)[] = ["theme", "themeStyle", "themeColor"];
  return !!draft && !!saved && (Object.keys(draft) as (keyof api.Settings)[])
    .some((key) => !autoSaved.includes(key) && draft[key] !== saved[key]);
});
const themeOptions = computed(() => [
  { label: t("settings.theme.system"), value: "system" },
  { label: t("settings.theme.dark"), value: "dark" },
  { label: t("settings.theme.light"), value: "light" },
]);

const languageOptions = [
  { label: "简体中文", value: "zh-CN" },
  { label: "English", value: "en" },
];

const sourceOptions = computed(() => [
  { label: t("settings.source.ghproxy"), value: "ghproxy" },
  { label: t("settings.source.ghfast"), value: "ghfast" },
  { label: t("settings.source.github"), value: "github" },
]);
const runtime = computed(() => state.appState?.runtime);

const frpcVersions = ref<string[]>([]);
const selectedVersion = ref("");
const loadingVersions = ref(false);
const versionWarning = ref(false);

async function loadFrpcVersions() {
  if (loadingVersions.value || frpcVersions.value.length) return;
  loadingVersions.value = true;
  try {
    const versions = await store.loadFrpcVersions();
    frpcVersions.value = versions;
    if (!versions.includes(selectedVersion.value)) {
      selectedVersion.value = versions[0] ?? "";
    }
  } finally {
    loadingVersions.value = false;
  }
}

const versionWarningText = computed(() =>
  t("settings.versionWarning")
    .replace("{version}", selectedVersion.value)
    .replace("{latest}", runtime.value?.latestVersion ?? ""),
);

function requestInstall() {
  const latest = runtime.value?.latestVersion;
  if (latest && selectedVersion.value && selectedVersion.value !== latest) {
    versionWarning.value = true;
    return;
  }
  void store.installUpdate(false, selectedVersion.value || undefined);
}

function confirmInstall() {
  void store.installUpdate(false, selectedVersion.value);
}

async function checkUpdate() {
  await store.checkForUpdate();
  void loadFrpcVersions();
}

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

const appUpdateMessage = computed(() => {
  if (appUpdateIssue.value === "check") return t("settings.appUpdateFailed");
  if (appUpdateIssue.value === "open") return t("settings.appReleasePageFailed");
  const release = state.appRelease;
  if (checkingAppUpdate.value || !release) return "";
  if (!release.latestVersion) return t("settings.noAppRelease");
  if (!release.updateAvailable) return t("settings.noAppUpdate");
  return t("settings.appUpdateAvailable").replace("{version}", release.latestVersion);
});
const appUpdateStage = computed(() => state.appUpdateProgress?.stage ?? "");
const appUpdateBusy = computed(() => ["downloading", "verifying", "launching"].includes(appUpdateStage.value));
const appUpdateFinished = computed(() => appUpdateStage.value === "launched");
const appUpdateProgressText = computed(() => {
  if (appUpdateStage.value === "launched") return t("appUpdate.launched");
  if (appUpdateStage.value === "downloading") return t("appUpdate.downloading");
  if (appUpdateStage.value === "verifying") return t("appUpdate.verifying");
  if (appUpdateStage.value === "launching") return t("appUpdate.launching");
  return appUpdateMessage.value;
});

async function checkAppUpdate() {
  if (checkingAppUpdate.value) return;
  checkingAppUpdate.value = true;
  appUpdateIssue.value = undefined;
  try {
    await store.checkAppUpdate();
  } catch {
    appUpdateIssue.value = "check";
  } finally {
    checkingAppUpdate.value = false;
  }
}

async function openAppReleases() {
  appUpdateIssue.value = undefined;
  try {
    await api.openAppReleases();
  } catch {
    appUpdateIssue.value = "open";
  }
}
</script>

<template>
  <div v-if="form" class="settings-grid">
    <div class="settings-header">
      <div class="settings-tip">{{ t("settings.tip") }}</div>
      <n-button type="primary" :loading="state.busy" :disabled="!hasChanges" @click="save">{{ t("common.save") }}</n-button>
    </div>
    <n-card :title="t('settings.appearance')" size="small" :bordered="false" class="settings-card">
      <div class="settings-row">
        <label class="settings-row-label" for="settings-theme">{{ t("settings.theme") }}</label>
        <select id="settings-theme" :value="selectedTheme" class="field-select settings-control"
          @change="store.setTheme(($event.target as HTMLSelectElement).value)">
          <option v-for="option in themeOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
        </select>
      </div>
      <div class="settings-row">
        <label class="settings-row-label" for="settings-theme-style">{{ t("settings.themeStyle") }}</label>
        <select id="settings-theme-style" :value="selectedThemeStyle" class="field-select settings-control"
          @change="store.setThemeStyle(($event.target as HTMLSelectElement).value)">
          <option value="material">{{ t("settings.themeStyle.material") }}</option>
          <option value="glass">{{ t("settings.themeStyle.glass") }}</option>
          <option value="fluent">{{ t("settings.themeStyle.fluent") }}</option>
        </select>
      </div>
      <div class="settings-row">
        <div class="settings-row-label">{{ t("settings.themeColor") }}</div>
        <div class="palette-picker" role="radiogroup" :aria-label="t('settings.themeColor')">
          <button
            v-for="option in paletteOptions"
            :key="option.value"
            type="button"
            class="palette-swatch"
            :class="{ active: option.value === selectedThemeColor }"
            :style="{ background: option.color, color: option.onColor, '--swatch': option.color }"
            role="radio"
            :aria-checked="option.value === selectedThemeColor"
            :aria-label="option.label"
            :title="option.label"
            @click="store.setThemeColor(option.value)"
          >
            <Check v-if="option.value === selectedThemeColor" :size="13" :stroke-width="3" />
          </button>
        </div>
      </div>
      <div class="settings-row">
        <label class="settings-row-label" for="settings-language">{{ t("settings.language") }}</label>
        <select id="settings-language" v-model="form.language" class="field-select settings-control">
          <option v-for="option in languageOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
        </select>
      </div>
    </n-card>

    <n-card :title="t('settings.behavior')" size="small" :bordered="false" class="settings-card">
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.closeToTray") }}</div>
          <div class="settings-row-desc">{{ t("settings.closeToTrayDesc") }}</div>
        </div>
        <n-switch v-model:value="form.closeToTray" :aria-label="t('settings.closeToTray')" />
      </div>
      <div v-if="canConfigureLogin" class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.autoStart") }}</div>
          <div class="settings-row-desc">{{ t("settings.autoStartDesc") }}</div>
        </div>
        <n-switch v-model:value="form.autoStart" :aria-label="t('settings.autoStart')" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.autoReconnect") }}</div>
          <div class="settings-row-desc">{{ t("settings.autoReconnectDesc") }}</div>
        </div>
        <n-switch v-model:value="form.autoReconnect" :aria-label="t('settings.autoReconnect')" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.autoConnect") }}</div>
          <div class="settings-row-desc">{{ t("settings.autoConnectDesc") }}</div>
        </div>
        <n-switch v-model:value="form.autoConnect" :aria-label="t('settings.autoConnect')" />
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.startMinimized") }}</div>
          <div class="settings-row-desc">{{ t("settings.startMinimizedDesc") }}</div>
        </div>
        <n-switch v-model:value="form.startMinimized" :aria-label="t('settings.startMinimized')" />
      </div>
    </n-card>

    <n-card :title="t('settings.update')" size="small" :bordered="false" class="settings-card settings-card--wide">
      <div class="settings-wide">
        <div class="settings-wide-col">
          <div class="settings-row">
            <label class="settings-row-label" for="settings-source">{{ t("settings.source") }}</label>
            <select id="settings-source" v-model="form.frpcSource" class="field-select settings-control">
              <option v-for="option in sourceOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
            </select>
          </div>
          <div class="settings-row">
            <label class="settings-row-label" for="settings-frpc-version">{{ t("settings.frpcVersion") }}</label>
            <select
              id="settings-frpc-version"
              v-model="selectedVersion"
              class="field-select settings-control"
              :disabled="loadingVersions || state.busy || !!state.download?.active"
            >
              <option v-for="version in frpcVersions" :key="version" :value="version">
                {{ version }}<template v-if="version === runtime?.latestVersion"> ({{ t("settings.latestTag") }})</template>
              </option>
            </select>
          </div>
          <div class="settings-row">
            <div>
              <div class="settings-row-label">{{ t("settings.autoUpdate") }}</div>
              <div class="settings-row-desc">{{ t("settings.autoUpdateDesc") }}</div>
            </div>
            <n-switch
              :value="form.autoInstallFrpc === true"
              :aria-label="t('settings.autoUpdate')"
              @update:value="form.autoInstallFrpc = $event"
            />
          </div>
          <div class="settings-row">
            <div>
              <div class="settings-row-label">{{ t("settings.version") }}</div>
              <div class="settings-row-desc">{{ state.appState?.runtime.version || "—" }}</div>
            </div>
          </div>
        </div>
        <div class="settings-wide-col">
          <div class="settings-row">
            <div>
              <div class="settings-row-label">{{ t("settings.latest") }}</div>
              <div class="settings-row-desc">{{ state.appState?.runtime.latestVersion || "—" }}</div>
            </div>
          </div>
          <div class="settings-row settings-row--actions">
            <div class="frpc-update-actions">
              <n-button size="small" :loading="state.busy" @click="checkUpdate">
                <template #icon><RefreshCw :size="14" /></template>
                {{ t("settings.checkUpdate") }}
              </n-button>
              <n-button
                size="small"
                type="primary"
                :loading="state.busy"
                :disabled="!runtime?.probed || !selectedVersion || selectedVersion === runtime.version || state.download?.active || hasRunningProcesses"
                @click="requestInstall"
              >
                <template #icon><Download :size="14" /></template>
                {{ t(runtime?.installed ? "settings.installUpdate" : "dashboard.installNow") }}
              </n-button>
            </div>
          </div>
          <div v-if="state.download && (state.download.active || state.download.stage === 'error')" class="download-progress">
            <div class="download-progress-label">
              <span>{{ downloadStageLabel || (state.download.stage === "error" ? t("settings.downloadError") : "") }}</span>
              <span class="download-progress-meta">
                <span class="download-progress-pct">{{ state.download.percent }}%</span>
                <n-button
                  v-if="state.download.active"
                  size="tiny"
                  quaternary
                  :disabled="state.busy"
                  @click="store.cancelUpdate()"
                >
                  {{ t("common.cancel") }}
                </n-button>
              </span>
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
        </div>
      </div>
    </n-card>

    <n-card :title="t('settings.about')" size="small" :bordered="false" class="settings-card settings-card--wide">
      <div class="about-panel">
        <div class="about-brand">
          <img class="about-logo" src="/icon.png" alt="" draggable="false" />
          <div class="about-info">
            <div class="about-name">
              <span>{{ t("app.name") }}</span>
              <span class="about-version">v{{ appVersion || "—" }}</span>
            </div>
            <div class="about-desc">{{ t("settings.aboutDesc") }}</div>
            <div class="about-meta">{{ t("settings.copyright") }}</div>
          </div>
        </div>
        <div class="about-actions">
          <n-button size="small" @click="store.openLegal('privacy')">
            {{ t("settings.privacy") }}
          </n-button>
          <n-button size="small" @click="store.openLegal('licenses')">
            {{ t("settings.licenses") }}
          </n-button>
        </div>
      </div>
      <div class="settings-row">
        <div>
          <div class="settings-row-label">{{ t("settings.autoCheckAppUpdates") }}</div>
          <div class="settings-row-desc">{{ t("settings.autoCheckAppUpdatesDesc") }}</div>
        </div>
        <n-switch
          :value="form.autoCheckAppUpdates === true"
          :aria-label="t('settings.autoCheckAppUpdates')"
          @update:value="form.autoCheckAppUpdates = $event"
        />
      </div>
      <div class="settings-row app-update-row">
        <span class="settings-row-desc" role="status">{{ appUpdateMessage }}</span>
        <div class="about-actions">
          <n-button
            v-if="state.appRelease?.updateAvailable"
            size="small"
            type="primary"
            :loading="state.busy"
            :disabled="state.busy || appUpdateBusy || appUpdateFinished"
            @click="store.downloadAppUpdate()"
          >
            {{ t("appUpdate.downloadInstall") }}
          </n-button>
          <n-button v-if="state.appRelease?.latestVersion" size="small" @click="openAppReleases">
            {{ t("settings.viewAppReleases") }}
          </n-button>
          <n-button size="small" :loading="checkingAppUpdate" @click="checkAppUpdate">
            {{ t("settings.checkAppUpdate") }}
          </n-button>
        </div>
      </div>
      <div v-if="state.appUpdateProgress" class="settings-row app-update-progress">
        <div class="app-update-progress-copy">
          <span class="settings-row-desc" role="status">{{ appUpdateProgressText }}</span>
          <n-progress
            v-if="appUpdateBusy"
            type="line"
            :percentage="state.appUpdateProgress.percent"
            :show-indicator="false"
            :height="6"
          />
          <div v-if="state.appUpdateProgress.error" class="download-error">{{ state.appUpdateProgress.error }}</div>
        </div>
      </div>
    </n-card>

    <n-modal
      v-model:show="versionWarning"
      preset="dialog"
      :title="t('settings.versionWarningTitle')"
      :content="versionWarningText"
      :positive-text="t('common.confirm')"
      :negative-text="t('common.cancel')"
      @positive-click="confirmInstall"
    />
  </div>
</template>

<style scoped>
.frpc-update-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.palette-picker {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
}

.palette-swatch {
  display: grid;
  width: 23px;
  height: 23px;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 50%;
  cursor: pointer;
  transition: box-shadow 140ms ease, transform 140ms ease;
}

.palette-swatch:hover {
  transform: scale(1.08);
}

.palette-swatch.active {
  box-shadow: 0 0 0 2px var(--yy-bg-elevated), 0 0 0 4px var(--swatch);
}

.app-update-row {
  margin-top: 12px;
  gap: 12px;
}

.app-update-progress-copy {
  display: grid;
  gap: 8px;
  width: 100%;
}

.download-progress-meta {
  display: flex;
  align-items: center;
  gap: 6px;
}
</style>
