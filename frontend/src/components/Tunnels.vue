<script setup lang="ts">
import { computed } from "vue";
import { NButton, NPopconfirm, NTag, NEmpty, NSwitch } from "naive-ui";
import { Plus, Pencil, Trash2, Power, FileCode, FolderOpen, Copy } from "lucide-vue-next";
import { useStore } from "../store";
import { t } from "../i18n";
import { isTauriApp } from "../api";

const store = useStore();
const { state, activeProfile } = store;

const proxies = computed(() => activeProfile.value?.proxies ?? []);
const enabledCount = computed(() => proxies.value.filter((p) => !p.disabled).length);
const editingLocked = computed(() => state.busy || state.appState?.running);
const canOpenConfig = isTauriApp();
const publicHost = computed(() => activeProfile.value?.publicHost?.trim() ?? "");
const needsAccessHost = computed(() => !publicHost.value && proxies.value.some(proxy =>
  !proxy.disabled && (proxy.type === "tcp" || proxy.type === "udp"),
));

function endpoint(address: string, port: number) {
  const host = address.includes(":") && !address.startsWith("[") ? `[${address}]` : address;
  return `${host}:${port}`;
}

const accessAddresses = computed(() => new Map(proxies.value.map(proxy => [
  proxy.id,
  proxy.type === "http" || proxy.type === "https"
    ? proxy.customDomains.join(", ")
    : (publicHost.value && proxy.remotePort ? endpoint(publicHost.value, proxy.remotePort) : ""),
])));
</script>

<template>
  <div class="section">
    <div class="section-header">
      <div class="section-title">
        {{ t("tunnels.list") }}
        <span v-if="proxies.length" class="section-count">
          {{ enabledCount }}/{{ proxies.length }} {{ t("tunnels.enabledSuffix") }}
        </span>
      </div>
      <div class="section-actions">
        <n-button
          size="small"
          secondary
          v-if="canOpenConfig"
          :disabled="!activeProfile || state.busy"
          :title="t('tunnels.configFileTip')"
          @click="store.openConfigFile(false)"
        >
          <template #icon><FileCode :size="15" /></template>
          {{ t("tunnels.openConfig") }}
        </n-button>
        <n-button
          size="small"
          quaternary
          v-if="canOpenConfig"
          :disabled="!activeProfile || state.busy"
          :title="t('tunnels.revealConfig')"
          :aria-label="t('tunnels.revealConfig')"
          @click="store.openConfigFile(true)"
        >
          <template #icon><FolderOpen :size="15" /></template>
        </n-button>
        <n-button size="small" type="primary" :disabled="!activeProfile || editingLocked" @click="store.openProxyNew(activeProfile?.id ?? '')">
          <template #icon><Plus :size="16" /></template>
          {{ t("tunnels.add") }}
        </n-button>
      </div>
    </div>

    <div v-if="!activeProfile" class="table"><n-empty :description="t('dashboard.selectProfile')" style="padding: 40px" /></div>
    <div v-else-if="proxies.length === 0" class="table"><n-empty :description="t('tunnels.empty')" style="padding: 40px" /></div>
    <div v-else class="table" role="table" :aria-label="t('tunnels.list')">
      <div class="table-row table-head" role="row">
        <div role="columnheader">{{ t("tunnels.enabled") }}</div>
        <div role="columnheader">{{ t("tunnels.name") }}</div>
        <div role="columnheader">{{ t("tunnels.type") }}</div>
        <div role="columnheader">{{ t("tunnels.local") }}</div>
        <div role="columnheader">{{ t("tunnels.remote") }}</div>
        <div role="columnheader">{{ t("tunnels.accessAddress") }}</div>
        <div role="columnheader">{{ t("tunnels.actions") }}</div>
      </div>
      <div
        v-for="proxy in proxies"
        :key="proxy.id"
        class="table-row"
        role="row"
        :class="{ 'row-disabled': proxy.disabled }"
      >
        <div role="cell">
          <n-switch
            size="small"
            :disabled="editingLocked"
            :aria-label="`${t('tunnels.enabled')} ${proxy.name}`"
            :value="!proxy.disabled"
            @update:value="(v: boolean) => store.toggleProxy(activeProfile!.id, proxy.id, !v)"
          />
        </div>
        <div class="cell-name" role="cell">
          <span :title="proxy.name">{{ proxy.name }}</span>
          <span v-if="proxy.disabled" class="badge-off">{{ t("tunnels.off") }}</span>
        </div>
        <div role="cell"><n-tag :class="proxy.type" size="small">{{ proxy.type.toUpperCase() }}</n-tag></div>
        <div role="cell" :title="endpoint(proxy.localIP, proxy.localPort)">{{ endpoint(proxy.localIP, proxy.localPort) }}</div>
        <div role="cell">{{ proxy.type === 'http' || proxy.type === 'https' ? '—' : proxy.remotePort }}</div>
        <div role="cell" class="access-address">
          <span :title="accessAddresses.get(proxy.id)">{{ accessAddresses.get(proxy.id) || '—' }}</span>
          <n-button
            v-if="!proxy.disabled && (proxy.type === 'tcp' || proxy.type === 'udp') && accessAddresses.get(proxy.id)"
            size="tiny"
            quaternary
            :aria-label="`${t('tunnels.copyAddress')} ${proxy.name}`"
            :title="t('tunnels.copyAddress')"
            @click="store.copyAccessAddress(accessAddresses.get(proxy.id)!)"
          >
            <template #icon><Copy :size="14" /></template>
          </n-button>
        </div>
        <div role="cell" style="display: flex; gap: 6px">
          <n-button size="tiny" quaternary :disabled="editingLocked" :aria-label="t('tunnels.edit')" :title="t('tunnels.edit')" @click="store.openProxyEdit(activeProfile!.id, proxy)">
            <template #icon><Pencil :size="14" /></template>
          </n-button>
          <n-popconfirm :positive-text="t('common.delete')" :negative-text="t('common.cancel')" @positive-click="store.deleteProxy(activeProfile!.id, proxy.id)">
            <template #trigger>
              <n-button size="tiny" quaternary :disabled="editingLocked" :aria-label="t('tunnels.delete')" :title="t('tunnels.delete')">
                <template #icon><Trash2 :size="14" /></template>
              </n-button>
            </template>
            {{ t("common.deleteConfirm") }}
          </n-popconfirm>
        </div>
      </div>
    </div>

    <div v-if="proxies.length" class="tunnels-hint">
      <Power :size="13" />
      <span>{{ t(state.appState?.running ? "tunnels.editWhileStopped" : "tunnels.hint") }}</span>
      <button v-if="needsAccessHost && !editingLocked" type="button" class="text-button"
        @click="store.openProfileEdit(activeProfile!.id)">
        {{ t("tunnels.setAccessHost") }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.access-address {
  display: flex;
  align-items: center;
  gap: 2px;
}

.access-address > span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.access-address > button {
  flex: none;
}
</style>
