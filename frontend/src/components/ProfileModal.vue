<script setup lang="ts">
import { ref, watch } from "vue";
import { NAlert, NModal, NCard, NForm, NFormItem, NInput, NButton } from "naive-ui";
import type { Profile } from "../api";
import { t } from "../i18n";
import { useProfileValidation, wirePort } from "../profileValidation";

const props = defineProps<{ open: boolean; profile: Profile | null; isNew: boolean; busy: boolean }>();
const emit = defineEmits<{ save: [profile: Profile]; close: [] }>();

const form = ref<(Omit<Profile, "serverPort"> & { serverPort: string }) | null>(null);
const { issues, formError, submitting, onInput, reset, validateForSave } = useProfileValidation(
  () => form.value ? { ...form.value, serverPort: wirePort(form.value.serverPort) } : null,
  (field) => ["name", "serverAddr", "serverPort", "publicHost"].includes(field) ? field : undefined,
);

watch(
  () => [props.open, props.profile] as const,
  ([open, profile]) => {
    form.value = open && profile ? {
      ...profile,
      serverPort: String(profile.serverPort),
      publicHost: profile.publicHost ?? "",
    } : null;
    reset();
  },
  { immediate: true },
);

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
      :title="isNew ? t('profiles.newTitle') : t('profiles.editTitle')"
      style="width: 480px; max-width: 92vw"
      :bordered="false"
      size="small"
    >
      <n-form v-if="form" id="profile-form" label-placement="top" size="small" :disabled="busy || submitting" @submit.prevent="onSave">
        <n-form-item :label="t('common.name')" :label-props="{ for: 'profile-name' }"
          :validation-status="issues.name ? 'error' : undefined" :feedback="issues.name">
          <n-input v-model:value="form.name" :input-props="{ id: 'profile-name', 'aria-invalid': !!issues.name }"
            :placeholder="t('common.name')" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.server')" :label-props="{ for: 'profile-server-address' }"
          :validation-status="issues.serverAddr ? 'error' : undefined" :feedback="issues.serverAddr">
          <n-input v-model:value="form.serverAddr" :input-props="{ id: 'profile-server-address', 'aria-invalid': !!issues.serverAddr }"
            placeholder="frp.example.com" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.port')" :label-props="{ for: 'profile-server-port' }"
          :validation-status="issues.serverPort ? 'error' : undefined" :feedback="issues.serverPort">
          <n-input v-model:value="form.serverPort"
            :input-props="{ id: 'profile-server-port', inputmode: 'numeric', 'aria-invalid': !!issues.serverPort }"
            @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('profiles.publicHost')" :label-props="{ for: 'profile-public-host' }"
          :validation-status="issues.publicHost ? 'error' : undefined"
          :feedback="t(issues.publicHost ? 'profiles.publicHostInvalid' : 'profiles.publicHostHint')">
          <n-input v-model:value="form.publicHost"
            :input-props="{ id: 'profile-public-host', 'aria-invalid': !!issues.publicHost }"
            placeholder="access.example.com" @update:value="onInput" />
        </n-form-item>
        <n-form-item :label="t('common.token')" :label-props="{ for: 'profile-token' }">
          <n-input v-model:value="form.token" :input-props="{ id: 'profile-token' }"
            type="password" show-password-on="click" @update:value="onInput" />
        </n-form-item>
        <n-alert v-if="formError" type="error" :show-icon="false" role="alert">{{ formError }}</n-alert>
      </n-form>
      <template #footer>
        <div style="display: flex; justify-content: flex-end; gap: 8px">
          <n-button size="small" :disabled="busy" @click="close">{{ t('common.cancel') }}</n-button>
          <n-button size="small" type="primary" attr-type="submit" form="profile-form"
            :loading="busy || submitting" :disabled="!form || busy || submitting">{{ t('common.save') }}</n-button>
        </div>
      </template>
    </n-card>
  </n-modal>
</template>
