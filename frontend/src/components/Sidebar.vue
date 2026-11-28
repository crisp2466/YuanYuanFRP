<script setup lang="ts">
import { nextTick, ref } from "vue";
import {
  Activity,
  CircleMinus,
  Copy,
  Ellipsis,
  Pencil,
  Plus,
  ScrollText,
  Settings,
  Trash2,
} from "lucide-vue-next";
import { NPopover, NPopconfirm } from "naive-ui";
import { useStore } from "../store";
import { t } from "../i18n";

const store = useStore();
const { state, profiles, activeProfile, processes } = store;
const menuProfileId = ref("");
const addProfileButton = ref<HTMLButtonElement | null>(null);
const pages = [
  { view: "processes", icon: Activity },
  { view: "logs", icon: ScrollText },
  { view: "settings", icon: Settings },
] as const;

function endpoint(address: string, port: number) {
  const host = address.includes(":") && !address.startsWith("[") ? "[" + address + "]" : address;
  return host + ":" + port;
}

function isActiveProfile(id: string) {
  return activeProfile.value?.id === id;
}

function isCurrentProfile(id: string) {
  return state.view === "profile" && isActiveProfile(id);
}

function profileStatus(id: string) {
  const process = processes.value.find((item) => item.profileId === id);
  return process?.reconnecting ? "reconnecting" : process?.status ?? (isCurrentProfile(id) ? "stopped" : undefined);
}

function profileRunning(id: string) {
  return processes.value.some((process) => process.profileId === id && process.running);
}

async function showMenu(id: string, open: boolean) {
  if (!open) {
    if (menuProfileId.value === id) menuProfileId.value = "";
    return;
  }
  menuProfileId.value = id;
  await nextTick();
  document.getElementById("profile-menu-" + id)?.querySelector<HTMLButtonElement>("button:enabled")?.focus();
}

function closeMenu(id: string) {
  menuProfileId.value = "";
  document.getElementById("profile-actions-" + id)?.focus();
}

function runAction(id: string, action: () => void | Promise<void>) {
  closeMenu(id);
  void action();
}

async function deleteProfile(id: string) {
  const index = profiles.value.findIndex((profile) => profile.id === id);
  closeMenu(id);
  await store.deleteProfile(id);
  if (profiles.value.some((profile) => profile.id === id)) return;

  await nextTick();
  const nextProfile = profiles.value[Math.min(index, profiles.value.length - 1)];
  if (nextProfile) {
    document.getElementById("profile-select-" + nextProfile.id)?.focus();
  } else {
    addProfileButton.value?.focus();
  }
}
</script>

<template>
  <nav class="sidebar" :aria-label="t('nav.main')">
    <section class="sidebar-profiles" aria-labelledby="profiles-heading">
      <div class="sidebar-section-header">
        <h2 id="profiles-heading">{{ t("profiles.title") }}</h2>
        <button
          ref="addProfileButton"
          type="button"
          class="icon-button"
          :aria-label="t('profiles.add')"
          :title="t('profiles.add')"
          :disabled="!state.loaded || state.busy"
          @click="store.openProfileNew()"
        >
          <Plus :size="17" :stroke-width="1.8" aria-hidden="true" />
        </button>
      </div>
      <ul v-if="profiles.length" class="profile-list">
        <li v-for="profile in profiles" :key="profile.id" class="profile-row" :class="{ selected: isCurrentProfile(profile.id) }">
          <button
            :id="'profile-select-' + profile.id"
            type="button"
            class="profile-select"
            :aria-current="isCurrentProfile(profile.id) ? 'page' : undefined"
            :disabled="state.busy"
            @click="store.activateProfile(profile.id)"
          >
            <span class="profile-name" :title="profile.name">{{ profile.name }}</span>
            <span class="profile-meta" :title="endpoint(profile.serverAddr, profile.serverPort)">
              {{ endpoint(profile.serverAddr, profile.serverPort) }}
            </span>
          </button>
          <span
            v-if="profileStatus(profile.id)"
            class="status-dot"
            :class="profileStatus(profile.id)"
            :title="t('dashboard.status.' + profileStatus(profile.id))"
            :aria-label="t('dashboard.status.' + profileStatus(profile.id))"
            role="img"
          ></span>
          <n-popover
            trigger="click"
            placement="bottom-end"
            :show-arrow="false"
            :show="menuProfileId === profile.id"
            :content-style="{ padding: '4px' }"
            @update:show="(open) => showMenu(profile.id, open)"
          >
            <template #trigger>
              <button
                :id="'profile-actions-' + profile.id"
                type="button"
                class="icon-button profile-actions-button"
                :aria-label="t('profiles.actions') + ': ' + profile.name"
                :aria-controls="menuProfileId === profile.id ? 'profile-menu-' + profile.id : undefined"
                :aria-expanded="menuProfileId === profile.id"
                :title="t('profiles.actions')"
                :disabled="state.busy"
                @keydown.esc.prevent="closeMenu(profile.id)"
              >
                <Ellipsis :size="17" aria-hidden="true" />
              </button>
            </template>
            <div
              :id="'profile-menu-' + profile.id"
              class="profile-menu"
              role="group"
              :aria-label="t('profiles.actions')"
              @keydown.esc.stop.prevent="closeMenu(profile.id)"
            >
              <button
                type="button"
                class="menu-button"
                :title="profileRunning(profile.id) ? t('profiles.stopBeforeEditing') : undefined"
                :disabled="state.busy || profileRunning(profile.id)"
                @click="runAction(profile.id, () => store.openProfileEdit(profile.id))"
              >
                <Pencil :size="15" aria-hidden="true" /> {{ t("common.edit") }}
              </button>
              <button
                type="button"
                class="menu-button"
                :disabled="state.busy"
                @click="runAction(profile.id, () => store.duplicateProfile(profile.id))"
              >
                <Copy :size="15" aria-hidden="true" /> {{ t("common.duplicate") }}
              </button>
              <button
                v-if="isActiveProfile(profile.id)"
                type="button"
                class="menu-button"
                :disabled="state.busy"
                @click="runAction(profile.id, () => store.activateProfile(''))"
              >
                <CircleMinus :size="15" aria-hidden="true" /> {{ t("profiles.deselect") }}
              </button>
              <n-popconfirm
                :to="false"
                :show-icon="false"
                placement="right-start"
                :positive-text="t('common.delete')"
                :negative-text="t('common.cancel')"
                :positive-button-props="{ type: 'error' }"
                @positive-click="deleteProfile(profile.id)"
              >
                <template #trigger>
                  <button
                    type="button"
                    class="menu-button menu-button-danger"
                    :title="isActiveProfile(profile.id) ? t('profiles.deselectBeforeDeleting') : undefined"
                    :disabled="state.busy || isActiveProfile(profile.id) || profileRunning(profile.id)"
                  >
                    <Trash2 :size="15" aria-hidden="true" /> {{ t("common.delete") }}
                  </button>
                </template>
                {{ t("profiles.deleteConfirm") }}
              </n-popconfirm>
            </div>
          </n-popover>
        </li>
      </ul>
      <button
        v-else-if="state.loaded"
        type="button"
        class="profile-list-empty"
        :aria-current="state.view === 'profile' ? 'page' : undefined"
        @click="store.setView('profile')"
      >
        {{ t("profiles.empty") }}
      </button>
    </section>
    <div class="sidebar-nav">
      <button
        v-for="page in pages"
        :key="page.view"
        type="button"
        class="nav-item"
        :aria-current="state.view === page.view ? 'page' : undefined"
        :disabled="!state.loaded"
        @click="store.setView(page.view)"
      >
        <component :is="page.icon" :size="16" :stroke-width="1.8" aria-hidden="true" />
        <span>{{ t("nav." + page.view) }}</span>
      </button>
    </div>
  </nav>
</template>
