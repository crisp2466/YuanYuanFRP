import { onUnmounted, ref } from "vue";
import { validateProfile, type Profile } from "./api";
import { t } from "./i18n";

export function wirePort(input: string): number {
  const digits = input.trim();
  if (!/^[0-9]+$/.test(digits)) return 0;
  const port = Number(digits);
  return port >= 1 && port <= 65535 ? port : 0;
}

export function useProfileValidation(
  getProfile: () => Profile | null,
  formField: (field: string) => string | undefined,
) {
  const issues = ref<Record<string, string>>({});
  const formError = ref("");
  const submitting = ref(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let revision = 0;

  function reset() {
    clearTimeout(timer);
    revision++;
    issues.value = {};
    formError.value = "";
    submitting.value = false;
  }

  async function validateDraft(): Promise<Profile | null> {
    const request = revision;
    const profile = getProfile();
    if (!profile) return null;
    try {
      const result = await validateProfile(profile);
      if (request !== revision) return null;

      const fields: Record<string, string> = {};
      let otherIssue = "";
      for (const issue of result) {
        const field = formField(issue.field);
        if (field) fields[field] ??= issue.message;
        else otherIssue ||= issue.message;
      }
      issues.value = fields;
      formError.value = otherIssue;
      return result.length ? null : profile;
    } catch {
      if (request === revision) formError.value = t("common.validationUnavailable");
      return null;
    }
  }

  function onInput() {
    reset();
    timer = setTimeout(() => { void validateDraft(); }, 250);
  }

  async function validateForSave() {
    if (submitting.value) return null;
    clearTimeout(timer);
    const request = ++revision;
    submitting.value = true;
    try {
      return await validateDraft();
    } finally {
      if (request === revision) submitting.value = false;
    }
  }

  onUnmounted(reset);
  return { issues, formError, submitting, onInput, reset, validateForSave };
}
