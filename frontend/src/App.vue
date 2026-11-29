<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { NButton, NConfigProvider, NMessageProvider, NModal, NProgress, darkTheme } from "naive-ui";
import { FileCode } from "lucide-vue-next";
import TitleBar from "./components/TitleBar.vue";
import Sidebar from "./components/Sidebar.vue";
import Dashboard from "./components/Dashboard.vue";
import ProcessesView from "./components/ProcessesView.vue";
import LogsView from "./components/LogsView.vue";
import SettingsView from "./components/SettingsView.vue";
import ProfileModal from "./components/ProfileModal.vue";
import ProxyModal from "./components/ProxyModal.vue";
import LegalModal from "./components/LegalModal.vue";
import { isTauriApp } from "./api";
import { useStore } from "./store";
import { naiveOverrides } from "./theme";
import { t } from "./i18n";

const store = useStore();
const { state, profiles, activeProfile } = store;
const nativeWindowControls = isTauriApp() && navigator.userAgent.includes("Macintosh");
const proxyProfile = computed(() => profiles.value.find((p) => p.id === state.proxyProfileId) ?? null);
const pageKey = computed(() => state.view === "profile" ? `profile:${activeProfile.value?.id ?? ""}` : state.view);

onMounted(() => {
  store.init();
});

type UpdatePreference = "autoInstallFrpc" | "autoCheckAppUpdates";
const startupConsent = ref<UpdatePreference>();
const startupConsentOpen = ref(false);
const savingStartupConsent = ref(false);
const pendingStartupConsents: UpdatePreference[] = [];
let startupHandled = false;

function showNextStartupConsent() {
  if (startupConsentOpen.value) return;
  startupConsent.value = pendingStartupConsents.shift();
  startupConsentOpen.value = startupConsent.value !== undefined;
}

watch(() => state.loaded && state.legalAccepted && state.appState?.runtime.probed, (ready) => {
  const snapshot = state.appState;
  if (!ready || !snapshot || startupHandled || !isTauriApp()) return;
  startupHandled = true;
  const { settings, runtime } = snapshot;
  if (!runtime.installed && settings.autoInstallFrpc === null) {
    pendingStartupConsents.push("autoInstallFrpc");
  }
  if (settings.autoCheckAppUpdates === null) {
    pendingStartupConsents.push("autoCheckAppUpdates");
  } else if (settings.autoCheckAppUpdates) {
    void store.checkAppUpdateOnLaunch();
  }
  showNextStartupConsent();
});

const canShowUpdateDialogs = computed(() => !state.legalOpen && !state.profileModalOpen && !state.proxyModalOpen);
const showAppUpdate = computed(() => Boolean(state.appUpdateVersion)
  && canShowUpdateDialogs.value && !startupConsent.value);
const appUpdateStage = computed(() => state.appUpdateProgress?.stage ?? "");
const appUpdateBusy = computed(() => ["downloading", "verifying", "launching"].includes(appUpdateStage.value));
const appUpdateFinished = computed(() => appUpdateStage.value === "launched");
const appUpdatePercent = computed(() => state.appUpdateProgress?.percent ?? 0);
const appUpdateText = computed(() => {
  if (appUpdateStage.value === "launched") return t("appUpdate.launched");
  if (appUpdateStage.value === "downloading") return t("appUpdate.downloading");
  if (appUpdateStage.value === "verifying") return t("appUpdate.verifying");
  if (appUpdateStage.value === "launching") return t("appUpdate.launching");
  return t("settings.appUpdateAvailable").replace("{version}", state.appUpdateVersion);
});
const appUpdatePositiveText = computed(() => {
  if (appUpdateFinished.value) return t("appUpdate.opened");
  if (appUpdateBusy.value) return t("appUpdate.working");
  return t("appUpdate.downloadInstall");
});

function handleAppUpdateClick() {
  if (!state.busy && !appUpdateBusy.value && !appUpdateFinished.value) void store.downloadAppUpdate();
  return false;
}

const askingAboutFrpc = computed(() => startupConsent.value === "autoInstallFrpc");
const startupConsentTitle = computed(() => t(askingAboutFrpc.value ? "frpcConsent.title" : "appUpdate.checkTitle"));

async function respondToStartupConsent(allowed: boolean) {
  const preference = startupConsent.value;
  const settings = state.appState?.settings;
  if (!preference || !settings || !startupConsentOpen.value || state.busy || savingStartupConsent.value) return false;
  savingStartupConsent.value = true;
  await store.updateSettings({ ...settings, [preference]: allowed });
  savingStartupConsent.value = false;
  startupConsentOpen.value = false;
  if (allowed && state.appState?.settings[preference] === true) {
    if (preference === "autoInstallFrpc") void store.installUpdate(true);
    else void store.checkAppUpdateOnLaunch();
  }
  return false;
}

const isDark = computed(() => state.resolvedTheme === "dark");

const themeOverrides = computed(() => naiveOverrides(state.tokens));

const pageTitle = computed(() => t(state.view === "profile" ? "dashboard.title" : `nav.${state.view}`));
const showPageTitle = computed(() => state.loaded && (state.view !== "profile" || activeProfile.value !== null));
</script>

<template>
  <n-config-provider :theme="isDark ? darkTheme : null" :theme-overrides="themeOverrides">
    <n-message-provider>
      <div class="app-shell" :class="{ 'app-shell--native-controls': nativeWindowControls }">
        <div v-if="nativeWindowControls" class="sidebar-titlebar" data-tauri-drag-region aria-hidden="true"></div>
        <TitleBar :native-controls="nativeWindowControls" />
        <Sidebar />
        <main class="main" :aria-busy="!state.loaded">
          <h1 v-if="showPageTitle" class="page-title">{{ pageTitle }}</h1>
          <div v-if="state.loaded" :key="pageKey" class="content" :class="{ 'content-centered': !showPageTitle }">
            <template v-if="state.view === 'profile'">
              <Dashboard v-if="activeProfile" :profile="activeProfile" />
              <div v-else-if="!profiles.length" class="workspace-empty">
                <section class="profile-empty-card" aria-labelledby="profile-empty-title">
                  <FileCode :size="30" :stroke-width="1.8" aria-hidden="true" />
                  <h1 id="profile-empty-title">{{ t("profiles.emptyTitle") }}</h1>
                  <p>{{ t("profiles.emptyDescription") }}</p>
                  <n-button type="primary" :disabled="state.busy" @click="store.openProfileNew()">
                    {{ t("profiles.add") }}
                  </n-button>
                </section>
              </div>
              <p v-else class="workspace-empty" role="status">{{ t("dashboard.selectProfile") }}</p>
            </template>
            <ProcessesView v-else-if="state.view === 'processes'" />
            <LogsView v-else-if="state.view === 'logs'" />
            <SettingsView v-else />
          </div>
        </main>
      </div>
      <ProfileModal
        :open="state.profileModalOpen"
        :profile="state.editingProfile"
        :is-new="state.profileIsNew"
        :busy="state.busy"
        @save="store.saveProfile"
        @close="state.profileModalOpen = false"
      />
      <ProxyModal
        :open="state.proxyModalOpen"
        :proxy="state.editingProxy"
        :profile="proxyProfile"
        :is-new="state.proxyIsNew"
        :busy="state.busy"
        @save="store.saveProxy"
        @close="state.proxyModalOpen = false"
      />
      <LegalModal
        :open="state.legalOpen"
        :consent="state.legalConsent"
        :initial-tab="state.legalTab"
        @close="store.closeLegal"
        @agree="store.acceptLegal"
        @decline="store.declineLegal"
      />
      <n-modal
        :show="canShowUpdateDialogs && startupConsentOpen"
        preset="dialog"
        class="startup-consent-dialog"
        :show-icon="false"
        :closable="false"
        :mask-closable="false"
        :close-on-esc="!savingStartupConsent"
        :loading="savingStartupConsent"
        :positive-button-props="{ disabled: state.busy }"
        :negative-button-props="{ disabled: state.busy }"
        aria-modal="true"
        :aria-label="startupConsentTitle"
        :title="startupConsentTitle"
        :content="t(askingAboutFrpc ? 'frpcConsent.description' : 'appUpdate.checkDescription')"
        :positive-text="t(askingAboutFrpc ? 'frpcConsent.allow' : 'appUpdate.allow')"
        :negative-text="t('appUpdate.manualOnly')"
        @positive-click="() => respondToStartupConsent(true)"
        @negative-click="() => respondToStartupConsent(false)"
        @update:show="(show) => { if (!show) startupConsentOpen = false }"
        @after-leave="showNextStartupConsent"
      />
      <n-modal
        :show="showAppUpdate"
        preset="dialog"
        class="app-update-dialog"
        :show-icon="false"
        :closable="false"
        :mask-closable="false"
        aria-modal="true"
        :aria-label="t('appUpdate.title')"
        :title="t('appUpdate.title')"
        :positive-text="appUpdatePositiveText"
        :negative-text="t('appUpdate.later')"
        :positive-button-props="{ disabled: state.busy || appUpdateBusy || appUpdateFinished, loading: state.busy }"
        :negative-button-props="{ disabled: state.busy }"
        @positive-click="handleAppUpdateClick"
        @update:show="(show) => { if (!show) state.appUpdateVersion = ''; }"
      >
        <div class="app-update-dialog-body">
          <div>{{ appUpdateText }}</div>
          <n-progress
            v-if="appUpdateBusy"
            type="line"
            :percentage="appUpdatePercent"
            :show-indicator="false"
            :height="6"
          />
          <div v-if="state.appUpdateProgress?.error" class="download-error">{{ state.appUpdateProgress.error }}</div>
        </div>
      </n-modal>
    </n-message-provider>
  </n-config-provider>
</template>

<style scoped>
.app-update-dialog-body {
  display: grid;
  gap: 12px;
  line-height: 1.55;
}
</style>
