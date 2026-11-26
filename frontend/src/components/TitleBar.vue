<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import { Minus, Square, Copy, X } from "lucide-vue-next";
import { Window } from "@wailsio/runtime";
import { t } from "../i18n";

const maximized = ref(false);

let poll: ReturnType<typeof setInterval> | null = null;

async function refreshMaximised() {
  try {
    maximized.value = await Window.IsMaximised();
  } catch {
    /* ignore */
  }
}

function minimise() {
  Window.Minimise();
}

async function toggleMaximise() {
  Window.ToggleMaximise();
  setTimeout(refreshMaximised, 120);
}

function close() {
  // Same behavior as the native close: hide to tray, keep running.
  Window.Close();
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
  <header class="titlebar">
    <div class="titlebar-brand">
      <div class="titlebar-mark" aria-hidden="true"></div>
      <span class="titlebar-title">{{ t("app.name") }}</span>
    </div>
    <div class="titlebar-controls">
      <button class="tb-btn" :title="t('titlebar.minimize')" @click="minimise">
        <Minus :size="16" />
      </button>
      <button class="tb-btn" :title="maximized ? t('titlebar.restore') : t('titlebar.maximize')" @click="toggleMaximise">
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
  --wails-draggable: drag;
  -webkit-app-region: drag;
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
}
.titlebar-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--yy-text-muted);
  letter-spacing: 0.2px;
}
.titlebar-controls {
  display: flex;
  align-items: center;
  height: 100%;
  --wails-draggable: no-drag;
  -webkit-app-region: no-drag;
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
