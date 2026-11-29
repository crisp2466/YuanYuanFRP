<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import { Minus, Square, Copy, X } from "lucide-vue-next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { t } from "../i18n";
import { isTauriApp } from "../api";

const props = defineProps<{ nativeControls: boolean }>();

const win = isTauriApp() && !props.nativeControls ? getCurrentWindow() : null;
const maximized = ref(false);
let poll: ReturnType<typeof setInterval> | null = null;

async function refreshMaximised() {
  try {
    maximized.value = (await win?.isMaximized()) ?? false;
  } catch {
    /* ignore */
  }
}

async function minimise() {
  try {
    await win?.minimize();
  } catch {
    /* ignore */
  }
}

async function toggleMaximise() {
  try {
    await win?.toggleMaximize();
    setTimeout(refreshMaximised, 120);
  } catch {
    /* ignore */
  }
}

async function close() {
  // Emits CloseRequested, which the Rust side turns into "hide to tray".
  try {
    await win?.close();
  } catch {
    /* ignore */
  }
}

onMounted(() => {
  if (!win) return;
  refreshMaximised();
  poll = setInterval(refreshMaximised, 800);
});

onUnmounted(() => {
  if (poll) clearInterval(poll);
});
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="titlebar-brand" data-tauri-drag-region>
      <img class="titlebar-mark" src="/icon.png" alt="" draggable="false" data-tauri-drag-region />
      <span class="titlebar-title" data-tauri-drag-region>{{ t("app.name") }}</span>
    </div>
    <div v-if="win" class="titlebar-controls">
      <button class="tb-btn" :title="t('titlebar.minimize')" @click="minimise">
        <Minus :size="16" />
      </button>
      <button
        class="tb-btn"
        :title="maximized ? t('titlebar.restore') : t('titlebar.maximize')"
        @click="toggleMaximise"
      >
        <Copy v-if="maximized" :size="13" />
        <Square v-else :size="13" />
      </button>
      <button class="tb-btn tb-close" :title="t('titlebar.close')" @click="close">
        <X :size="16" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  grid-area: titlebar;
  display: flex;
  align-items: center;
  min-width: 0;
  background: var(--yy-bg-sunken);
  border-bottom: 1px solid var(--yy-border);
  user-select: none;
}
.titlebar-brand {
  flex: 1;
  display: flex;
  align-items: center;
  align-self: stretch;
  gap: 10px;
  min-width: 0;
  padding-inline: var(--yy-content-padding);
}
.titlebar-mark {
  flex: none;
  width: 20px;
  height: 20px;
  border-radius: 5px;
  object-fit: contain;
  pointer-events: none;
}
.titlebar-title {
  font-size: 13px;
  font-weight: 550;
  color: var(--yy-text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  pointer-events: none;
}
.titlebar-controls {
  flex: none;
  display: flex;
  align-items: center;
  height: 100%;
}
.tb-btn {
  width: 46px;
  height: 100%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  background: transparent;
  color: var(--yy-text-muted);
  cursor: pointer;
  transition: background 0.12s, color 0.12s;
}
.tb-btn:hover {
  background: var(--yy-bg-elevated);
  color: var(--yy-text);
}
.tb-close:hover {
  background: #e5484d;
  color: #fff;
}
</style>
