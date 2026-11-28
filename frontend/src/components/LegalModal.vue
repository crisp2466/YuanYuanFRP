<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { NButton, NCheckbox, NModal } from "naive-ui";
import { LEGAL_VERSION, legalDocuments, MIT_LICENSE_TEXT, type LegalTab } from "../legal";
import { getLanguage, t } from "../i18n";

const props = defineProps<{ open: boolean; consent: boolean; initialTab: LegalTab }>();
const emit = defineEmits<{ close: []; agree: []; decline: [] }>();

const activeTab = ref<LegalTab>(props.initialTab);
const checked = ref(false);
const bodyRef = ref<HTMLElement | null>(null);
const tabsRef = ref<HTMLElement | null>(null);

const docs = computed(() => legalDocuments[getLanguage()]);
const doc = computed(() => docs.value[activeTab.value]);
const tabs = computed(() =>
  (Object.keys(docs.value) as LegalTab[]).map((key) => ({ key, title: docs.value[key].title })),
);
const updated = computed(() =>
  new Intl.DateTimeFormat(getLanguage(), { dateStyle: "medium", timeZone: "UTC" })
    .format(new Date(`${LEGAL_VERSION}T00:00:00Z`)),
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

function moveTab(event: KeyboardEvent, index: number) {
  const count = tabs.value.length;
  const next = {
    ArrowLeft: (index + count - 1) % count,
    ArrowRight: (index + 1) % count,
    Home: 0,
    End: count - 1,
  }[event.key];
  if (next === undefined) return;
  event.preventDefault();
  activeTab.value = tabs.value[next].key;
  tabsRef.value?.querySelectorAll<HTMLButtonElement>('[role="tab"]')[next]?.focus();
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
    @update:show="onShowUpdate"
  >
    <div
      class="legal-card"
      role="dialog"
      aria-modal="true"
      aria-labelledby="legal-heading"
    >
      <header class="legal-head">
        <div class="legal-brand">
          <img class="legal-logo" src="/icon.png" alt="" draggable="false" />
          <div class="legal-heading">
            <h2 id="legal-heading" class="legal-title">
              {{ consent ? t("legal.welcomeTitle") : t("legal.title") }}
            </h2>
            <p v-if="consent" class="legal-subtitle">{{ t("legal.welcomeSubtitle") }}</p>
          </div>
        </div>
        <span class="legal-updated">{{ t("legal.updated") }} <time :datetime="LEGAL_VERSION">{{ updated }}</time></span>
      </header>

      <div ref="tabsRef" class="legal-tabs" role="tablist" :aria-label="t('legal.title')">
        <button
          v-for="(tab, index) in tabs"
          :id="`legal-tab-${tab.key}`"
          :key="tab.key"
          type="button"
          class="legal-tab"
          :class="{ active: activeTab === tab.key }"
          role="tab"
          :aria-selected="activeTab === tab.key"
          :tabindex="activeTab === tab.key ? 0 : -1"
          aria-controls="legal-document"
          @click="activeTab = tab.key"
          @keydown="moveTab($event, index)"
        >
          {{ tab.title }}
        </button>
      </div>

      <div id="legal-document" ref="bodyRef" class="legal-body" role="tabpanel" :aria-labelledby="`legal-tab-${activeTab}`" tabindex="0">
        <p class="legal-summary">{{ doc.summary }}</p>
        <section v-for="(section, index) in doc.sections" :key="`${activeTab}-${index}`" class="legal-section">
          <h3>{{ section.heading }}</h3>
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
        <n-checkbox v-if="consent" v-model:checked="checked" class="legal-consent">
          {{ t("legal.consentCheck") }}
        </n-checkbox>
        <div class="legal-actions">
          <template v-if="consent">
            <n-button @click="emit('decline')">{{ t("legal.decline") }}</n-button>
            <n-button type="primary" :disabled="!checked" @click="onAgree">{{ t("legal.agree") }}</n-button>
          </template>
          <n-button v-else type="primary" @click="emit('close')">{{ t("legal.close") }}</n-button>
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
  border-radius: var(--yy-radius);
  box-shadow: var(--yy-shadow);
}

.legal-head {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 20px 24px 15px;
  border-bottom: 1px solid var(--yy-border);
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

.legal-title {
  margin: 0;
  font-size: 17px;
  font-weight: 600;
  line-height: 1.3;
}

.legal-subtitle {
  margin: 4px 0 0;
  font-size: 13px;
  line-height: 1.45;
  color: var(--yy-text-muted);
}

.legal-updated {
  flex: none;
  font-size: 12px;
  color: var(--yy-text-muted);
  white-space: nowrap;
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
  font-size: 13px;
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

.legal-summary {
  margin: 0 0 20px;
  font-size: 14px;
  line-height: 1.65;
}

.legal-section + .legal-section {
  margin-top: 18px;
}

.legal-section h3 {
  margin: 0 0 6px;
  font-size: 14px;
  font-weight: 600;
  line-height: 1.4;
}

.legal-section p {
  margin: 0;
  font-size: 13px;
  line-height: 1.65;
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
  font-size: 13px;
  line-height: 1.65;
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

.legal-consent {
  align-self: flex-start;
}

.legal-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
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
