<script setup lang="ts">
import { computed } from "vue";
import { NButton, NPopconfirm, NTag, NEmpty, NSwitch } from "naive-ui";
import { Plus, Pencil, Trash2, Power, FileCode, FolderOpen } from "lucide-vue-next";
import { useStore } from "../store";
import { t } from "../i18n";

const store = useStore();
const { state, activeProfile } = store;

const proxies = computed(() => activeProfile.value?.proxies ?? []);
const enabledCount = computed(() => proxies.value.filter((p) => !p.disabled).length);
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
          :disabled="!activeProfile"
          :title="t('tunnels.configFileTip')"
          @click="store.openConfigFile(false)"
        >
          <template #icon><FileCode :size="15" /></template>
          {{ t("tunnels.openConfig") }}
        </n-button>
        <n-button
          size="small"
          quaternary
          :disabled="!activeProfile"
          :title="t('tunnels.revealConfig')"
          @click="store.openConfigFile(true)"
        >
          <template #icon><FolderOpen :size="15" /></template>
        </n-button>
        <n-button size="small" type="primary" :disabled="!activeProfile" @click="store.openProxyNew(activeProfile?.id ?? '')">
          <template #icon><Plus :size="16" /></template>
          {{ t("tunnels.add") }}
        </n-button>
      </div>
    </div>

    <div v-if="!activeProfile" class="table"><n-empty :description="t('profiles.empty')" style="padding: 40px" /></div>
    <div v-else-if="proxies.length === 0" class="table"><n-empty :description="t('tunnels.empty')" style="padding: 40px" /></div>
    <div v-else class="table">
      <div class="table-row table-head">
        <div>{{ t("tunnels.enabled") }}</div>
        <div>{{ t("tunnels.name") }}</div>
        <div>{{ t("tunnels.type") }}</div>
        <div>{{ t("tunnels.local") }}</div>
        <div>{{ t("tunnels.remote") }}</div>
        <div>{{ t("tunnels.domains") }}</div>
        <div>{{ t("tunnels.actions") }}</div>
      </div>
      <div
        v-for="proxy in proxies"
        :key="proxy.id"
        class="table-row"
        :class="{ 'row-disabled': proxy.disabled }"
      >
        <div>
          <n-switch
            size="small"
            :value="!proxy.disabled"
            @update:value="(v: boolean) => store.toggleProxy(activeProfile!.id, proxy.id, !v)"
          />
        </div>
        <div class="cell-name">
          <span>{{ proxy.name }}</span>
          <span v-if="proxy.disabled" class="badge-off">{{ t("tunnels.off") }}</span>
        </div>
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

    <div v-if="proxies.length" class="tunnels-hint">
      <Power :size="13" />
      <span>{{ t("tunnels.hint") }}</span>
    </div>
  </div>
</template>
