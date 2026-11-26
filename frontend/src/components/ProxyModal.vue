<script setup lang="ts">
import { ref, watch, computed } from "vue";
import {
  NModal,
  NCard,
  NForm,
  NFormItem,
  NInput,
  NInputNumber,
  NSelect,
  NDynamicTags,
  NButton,
} from "naive-ui";
import * as api from "../api";
import { t } from "../i18n";

const props = defineProps<{ open: boolean; proxy: api.ProxyConfig | null; isNew: boolean }>();
const emit = defineEmits<{ save: [proxy: api.ProxyConfig]; close: [] }>();

const form = ref<api.ProxyConfig | null>(null);
const issues = ref<Record<string, string>>({});
let validateTimer: ReturnType<typeof setTimeout> | null = null;

watch(
  () => [props.open, props.proxy] as const,
  ([open, proxy]) => {
    if (open && proxy) {
      form.value = JSON.parse(JSON.stringify(proxy));
      issues.value = {};
    }
  },
  { immediate: true },
);

const typeOptions = [
  { label: "TCP", value: "tcp" },
  { label: "UDP", value: "udp" },
  { label: "HTTP", value: "http" },
  { label: "HTTPS", value: "https" },
];

const isHttp = computed(() => form.value?.type === "http" || form.value?.type === "https");

async function validate() {
  if (!form.value) return;
  // Validate within a synthetic profile so field prefixes match.
  const result = await api.validateProfile({
    id: "preview",
    name: "preview",
    serverAddr: "127.0.0.1",
    serverPort: 7000,
    token: "",
    proxies: [form.value],
    createdAt: "",
    updatedAt: "",
  });
  const map: Record<string, string> = {};
  for (const issue of result) {
    const key = issue.field.replace("proxies[0].", "");
    if (!map[key]) map[key] = issue.message;
  }
  issues.value = map;
}

function onInput() {
  if (validateTimer) clearTimeout(validateTimer);
  validateTimer = setTimeout(validate, 250);
}

const canSave = computed(() => Boolean(form.value && form.value.name));

function onSave() {
  if (!form.value) return;
  if (isHttp.value) {
    form.value.remotePort = 0;
  } else {
    form.value.customDomains = [];
  }
  emit("save", form.value);
}
</script>

<template>
  <n-modal :show="open" @update:show="(v) => !v && emit('close')" :mask-closable="false">
    <n-card
      :title="isNew ? t('tunnels.add') : t('common.edit')"
      style="width: 520px; max-width: 92vw"
      :bordered="false"
      size="small"
    >
      <n-form v-if="form" label-placement="top" size="small">
        <n-form-item :label="t('common.name')" :validation-status="issues.name ? 'error' : undefined" :feedback="issues.name">
          <n-input v-model:value="form.name" :placeholder="t('common.name')" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.type')" :validation-status="issues.type ? 'error' : undefined" :feedback="issues.type">
          <n-select v-model:value="form.type" :options="typeOptions" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.localIP')" :validation-status="issues.localIP ? 'error' : undefined" :feedback="issues.localIP">
          <n-input v-model:value="form.localIP" placeholder="127.0.0.1" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.localPort')" :validation-status="issues.localPort ? 'error' : undefined" :feedback="issues.localPort">
          <n-input-number v-model:value="form.localPort" :min="1" :max="65535" style="width: 100%" @update:value="onInput" />
        </n-form-item>
        <n-form-item v-if="!isHttp" :label="t('common.remotePort')" :validation-status="issues.remotePort ? 'error' : undefined" :feedback="issues.remotePort">
          <n-input-number v-model:value="form.remotePort" :min="1" :max="65535" style="width: 100%" @update:value="onInput" />
        </n-form-item>
        <n-form-item v-if="isHttp" :label="t('common.customDomains')" :validation-status="issues.customDomains ? 'error' : undefined" :feedback="issues.customDomains">
          <n-dynamic-tags v-model:value="form.customDomains" @update:value="onInput" />
        </n-form-item>
      </n-form>
      <template #footer>
        <div style="display: flex; justify-content: flex-end; gap: 8px">
          <n-button size="small" @click="emit('close')">{{ t('common.cancel') }}</n-button>
          <n-button size="small" type="primary" :disabled="!canSave" @click="onSave">{{ t('common.save') }}</n-button>
        </div>
      </template>
    </n-card>
  </n-modal>
</template>
