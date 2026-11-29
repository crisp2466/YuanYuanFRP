import { reactive, computed } from "vue";
import { createDiscreteApi, darkTheme } from "naive-ui";
import * as api from "./api";
import { setLanguage, t } from "./i18n";
import { LEGAL_VERSION, type LegalTab } from "./legal";
import { applyTokens, cacheTokens, DEFAULT_THEME_COLOR, DEFAULT_THEME_STYLE, naiveOverrides, readCachedTokens, resolveTokens, type ThemeTokens } from "./theme";

/** Surfaces backend errors instead of letting them vanish as unhandled rejections. */
function fail(err: unknown) {
  const text =
    typeof err === "string"
      ? err
      : err instanceof Error
        ? err.message
        : String(err ?? t("common.actionFailed"));
  message.error(text);
}

/** Runs an action with busy-state handling and user-visible error reporting. */
async function act(fn: () => Promise<void>, refreshAfter = true) {
  if (state.busy) return;
  state.busy = true;
  try {
    await fn();
  } catch (err) {
    fail(err);
  } finally {
    if (refreshAfter) await refresh();
    state.busy = false;
  }
}

type View = "profile" | "processes" | "logs" | "settings";

const maxLogs = 1000;
let lastClearedLogId = 0;
let stateEventVersion = 0;
let navigationRequest = 0;
let themeRequest = 0;
let pendingSettingsWrite = Promise.resolve();
let pendingAppUpdateCheck: Promise<api.AppReleaseCheck> | undefined;
let checkedAppUpdateOnLaunch = false;

function readCachedTheme(): "dark" | "light" {
  try {
    const cached = localStorage.getItem("yy-theme");
    if (cached === "light" || cached === "dark") return cached;
  } catch {
    // 隐私模式下 localStorage 可能不可用，按系统主题走
  }
  return systemIsDark() ? "dark" : "light";
}

function readLegalAccepted(): boolean {
  try {
    return localStorage.getItem("yy-legal-accepted") === LEGAL_VERSION;
  } catch {
    return false;
  }
}

const legalAccepted = readLegalAccepted();

const state = reactive({
  loaded: false,
  appState: null as api.AppState | null,
  /** 实际生效的主题，CSS 变量与 naive-ui 共同读取，避免两者不同步 */
  resolvedTheme: readCachedTheme(),
  tokens: readCachedTokens(readCachedTheme() === "dark") as ThemeTokens,
  /** 设置页切换主题时的即时预览值，持久化完成后清空 */
  themeOverride: null as string | null,
  themeStyleOverride: null as string | null,
  themeColorOverride: null as string | null,
  logs: [] as api.LogEntry[],
  logsPaused: false,
  logsClearing: false,
  pendingLogs: [] as api.LogEntry[],
  view: "profile" as View,
  logsProfileId: "",
  profileModalOpen: false,
  editingProfile: null as api.Profile | null,
  profileIsNew: false,
  proxyModalOpen: false,
  editingProxy: null as api.ProxyConfig | null,
  proxyIsNew: false,
  proxyProfileId: "",
  busy: false,
  download: null as api.DownloadProgress | null,
  appUpdateProgress: null as api.AppUpdateProgress | null,
  appRelease: null as api.AppReleaseCheck | null,
  appUpdateVersion: "",
  legalAccepted,
  legalOpen: !legalAccepted,
  legalConsent: !legalAccepted,
  legalTab: "privacy" as LegalTab,
});

const { message } = createDiscreteApi(["message"], {
  configProviderProps: computed(() => ({
    theme: state.resolvedTheme === "dark" ? darkTheme : null,
    themeOverrides: naiveOverrides(state.tokens),
  })),
});

const profiles = computed(() => state.appState?.profiles ?? []);
const activeProfile = computed(() => profiles.value.find((p) => p.id === state.appState?.activeProfileId) ?? null);
const processes = computed(() => state.appState?.processes ?? []);
const hasRunningProcesses = computed(() => processes.value.some(process => process.running));

function systemIsDark() {
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true;
}

function resolveTheme(theme: string): "dark" | "light" {
  if (theme === "system") return systemIsDark() ? "dark" : "light";
  return theme === "light" ? "light" : "dark";
}

function appearanceValue(key: "theme" | "themeStyle" | "themeColor"): string {
  const overrides = {
    theme: state.themeOverride,
    themeStyle: state.themeStyleOverride,
    themeColor: state.themeColorOverride,
  };
  const fallback = { theme: "system", themeStyle: DEFAULT_THEME_STYLE, themeColor: DEFAULT_THEME_COLOR };
  return overrides[key] ?? state.appState?.settings[key] ?? fallback[key];
}

/** 单一真源：同时更新 CSS 变量（data-theme / 内联 token）与 naive-ui 使用的 resolvedTheme。 */
function applyTheme() {
  const theme = appearanceValue("theme");
  const style = appearanceValue("themeStyle");
  const color = appearanceValue("themeColor");
  const resolved = resolveTheme(theme);
  const root = document.documentElement;
  const styleAttr = style === "glass" || style === "fluent" ? style : "material";
  root.setAttribute("data-theme", resolved);
  root.setAttribute("data-theme-style", styleAttr);
  state.resolvedTheme = resolved;
  state.tokens = resolveTokens(style, color, resolved === "dark");
  applyTokens(state.tokens);
  cacheTokens(style, color);
  try {
    localStorage.setItem("yy-theme", theme);
  } catch {
    // 隐私模式下 localStorage 可能不可用，忽略即可
  }
}

/**
 * 主题属于「选了就该立刻看到」的设置：立即完整切换预览，并自动写入磁盘，
 * 不需要用户再点「保存」；其他设置仍走 updateSettings。
 */
async function setAppearance(patch: { theme?: string; themeStyle?: string; themeColor?: string }) {
  if (!state.appState) return;
  const request = ++themeRequest;
  if (patch.theme !== undefined) state.themeOverride = patch.theme;
  if (patch.themeStyle !== undefined) state.themeStyleOverride = patch.themeStyle;
  if (patch.themeColor !== undefined) state.themeColorOverride = patch.themeColor;
  applyTheme();
  try {
    await writeSettings(async () => {
      if (request !== themeRequest || !state.appState) return;
      await api.updateSettings({
        ...state.appState.settings,
        theme: appearanceValue("theme"),
        themeStyle: appearanceValue("themeStyle"),
        themeColor: appearanceValue("themeColor"),
      });
      await refresh();
    });
  } catch (err) {
    fail(err);
    await refresh();
  } finally {
    if (request === themeRequest) {
      state.themeOverride = null;
      state.themeStyleOverride = null;
      state.themeColorOverride = null;
      applyTheme();
    }
  }
}

function setTheme(theme: string) {
  return setAppearance({ theme });
}

function setThemeStyle(themeStyle: string) {
  return setAppearance({ themeStyle });
}

function setThemeColor(themeColor: string) {
  return setAppearance({ themeColor });
}

function writeSettings(write: () => Promise<void>) {
  const result = pendingSettingsWrite.then(write);
  pendingSettingsWrite = result.catch(() => {});
  return result;
}

function mergeLogs(current: api.LogEntry[], batch: api.LogEntry[]) {
  const byId = new Map(current.map((entry) => [entry.id, entry]));
  for (const entry of batch) {
    if (entry.id > lastClearedLogId) byId.set(entry.id, entry);
  }
  return [...byId.values()].sort((a, b) => a.id - b.id).slice(-maxLogs);
}

const failureNoticeTimes = new Map<string, number>();
const frpcErrorNoticeTimes = new Map<string, number>();

function shouldNotify(map: Map<string, number>, key: string, window: number) {
  const now = Date.now();
  const last = map.get(key);
  if (last !== undefined && now - last < window) return false;
  map.set(key, now);
  if (map.size > 200) {
    for (const [entryKey, at] of map) if (now - at >= window) map.delete(entryKey);
  }
  return true;
}

/** Surfaces frpc failures that otherwise only appear in the log page. */
function notifyProcessFailure(failure: api.ProcessFailure) {
  if (!shouldNotify(failureNoticeTimes, failure.profileId, 30_000)) return;
  if (failure.status === "error") message.error(failure.message, { duration: 8000 });
  else message.warning(failure.message, { duration: 8000 });
}

function notifyFrpcErrors(batch: api.LogEntry[]) {
  const latest = new Map<string, api.LogEntry>();
  for (const entry of batch) {
    if (entry.level === "error" && entry.source === "frpc") latest.set(entry.profileId, entry);
  }
  for (const entry of latest.values()) {
    if (!shouldNotify(frpcErrorNoticeTimes, entry.profileId, 15_000)) continue;
    message.error(entry.message, { duration: 8000 });
  }
}

function appendLogs(batch: api.LogEntry[], live = false) {
  if (live) notifyFrpcErrors(batch);
  if (state.logsPaused) {
    const visibleIds = new Set(state.logs.map((entry) => entry.id));
    state.pendingLogs = mergeLogs(state.pendingLogs, batch.filter((entry) => !visibleIds.has(entry.id)));
  } else {
    state.logs = mergeLogs(state.logs, batch);
  }
}

function applyAppState(next: api.AppState) {
  state.appState = next;
  setLanguage(next.settings.language);
  applyTheme();
}

async function refresh() {
  const version = stateEventVersion;
  try {
    const next = await api.getState();
    if (version === stateEventVersion) applyAppState(next);
  } catch (err) {
    fail(err);
  } finally {
    state.loaded = true;
  }
}

async function init() {
  const subscriptions = await Promise.allSettled([
    api.onStateChange((next) => {
      stateEventVersion++;
      applyAppState(next);
    }),
    api.onLogsBatch((batch) => appendLogs(batch, true)),
    api.onProcessFailed(notifyProcessFailure),
    api.onUpdateProgress((progress) => {
      state.download = progress;
    }),
    api.onAppUpdateProgress((progress) => {
      state.appUpdateProgress = progress;
    }),
  ]);
  for (const subscription of subscriptions) {
    if (subscription.status === "rejected") fail(subscription.reason);
  }
  await Promise.all([refresh(), loadLogs()]);
  // 「跟随系统」时响应 Windows 深浅色切换
  const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
  mq?.addEventListener?.("change", () => {
    if (!state.themeOverride && (state.appState?.settings.theme ?? "system") === "system") {
      applyTheme();
    }
  });
}

function setView(view: View, logsProfileId = "") {
  navigationRequest++;
  state.view = view;
  if (view === "logs") {
    state.logsProfileId = logsProfileId;
    void loadLogs();
  }
}

function openLegal(tab: LegalTab = "privacy") {
  state.legalTab = tab;
  state.legalConsent = false;
  state.legalOpen = true;
}

function closeLegal() {
  if (state.legalConsent) return;
  state.legalOpen = false;
}

function acceptLegal() {
  try {
    localStorage.setItem("yy-legal-accepted", LEGAL_VERSION);
  } catch {}
  state.legalAccepted = true;
  state.legalConsent = false;
  state.legalOpen = false;
}

async function declineLegal() {
  try {
    await api.quit();
  } catch (err) {
    fail(err);
  }
}

function openProfileNew() {
  state.editingProfile = {
    id: "",
    name: "",
    serverAddr: "",
    serverPort: 7000,
    publicHost: "",
    token: "",
    proxies: [],
    createdAt: "",
    updatedAt: "",
  };
  state.profileIsNew = true;
  state.profileModalOpen = true;
}

function openProfileEdit(id: string) {
  const profile = state.appState?.profiles.find((p) => p.id === id);
  if (!profile) return;
  state.editingProfile = JSON.parse(JSON.stringify(profile));
  state.profileIsNew = false;
  state.profileModalOpen = true;
}

async function saveProfile(profile: api.Profile) {
  const isNew = state.profileIsNew;
  const request = navigationRequest;
  await act(async () => {
    const saved = await api.saveProfile(profile);
    try {
      if (isNew) {
        await api.activateProfile(saved.id);
        if (request === navigationRequest) setView("profile");
      }
    } finally {
      state.profileModalOpen = false;
    }
  });
}

async function deleteProfile(id: string) {
  await act(async () => {
    await api.deleteProfile(id);
  });
}

async function duplicateProfile(id: string) {
  await act(async () => {
    await api.duplicateProfile(id);
  });
}

async function activateProfile(id: string) {
  if (state.appState?.activeProfileId === id) {
    if (id) setView("profile");
    return;
  }
  const request = navigationRequest;
  await act(async () => {
    await api.activateProfile(id);
    if (id && request === navigationRequest) setView("profile");
  });
}

async function start(profileId?: string) {
  await act(async () => {
    await api.start(profileId);
  });
}

async function stop(profileId?: string) {
  await act(async () => {
    await api.stop(profileId);
  });
}

async function stopAll() {
  await act(api.stopAll);
}

async function restart(profileId?: string) {
  await act(async () => {
    await api.restart(profileId);
  });
}

async function loadLogs() {
  try {
    appendLogs(await api.getLogs());
  } catch (err) {
    fail(err);
  }
}

async function clearLogs() {
  if (state.logsClearing) return;
  state.logsClearing = true;
  try {
    lastClearedLogId = await api.clearLogs();
    state.logs = state.logs.filter((entry) => entry.id > lastClearedLogId);
    state.pendingLogs = state.pendingLogs.filter((entry) => entry.id > lastClearedLogId);
  } catch (err) {
    fail(err);
  } finally {
    state.logsClearing = false;
  }
}

function toggleLogsPause() {
  state.logsPaused = !state.logsPaused;
  if (!state.logsPaused && state.pendingLogs.length) {
    state.logs = mergeLogs(state.logs, state.pendingLogs);
    state.pendingLogs = [];
  }
}

function openProxyNew(profileId: string) {
  state.proxyProfileId = profileId;
  state.editingProxy = {
    id: "",
    name: "",
    type: "tcp" as api.ProxyConfig["type"],
    localIP: "127.0.0.1",
    localPort: 8080,
    remotePort: 6000,
    customDomains: [],
    disabled: false,
  };
  state.proxyIsNew = true;
  state.proxyModalOpen = true;
}

function openProxyEdit(profileId: string, proxy: api.ProxyConfig) {
  state.proxyProfileId = profileId;
  state.editingProxy = JSON.parse(JSON.stringify(proxy));
  state.proxyIsNew = false;
  state.proxyModalOpen = true;
}

async function saveProxy(profile: api.Profile) {
  await act(async () => {
    await api.saveProfile(profile);
    state.proxyModalOpen = false;
  });
}

async function deleteProxy(profileId: string, proxyId: string) {
  const profile = state.appState?.profiles.find((p) => p.id === profileId);
  if (!profile) return;
  await act(async () => {
    await api.saveProfile({ ...profile, proxies: profile.proxies.filter((p) => p.id !== proxyId) });
  });
}

/** Enables/disables a tunnel; a disabled one is left out of the frpc config. */
async function toggleProxy(profileId: string, proxyId: string, disabled: boolean) {
  const profile = state.appState?.profiles.find((p) => p.id === profileId);
  if (!profile) return;
  await act(async () => {
    const proxies = profile.proxies.map((p) => p.id === proxyId ? { ...p, disabled } : p);
    await api.saveProfile({ ...profile, proxies });
  });
}

async function updateSettings(settings: api.Settings) {
  const draft = { ...settings };
  await act(async () => {
    await writeSettings(async () => {
      try {
        await api.updateSettings({
          ...draft,
          theme: appearanceValue("theme"),
          themeStyle: appearanceValue("themeStyle"),
          themeColor: appearanceValue("themeColor"),
        });
      } finally {
        await refresh();
      }
    });
  }, false);
}

async function checkForUpdate() {
  await act(async () => {
    await api.checkForUpdate();
  });
}

function checkAppUpdate(onLaunch = false): Promise<api.AppReleaseCheck> {
  if (!["downloading", "verifying", "launching", "launched"].includes(state.appUpdateProgress?.stage ?? "")) {
    state.appUpdateProgress = null;
  }
  if (!pendingAppUpdateCheck) {
    pendingAppUpdateCheck = api.checkAppUpdate(onLaunch)
      .then((release) => {
        state.appRelease = release;
        return release;
      })
      .finally(() => {
        pendingAppUpdateCheck = undefined;
      });
  }
  return pendingAppUpdateCheck;
}

async function checkAppUpdateOnLaunch() {
  if (!api.isTauriApp() || checkedAppUpdateOnLaunch) return;
  checkedAppUpdateOnLaunch = true;
  try {
    const release = await checkAppUpdate(true);
    if (release.updateAvailable && release.latestVersion) {
      state.appUpdateVersion = release.latestVersion;
    }
  } catch {
    // The native command records the error in Logs.
  }
}

async function downloadAppUpdate() {
  await act(async () => {
    state.appUpdateProgress = {
      stage: "downloading",
      percent: 0,
      downloaded: 0,
      total: 0,
      error: "",
    };
    await api.downloadAppUpdate();
  });
}

async function openAppUpdateReleases() {
  try {
    await api.openAppReleases();
    return true;
  } catch {
    message.error(t("settings.appReleasePageFailed"));
    return false;
  }
}

async function installUpdate(onLaunch = false, version?: string) {
  // The download runs in the background; progress arrives via onUpdateProgress.
  await act(async () => {
    await api.installUpdate(onLaunch, version);
  });
}

async function loadFrpcVersions(): Promise<string[]> {
  let versions: string[] = [];
  await act(async () => {
    versions = await api.listFrpcVersions();
  });
  return versions;
}

async function cancelUpdate() {
  await act(async () => {
    await api.cancelUpdate();
  });
}

/** Opens (or reveals) the frpc TOML generated for the profile. */
async function openConfigFile(profileId: string, reveal = false) {
  try {
    await api.openConfigFile(profileId, reveal);
  } catch (err) {
    fail(err);
  }
}

async function copyAccessAddress(address: string) {
  if (navigator.clipboard) {
    try {
      await navigator.clipboard.writeText(address);
      message.success(t("tunnels.addressCopied"));
      return;
    } catch {
      // Some desktop WebViews do not grant the Clipboard API on their origin.
    }
  }
  const previous = document.activeElement;
  const input = document.createElement("textarea");
  input.value = address;
  input.readOnly = true;
  input.style.cssText = "position: fixed; opacity: 0; width: 1px; height: 1px;";
  document.body.append(input);
  try {
    input.select();
    if (!document.execCommand("copy")) throw new Error("Copy was denied");
    message.success(t("tunnels.addressCopied"));
  } catch {
    message.error(t("tunnels.copyFailed"));
  } finally {
    input.remove();
    if (previous instanceof HTMLElement) previous.focus({ preventScroll: true });
  }
}

export function useStore() {
  return {
    state,
    profiles,
    activeProfile,
    processes,
    hasRunningProcesses,
    init,
    refresh,
    setView,
    openLegal,
    closeLegal,
    acceptLegal,
    declineLegal,
    openProfileNew,
    openProfileEdit,
    saveProfile,
    deleteProfile,
    duplicateProfile,
    activateProfile,
    start,
    stop,
    stopAll,
    restart,
    loadLogs,
    clearLogs,
    toggleLogsPause,
    openProxyNew,
    openProxyEdit,
    saveProxy,
    deleteProxy,
    toggleProxy,
    setTheme,
    setThemeStyle,
    setThemeColor,
    updateSettings,
    checkForUpdate,
    checkAppUpdate,
    checkAppUpdateOnLaunch,
    downloadAppUpdate,
    openAppUpdateReleases,
    installUpdate,
    loadFrpcVersions,
    cancelUpdate,
    copyAccessAddress,
    openConfigFile,
  };
}
