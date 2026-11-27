<script setup lang="ts">
import { computed, onMounted } from "vue";
import { NConfigProvider, NMessageProvider, darkTheme, type GlobalThemeOverrides } from "naive-ui";
import TitleBar from "./components/TitleBar.vue";
import Sidebar from "./components/Sidebar.vue";
import Dashboard from "./components/Dashboard.vue";
import Tunnels from "./components/Tunnels.vue";
import LogsView from "./components/LogsView.vue";
import SettingsView from "./components/SettingsView.vue";
import ProfileModal from "./components/ProfileModal.vue";
import ProxyModal from "./components/ProxyModal.vue";
import LegalModal from "./components/LegalModal.vue";
import { useStore } from "./store";
import { t } from "./i18n";

const store = useStore();
const { state } = store;

onMounted(() => {
  store.init();
});

const isDark = computed(() => state.resolvedTheme === "dark");

const themeOverrides = computed<GlobalThemeOverrides>(() => ({
  common: {
    primaryColor: isDark.value ? "#52ffb3" : "#12b886",
    primaryColorHover: isDark.value ? "#6dffbf" : "#20c997",
    primaryColorPressed: isDark.value ? "#2bd49a" : "#099268",
    borderRadius: "10px",
    borderRadiusSmall: "8px",
  },
}));

const topbarTitle = computed(() => {
  switch (state.view) {
    case "dashboard":
      return t("nav.dashboard");
    case "tunnels":
      return t("nav.tunnels");
    case "logs":
      return t("nav.logs");
    case "settings":
      return t("nav.settings");
    default:
      return t("app.name");
  }
});
</script>

<template>
  <n-config-provider :theme="isDark ? darkTheme : null" :theme-overrides="themeOverrides">
    <n-message-provider>
      <div class="app-shell">
        <TitleBar />
        <div class="layout">
          <Sidebar />
          <main class="main">
            <header class="topbar">
              <div class="topbar-title">{{ topbarTitle }}</div>
            </header>
            <section class="content">
              <Dashboard v-if="state.view === 'dashboard'" />
              <Tunnels v-else-if="state.view === 'tunnels'" />
              <LogsView v-else-if="state.view === 'logs'" />
              <SettingsView v-else-if="state.view === 'settings'" />
            </section>
          </main>
        </div>
      </div>
      <ProfileModal
        :open="state.profileModalOpen"
        :profile="state.editingProfile"
        :is-new="state.profileIsNew"
        @save="store.saveProfile"
        @close="state.profileModalOpen = false"
      />
      <ProxyModal
        :open="state.proxyModalOpen"
        :proxy="state.editingProxy"
        :is-new="state.proxyIsNew"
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
    </n-message-provider>
  </n-config-provider>
</template>
