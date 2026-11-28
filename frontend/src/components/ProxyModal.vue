<script setup lang="ts">
import { ref, watch, computed } from "vue";
import {
  NAlert,
  NModal,
  NCard,
  NForm,
  NFormItem,
  NInput,
  NDynamicTags,
  NButton,
} from "naive-ui";
import type { Profile, ProxyConfig } from "../api";
import { t } from "../i18n";
import { useProfileValidation, wirePort } from "../profileValidation";

const props = defineProps<{
  open: boolean;
  profile: Profile | null;
  proxy: ProxyConfig | null;
  isNew: boolean;
  busy: boolean;
}>();
const emit = defineEmits<{ save: [profile: Profile]; close: [] }>();

const form = ref<(Omit<ProxyConfig, "localPort" | "remotePort"> & {
  localPort: string;
  remotePort: string;
}) | null>(null);
const isHttp = computed(() => form.value?.type === "http" || form.value?.type === "https");
const draftIndex = computed(() => {
  if (!props.profile) return -1;
  if (props.isNew) return props.profile.proxies.length;
  return props.profile.proxies.findIndex((proxy) => proxy.id === form.value?.id);
});

const { issues, formError, submitting, onInput, reset, validateForSave } = useProfileValidation(
  () => {
    if (!form.value || !props.profile || draftIndex.value < 0) return null;
    const draft: ProxyConfig = {
      ...form.value,
      localPort: wirePort(form.value.localPort),
      remotePort: isHttp.value ? 0 : wirePort(form.value.remotePort),
      customDomains: isHttp.value ? form.value.customDomains.slice() : [],
    };
    const proxies = props.profile.proxies.slice();
    proxies[draftIndex.value] = draft;
    return { ...props.profile, proxies };
  },
  (field) => {
    const prefix = `proxies[${draftIndex.value}].`;
    if (field.startsWith(prefix)) return field.slice(prefix.length).split("[")[0];
  },
);

watch(
  () => [props.open, props.proxy] as const,
  ([open, proxy]) => {
    form.value = open && proxy ? {
      ...proxy,
      localPort: String(proxy.localPort),
      remotePort: String(proxy.remotePort),
      customDomains: proxy.customDomains.slice(),
    } : null;
    reset();
  },
  { immediate: true },
);

const typeOptions = [
  { label: "TCP", value: "tcp" },
  { label: "UDP", value: "udp" },
  { label: "HTTP", value: "http" },
  { label: "HTTPS", value: "https" },
];

function close() {
  if (!props.busy) emit("close");
}

async function onSave() {
  if (props.busy) return;
  const profile = await validateForSave();
  if (profile && props.open && !props.busy) emit("save", profile);
}
</script>

<template>
  <n-modal :show="open" @update:show="(v) => !v && close()" :mask-closable="false">
    <n-card
      :title="isNew ? t('tunnels.newTitle') : t('tunnels.editTitle')"
      style="width: 520px; max-width: 92vw"
      :bordered="false"
      size="small"
    >
      <n-form v-if="form" id="tunnel-form" label-placement="top" size="small" :disabled="busy || submitting" @submit.prevent="onSave">
        <n-form-item :label="t('common.name')" :label-props="{ for: 'tunnel-name' }"
          :validation-status="issues.name ? 'error' : undefined" :feedback="issues.name">
          <n-input v-model:value="form.name" :input-props="{ id: 'tunnel-name', 'aria-invalid': !!issues.name }"
            :placeholder="t('common.name')" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.type')" :label-props="{ for: 'tunnel-type' }"
          :validation-status="issues.type ? 'error' : undefined" :feedback="issues.type">
          <select id="tunnel-type" v-model="form.type" class="field-select" :disabled="busy || submitting"
            :aria-invalid="!!issues.type" @change="onInput">
            <option v-for="option in typeOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
          </select>
        </n-form-item>
        <n-form-item :label="t('common.localIP')" :label-props="{ for: 'tunnel-local-ip' }"
          :validation-status="issues.localIP ? 'error' : undefined" :feedback="issues.localIP">
          <n-input v-model:value="form.localIP" :input-props="{ id: 'tunnel-local-ip', 'aria-invalid': !!issues.localIP }"
            placeholder="127.0.0.1" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.localPort')" :label-props="{ for: 'tunnel-local-port' }"
          :validation-status="issues.localPort ? 'error' : undefined" :feedback="issues.localPort">
          <n-input v-model:value="form.localPort"
            :input-props="{ id: 'tunnel-local-port', inputmode: 'numeric', 'aria-invalid': !!issues.localPort }"
            @update:value="onInput" />
        </n-form-item>
        <n-form-item v-if="!isHttp" :label="t('common.remotePort')" :label-props="{ for: 'tunnel-remote-port' }"
          :validation-status="issues.remotePort ? 'error' : undefined" :feedback="issues.remotePort">
          <n-input v-model:value="form.remotePort"
            :input-props="{ id: 'tunnel-remote-port', inputmode: 'numeric', 'aria-invalid': !!issues.remotePort }"
            @update:value="onInput" />
        </n-form-item>
        <n-form-item v-if="isHttp" :label="t('common.customDomains')" :validation-status="issues.customDomains ? 'error' : undefined" :feedback="issues.customDomains">
          <n-dynamic-tags v-model:value="form.customDomains" :disabled="busy || submitting" @update:value="onInput" />
        </n-form-item>
        <n-alert v-if="formError" type="error" :show-icon="false" role="alert">{{ formError }}</n-alert>
      </n-form>
      <template #footer>
        <div style="display: flex; justify-content: flex-end; gap: 8px">
          <n-button size="small" :disabled="busy" @click="close">{{ t('common.cancel') }}</n-button>
          <n-button size="small" type="primary" attr-type="submit" form="tunnel-form"
            :loading="busy || submitting" :disabled="!form || draftIndex < 0 || busy || submitting">{{ t('common.save') }}</n-button>
        </div>
      </template>
    </n-card>
  </n-modal>
</template>
