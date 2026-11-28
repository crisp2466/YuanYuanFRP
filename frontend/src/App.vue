<script setup lang="ts">
import { computed, onMounted, watch } from "vue";
import { NButton, NConfigProvider, NMessageProvider, NModal, darkTheme, type GlobalThemeOverrides } from "naive-ui";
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
import { t } from "./i18n";

const store = useStore();
const { state, profiles, activeProfile } = store;
const nativeWindowControls = isTauriApp() && navigator.userAgent.includes("Macintosh");
const proxyProfile = computed(() => profiles.value.find((p) => p.id === state.proxyProfileId) ?? null);
const pageKey = computed(() => state.view === "profile" ? `profile:${activeProfile.value?.id ?? ""}` : state.view);

onMounted(() => {
  store.init();
});

watch(() => state.loaded && state.legalAccepted, (ready) => {
  if (ready) void store.checkAppUpdateOnLaunch();
});

const showAppUpdate = computed(() => Boolean(state.appUpdateVersion)
  && !state.legalOpen && !state.profileModalOpen && !state.proxyModalOpen);
const isDark = computed(() => state.resolvedTheme === "dark");

const themeOverrides = computed<GlobalThemeOverrides>(() => ({
  common: {
    fontFamily: "var(--yy-font)",
    fontFamilyMono: "var(--yy-mono)",
    primaryColor: isDark.value ? "#a4cdb4" : "#275f48",
    primaryColorHover: isDark.value ? "#b5d8c3" : "#316f56",
    primaryColorPressed: isDark.value ? "#88b49a" : "#204c3a",
    primaryColorSuppl: isDark.value ? "#a4cdb4" : "#275f48",
    successColor: isDark.value ? "#99c4a8" : "#286248",
    warningColor: isDark.value ? "#dfb779" : "#805611",
    errorColor: isDark.value ? "#ed9e97" : "#a13c36",
    errorColorHover: isDark.value ? "#f5aca5" : "#b84a43",
    errorColorPressed: isDark.value ? "#dc8982" : "#88302b",
    textColor1: isDark.value ? "#eef0ea" : "#222822",
    textColor2: isDark.value ? "#b3bbb1" : "#545f55",
    textColor3: isDark.value ? "#a0aa9f" : "#606b61",
    borderColor: isDark.value ? "#535c54" : "#c6cbc2",
    dividerColor: isDark.value ? "#363d37" : "#dcded6",
    bodyColor: isDark.value ? "#181b19" : "#f8f7f4",
    cardColor: isDark.value ? "#212522" : "#ffffff",
    modalColor: isDark.value ? "#212522" : "#ffffff",
    popoverColor: isDark.value ? "#292e2a" : "#ffffff",
    hoverColor: isDark.value ? "#2a312b" : "#e7e9e2",
    borderRadius: "7px",
    borderRadiusSmall: "6px",
  },
}));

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
        :show="showAppUpdate"
        preset="dialog"
        class="app-update-dialog"
        :show-icon="false"
        :closable="false"
        :mask-closable="false"
        aria-modal="true"
        :aria-label="t('appUpdate.title')"
        :title="t('appUpdate.title')"
        :content="t('settings.appUpdateAvailable').replace('{version}', state.appUpdateVersion)"
        :positive-text="t('settings.viewAppReleases')"
        :negative-text="t('appUpdate.later')"
        @positive-click="store.openAppUpdateReleases"
        @update:show="(show) => { if (!show) state.appUpdateVersion = '' }"
      />
    </n-message-provider>
  </n-config-provider>
</template>
