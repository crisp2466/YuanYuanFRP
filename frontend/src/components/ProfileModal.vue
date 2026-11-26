<script setup lang="ts">
import { ref, watch, computed } from "vue";
import { NModal, NCard, NForm, NFormItem, NInput, NInputNumber, NButton } from "naive-ui";
import * as api from "../api";
import { t } from "../i18n";

const props = defineProps<{ open: boolean; profile: api.Profile | null; isNew: boolean }>();
const emit = defineEmits<{ save: [profile: api.Profile]; close: [] }>();

const form = ref<api.Profile | null>(null);
const issues = ref<Record<string, string>>({});
let validateTimer: ReturnType<typeof setTimeout> | null = null;

watch(
  () => [props.open, props.profile] as const,
  ([open, profile]) => {
    if (open && profile) {
      form.value = JSON.parse(JSON.stringify(profile));
      issues.value = {};
    }
  },
  { immediate: true },
);

async function validate() {
  if (!form.value) return;
  const result = await api.validateProfile(form.value);
  const map: Record<string, string> = {};
  for (const issue of result) {
    if (!map[issue.field]) map[issue.field] = issue.message;
  }
  issues.value = map;
}

function onInput() {
  if (validateTimer) clearTimeout(validateTimer);
  validateTimer = setTimeout(validate, 250);
}

const canSave = computed(() => Boolean(form.value && form.value.name && form.value.serverAddr));

function onSave() {
  if (!form.value) return;
  emit("save", form.value);
}
</script>

<template>
  <n-modal :show="open" @update:show="(v) => !v && emit('close')" :mask-closable="false">
    <n-card
      :title="isNew ? t('profiles.add') : t('common.edit')"
      style="width: 480px; max-width: 92vw"
      :bordered="false"
      size="small"
    >
      <n-form v-if="form" label-placement="top" size="small">
        <n-form-item :label="t('common.name')" :validation-status="issues.name ? 'error' : undefined" :feedback="issues.name">
          <n-input v-model:value="form.name" :placeholder="t('common.name')" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.server')" :validation-status="issues.serverAddr ? 'error' : undefined" :feedback="issues.serverAddr">
          <n-input v-model:value="form.serverAddr" placeholder="frp.example.com" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.port')" :validation-status="issues.serverPort ? 'error' : undefined" :feedback="issues.serverPort">
          <n-input-number v-model:value="form.serverPort" :min="1" :max="65535" style="width: 100%" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.token')">
          <n-input v-model:value="form.token" type="password" show-password-on="click" placeholder="token" />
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
