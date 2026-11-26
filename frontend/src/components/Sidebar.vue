<script setup lang="ts">
import { computed } from "vue";
import {
  LayoutDashboard,
  Network,
  ScrollText,
  Settings as SettingsIcon,
  Plus,
  Pencil,
  Copy,
  Trash2,
} from "lucide-vue-next";
import { useStore } from "../store";
import { t } from "../i18n";

const store = useStore();
const { state, activeProfile } = useStore();

const profiles = computed(() => state.appState?.profiles ?? []);

function statusClass(id: string) {
  if (!state.appState?.running) return "";
  if (state.appState.activeProfileId === id) return "running";
  return "";
}
</script>

<template>
  <aside class="sidebar">
    <div class="brand">
      <div class="brand-mark" aria-hidden="true"></div>
      <div class="brand-name">{{ t("app.name") }}</div>
    </div>

    <div class="section-label">{{ t("profiles.title") }}</div>
    <button class="nav-item" style="color: var(--yy-primary)" @click="store.openProfileNew()">
      <Plus :size="16" />
      <span>{{ t("profiles.add") }}</span>
    </button>

    <div class="profile-list">
      <div v-if="profiles.length === 0" class="empty" style="padding: 20px 8px">{{ t("profiles.empty") }}</div>
      <div
        v-for="p in profiles"
        :key="p.id"
        class="profile-card"
        :class="{ active: p.id === state.appState?.activeProfileId }"
        @click="store.activateProfile(p.id)"
      >
        <div class="profile-card-row">
          <div class="profile-name">{{ p.name }}</div>
          <span class="status-dot" :class="statusClass(p.id)"></span>
        </div>
        <div class="profile-card-row">
          <div class="profile-meta">{{ p.serverAddr }}:{{ p.serverPort }}</div>
          <div style="display: flex; gap: 6px; color: var(--yy-text-dim)">
            <Pencil :size="13" @click.stop="store.openProfileEdit(p.id)" />
            <Copy :size="13" @click.stop="store.duplicateProfile(p.id)" />
            <Trash2 :size="13" @click.stop="store.deleteProfile(p.id)" />
          </div>
        </div>
      </div>
    </div>

    <div class="sidebar-footer">
      <button class="nav-item" :class="{ active: state.view === 'dashboard' }" @click="store.setView('dashboard')">
        <LayoutDashboard :size="16" /> <span>{{ t("nav.dashboard") }}</span>
      </button>
      <button class="nav-item" :class="{ active: state.view === 'tunnels' }" @click="store.setView('tunnels')">
        <Network :size="16" /> <span>{{ t("nav.tunnels") }}</span>
      </button>
      <button class="nav-item" :class="{ active: state.view === 'logs' }" @click="store.setView('logs'); store.loadLogs()">
        <ScrollText :size="16" /> <span>{{ t("nav.logs") }}</span>
      </button>
      <button class="nav-item" :class="{ active: state.view === 'settings' }" @click="store.setView('settings')">
        <SettingsIcon :size="16" /> <span>{{ t("nav.settings") }}</span>
      </button>
    </div>
  </aside>
</template>
