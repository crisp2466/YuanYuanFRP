<script setup lang="ts">
import { computed } from "vue";
import { NButton, NPopconfirm, NTag, NEmpty } from "naive-ui";
import { Plus, Pencil, Trash2 } from "lucide-vue-next";
import { useStore } from "../store";
import { t } from "../i18n";

const store = useStore();
const { state, activeProfile } = store;

const proxies = computed(() => activeProfile.value?.proxies ?? []);
</script>

<template>
  <div class="section">
    <div class="section-header">
      <div class="section-title">{{ t("tunnels.title") }}</div>
      <n-button size="small" type="primary" :disabled="!activeProfile" @click="store.openProxyNew(activeProfile?.id ?? '')">
        <template #icon><Plus :size="16" /></template>
        {{ t("tunnels.add") }}
      </n-button>
    </div>

    <div v-if="!activeProfile" class="table"><n-empty :description="t('profiles.empty')" style="padding: 40px" /></div>
    <div v-else-if="proxies.length === 0" class="table"><n-empty :description="t('tunnels.empty')" style="padding: 40px" /></div>
    <div v-else class="table">
      <div class="table-row table-head">
        <div>{{ t("tunnels.name") }}</div>
        <div>{{ t("tunnels.type") }}</div>
        <div>{{ t("tunnels.local") }}</div>
        <div>{{ t("tunnels.remote") }}</div>
        <div>{{ t("tunnels.domains") }}</div>
        <div></div>
      </div>
      <div v-for="proxy in proxies" :key="proxy.id" class="table-row">
        <div>{{ proxy.name }}</div>
        <div><n-tag :class="proxy.type" size="small">{{ proxy.type.toUpperCase() }}</n-tag></div>
        <div>{{ proxy.localIP }}:{{ proxy.localPort }}</div>
        <div>{{ proxy.type === 'http' || proxy.type === 'https' ? '—' : proxy.remotePort }}</div>
        <div>{{ proxy.type === 'http' || proxy.type === 'https' ? proxy.customDomains.join(', ') : '—' }}</div>
        <div style="display: flex; gap: 6px">
          <n-button size="tiny" quaternary @click="store.openProxyEdit(activeProfile!.id, proxy)">
            <template #icon><Pencil :size="14" /></template>
          </n-button>
          <n-popconfirm @positive-click="store.deleteProxy(activeProfile!.id, proxy.id)">
            <template #trigger>
              <n-button size="tiny" quaternary>
                <template #icon><Trash2 :size="14" /></template>
              </n-button>
            </template>
            {{ t("common.deleteConfirm") }}
          </n-popconfirm>
        </div>
      </div>
    </div>
  </div>
</template>
