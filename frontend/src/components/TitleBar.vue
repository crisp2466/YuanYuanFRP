<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import { Minus, Square, Copy, X } from "lucide-vue-next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { t } from "../i18n";

const win = getCurrentWindow();
const maximized = ref(false);
let poll: ReturnType<typeof setInterval> | null = null;

async function refreshMaximised() {
  try {
    maximized.value = await win.isMaximized();
  } catch {
    /* ignore */
  }
}

async function minimise() {
  try {
    await win.minimize();
  } catch {
    /* ignore */
  }
}

async function toggleMaximise() {
  try {
    await win.toggleMaximize();
    setTimeout(refreshMaximised, 120);
  } catch {
    /* ignore */
  }
}

async function close() {
  // Emits CloseRequested, which the Rust side turns into "hide to tray".
  try {
    await win.close();
  } catch {
    /* ignore */
  }
}

onMounted(() => {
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
      <div class="titlebar-mark" aria-hidden="true" data-tauri-drag-region></div>
      <span class="titlebar-title" data-tauri-drag-region>{{ t("app.name") }}</span>
    </div>
    <div class="titlebar-controls">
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
  height: 42px;
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 14px;
  background: var(--yy-bg-sunken);
  border-bottom: 1px solid var(--yy-border);
  user-select: none;
}
.titlebar-brand {
  display: flex;
  align-items: center;
  gap: 9px;
}
.titlebar-mark {
  width: 18px;
  height: 18px;
  border-radius: 6px;
  background: radial-gradient(120% 120% at 30% 20%, var(--yy-primary), var(--yy-accent));
  pointer-events: none;
}
.titlebar-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--yy-text-muted);
  letter-spacing: 0.2px;
  pointer-events: none;
}
.titlebar-controls {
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
