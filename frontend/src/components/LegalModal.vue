<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { NButton, NCheckbox, NModal } from "naive-ui";
import { X } from "lucide-vue-next";
import { LEGAL_VERSION, legalDocuments, MIT_LICENSE_TEXT, type LegalTab } from "../legal";
import { getLanguage, t } from "../i18n";

const props = defineProps<{ open: boolean; consent: boolean; initialTab: LegalTab }>();
const emit = defineEmits<{ close: []; agree: []; decline: [] }>();

const activeTab = ref<LegalTab>(props.initialTab);
const checked = ref(false);
const bodyRef = ref<HTMLElement | null>(null);

const docs = computed(() => legalDocuments[getLanguage()]);
const doc = computed(() => docs.value[activeTab.value]);
const tabs = computed(() =>
  (Object.keys(docs.value) as LegalTab[]).map((key) => ({ key, title: docs.value[key].title })),
);

watch(
  () => [props.open, props.initialTab, props.consent] as const,
  ([open, tab, consent]) => {
    if (!open) return;
    activeTab.value = tab;
    if (consent) checked.value = false;
    nextTick(scrollTop);
  },
  { immediate: true },
);

watch(activeTab, () => nextTick(scrollTop));

function scrollTop() {
  bodyRef.value?.scrollTo({ top: 0 });
}

function onAgree() {
  if (checked.value) emit("agree");
}

function onShowUpdate(value: boolean) {
  if (!value && !props.consent) emit("close");
}
</script>

<template>
  <n-modal
    :show="open"
    :mask-closable="!consent"
    :close-on-esc="!consent"
    :auto-focus="false"
    @update:show="onShowUpdate"
  >
    <div
      class="legal-card"
      role="dialog"
      aria-modal="true"
      :aria-label="t('legal.title')"
    >
      <header class="legal-head">
        <div class="legal-brand">
          <img class="legal-logo" src="/icon.png" alt="" draggable="false" />
          <div class="legal-heading">
            <div class="legal-eyebrow">
              {{ consent ? t("legal.welcomeTitle") : t("legal.title") }}
            </div>
            <div class="legal-subtitle">
              {{ consent ? t("legal.welcomeSubtitle") : t("legal.tagline") }}
            </div>
          </div>
        </div>
        <div class="legal-head-side">
          <span class="legal-updated">{{ t("legal.updated") }} {{ LEGAL_VERSION }}</span>
          <button
            v-if="!consent"
            type="button"
            class="legal-close"
            :aria-label="t('legal.close')"
            @click="emit('close')"
          >
            <X :size="16" />
          </button>
        </div>
      </header>

      <nav class="legal-tabs" role="tablist">
        <button
          v-for="tab in tabs"
          :key="tab.key"
          type="button"
          class="legal-tab"
          :class="{ active: activeTab === tab.key }"
          role="tab"
          :aria-selected="activeTab === tab.key"
          @click="activeTab = tab.key"
        >
          {{ tab.title }}
        </button>
      </nav>

      <div ref="bodyRef" class="legal-body" role="tabpanel">
        <div class="legal-intro">
          <p class="legal-summary">{{ doc.summary }}</p>
        </div>
        <section v-for="(section, index) in doc.sections" :key="`${activeTab}-${index}`" class="legal-section">
          <h4>{{ section.heading }}</h4>
          <p v-for="(paragraph, pIndex) in section.paragraphs ?? []" :key="`p-${pIndex}`">
            {{ paragraph }}
          </p>
          <ul v-if="section.bullets?.length">
            <li v-for="(bullet, bIndex) in section.bullets" :key="`b-${bIndex}`">{{ bullet }}</li>
          </ul>
        </section>
        <pre v-if="activeTab === 'licenses'" class="legal-license">{{ MIT_LICENSE_TEXT }}</pre>
      </div>

      <footer class="legal-foot" :class="{ 'legal-foot--consent': consent }">
        <template v-if="consent">
          <div class="legal-consent">
            <n-checkbox v-model:checked="checked" size="small" />
            <span class="legal-consent-text" @click="checked = !checked">
              {{ t("legal.consentCheck") }}
            </span>
          </div>
          <div class="legal-foot-row">
            <span class="legal-foot-note">{{ t("legal.footerNote") }}</span>
            <div class="legal-actions">
              <n-button size="small" quaternary @click="emit('decline')">
                {{ t("legal.decline") }}
              </n-button>
              <n-button size="small" type="primary" :disabled="!checked" @click="onAgree">
                {{ t("legal.agree") }}
              </n-button>
            </div>
          </div>
        </template>
        <div v-else class="legal-foot-row">
          <span class="legal-foot-note">{{ t("legal.footerNote") }}</span>
          <div class="legal-actions">
            <n-button size="small" type="primary" @click="emit('close')">
              {{ t("legal.close") }}
            </n-button>
          </div>
        </div>
      </footer>
    </div>
  </n-modal>
</template>

<style scoped>
.legal-card {
  width: min(840px, 94vw);
  height: min(620px, calc(100vh - 80px));
  display: flex;
  flex-direction: column;
  overflow: hidden;
  color: var(--yy-text);
  background: var(--yy-bg-elevated);
  border: 1px solid var(--yy-border-strong);
  border-radius: 16px;
  box-shadow: var(--yy-shadow);
}

.legal-head {
  flex: none;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding: 20px 24px 15px;
  border-bottom: 1px solid var(--yy-border);
  background: linear-gradient(160deg, rgba(82, 255, 179, 0.08), transparent 62%);
}

.legal-brand {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.legal-logo {
  width: 38px;
  height: 38px;
  object-fit: contain;
  border-radius: 10px;
  flex: none;
}

.legal-heading {
  min-width: 0;
}

.legal-eyebrow {
  font-size: 16px;
  font-weight: 600;
  letter-spacing: 0.01em;
  line-height: 1.3;
}

.legal-subtitle {
  margin-top: 4px;
  font-size: 12px;
  line-height: 1.45;
  color: var(--yy-text-muted);
}

.legal-head-side {
  display: flex;
  align-items: center;
  gap: 12px;
  flex: none;
}

.legal-updated {
  font-size: 11px;
  color: var(--yy-text-dim);
  white-space: nowrap;
}

.legal-close {
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--yy-text-muted);
  cursor: pointer;
  transition: background 0.15s, color 0.15s;
}

.legal-close:hover {
  background: var(--yy-bg-sunken);
  color: var(--yy-text);
}

.legal-tabs {
  flex: none;
  display: flex;
  gap: 4px;
  padding: 0 16px;
  border-bottom: 1px solid var(--yy-border);
  overflow-x: auto;
}

.legal-tab {
  position: relative;
  flex: none;
  padding: 11px 12px 12px;
  border: none;
  background: transparent;
  color: var(--yy-text-muted);
  font-family: inherit;
  font-size: 12.5px;
  cursor: pointer;
  white-space: nowrap;
  transition: color 0.15s;
}

.legal-tab:hover {
  color: var(--yy-text);
}

.legal-tab.active {
  color: var(--yy-primary);
}

.legal-tab.active::after {
  content: "";
  position: absolute;
  left: 10px;
  right: 10px;
  bottom: -1px;
  height: 2px;
  border-radius: 2px;
  background: var(--yy-primary);
}

.legal-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 18px 24px 26px;
  scrollbar-gutter: stable;
}

.legal-intro {
  margin-bottom: 18px;
  padding: 12px 14px;
  border: 1px solid var(--yy-border);
  border-radius: 10px;
  background: var(--yy-bg-sunken);
}

.legal-summary {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.75;
  color: var(--yy-text-muted);
}

.legal-section + .legal-section {
  margin-top: 18px;
}

.legal-section h4 {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 6px;
  font-size: 13px;
  font-weight: 600;
  line-height: 1.4;
}

.legal-section h4::before {
  content: "";
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--yy-primary);
  flex: none;
}

.legal-section p {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.8;
  color: var(--yy-text-muted);
  word-break: break-word;
}

.legal-section p + p {
  margin-top: 6px;
}

.legal-section ul {
  display: flex;
  flex-direction: column;
  gap: 5px;
  margin: 4px 0 0;
  padding-left: 18px;
}

.legal-section li {
  font-size: 12.5px;
  line-height: 1.75;
  color: var(--yy-text-muted);
  word-break: break-word;
}

.legal-section li::marker {
  color: var(--yy-text-dim);
}

.legal-license {
  margin: 16px 0 0;
  padding: 14px 16px;
  border: 1px solid var(--yy-border);
  border-radius: 10px;
  background: var(--yy-bg-sunken);
  color: var(--yy-text-muted);
  font-family: "Cascadia Code", "JetBrains Mono", Consolas, monospace;
  font-size: 11px;
  line-height: 1.65;
  white-space: pre-wrap;
  word-break: break-word;
}

.legal-foot {
  flex: none;
  padding: 12px 24px;
  border-top: 1px solid var(--yy-border);
}

.legal-foot--consent {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.legal-foot-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  flex-wrap: wrap;
}

.legal-consent {
  display: flex;
  align-items: flex-start;
  gap: 9px;
}

.legal-consent-text {
  font-size: 12px;
  line-height: 1.5;
  color: var(--yy-text-muted);
  cursor: pointer;
  user-select: none;
}

.legal-consent-text:hover {
  color: var(--yy-text);
}

.legal-foot-note {
  font-size: 11px;
  color: var(--yy-text-dim);
}

.legal-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}

@media (max-width: 720px) {
  .legal-head {
    padding: 16px 18px 12px;
  }
  .legal-tabs {
    padding: 0 10px;
  }
  .legal-body {
    padding: 16px 18px 22px;
  }
  .legal-foot {
    padding: 12px 18px;
  }
  .legal-updated {
    display: none;
  }
}
</style>