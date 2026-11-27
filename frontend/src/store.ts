import { reactive, computed } from "vue";
import { createDiscreteApi } from "naive-ui";
import * as api from "./api";
import { setLanguage } from "./i18n";
import { LEGAL_VERSION, type LegalTab } from "./legal";

const { message } = createDiscreteApi(["message"]);

/** Surfaces backend errors instead of letting them vanish as unhandled rejections. */
function fail(err: unknown) {
  const text =
    typeof err === "string"
      ? err
      : err instanceof Error
        ? err.message
        : String(err ?? "操作失败");
  message.error(text);
}

/** Runs an action with busy-state handling and user-visible error reporting. */
async function act(fn: () => Promise<void>, refreshAfter = true) {
  state.busy = true;
  try {
    await fn();
    if (refreshAfter) await refresh();
  } catch (err) {
    fail(err);
  } finally {
    state.busy = false;
  }
}

export type View = "dashboard" | "tunnels" | "logs" | "settings";

const maxLogs = 1000;

function readCachedTheme(): "dark" | "light" {
  try {
    return localStorage.getItem("yy-theme") === "light" ? "light" : "dark";
  } catch {
    return "dark";
  }
}

function readLegalAccepted(): boolean {
  try {
    return localStorage.getItem("yy-legal-accepted") === LEGAL_VERSION;
  } catch {
    return true;
  }
}

const legalAccepted = readLegalAccepted();

const state = reactive({
  loaded: false,
  appState: null as api.AppState | null,
  /** 实际生效的主题，CSS 变量与 naive-ui 共同读取，避免两者不同步 */
  resolvedTheme: readCachedTheme(),
  /** 设置页切换主题时的即时预览值，持久化完成后清空 */
  themeOverride: null as string | null,
  logs: [] as api.LogEntry[],
  logsPaused: false,
  pendingLogs: [] as api.LogEntry[],
  view: "dashboard" as View,
  profileModalOpen: false,
  editingProfile: null as api.Profile | null,
  profileIsNew: false,
  proxyModalOpen: false,
  editingProxy: null as api.ProxyConfig | null,
  proxyIsNew: false,
  proxyProfileId: "",
  busy: false,
  download: null as api.DownloadProgress | null,
  legalAccepted,
  legalOpen: !legalAccepted,
  legalConsent: !legalAccepted,
  legalTab: "privacy" as LegalTab,
});

const activeProfile = computed(() => {
  const s = state.appState;
  if (!s) return null;
  return s.profiles.find((p) => p.id === s.activeProfileId) ?? null;
});

function systemIsDark() {
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true;
}

function resolveTheme(theme: string): "dark" | "light" {
  if (theme === "system") return systemIsDark() ? "dark" : "light";
  return theme === "light" ? "light" : "dark";
}

/** 单一真源：同时更新 CSS 变量（data-theme）与 naive-ui 使用的 resolvedTheme。 */
function applyTheme() {
  const theme = state.themeOverride ?? state.appState?.settings.theme ?? "system";
  const resolved = resolveTheme(theme);
  document.documentElement.setAttribute("data-theme", resolved);
  state.resolvedTheme = resolved;
  try {
    localStorage.setItem("yy-theme", resolved);
  } catch {
    // 隐私模式下 localStorage 可能不可用，忽略即可
  }
}

/**
 * 主题属于「选了就该立刻看到」的设置：立即完整切换预览，并自动写入磁盘，
 * 不需要用户再点「保存」；其他设置仍走 updateSettings。
 */
async function setTheme(theme: string) {
  state.themeOverride = theme;
  applyTheme();
  const current = state.appState?.settings;
  if (!current) return;
  try {
    await api.updateSettings({ ...current, theme });
    if (state.appState) state.appState.settings.theme = theme;
    state.themeOverride = null;
    applyTheme();
  } catch (err) {
    state.themeOverride = null;
    applyTheme();
    fail(err);
  }
}

function appendLogs(batch: api.LogEntry[]) {
  if (state.logsPaused) {
    state.pendingLogs.push(...batch);
    if (state.pendingLogs.length > maxLogs) {
      state.pendingLogs.splice(0, state.pendingLogs.length - maxLogs);
    }
    return;
  }
  state.logs.push(...batch);
  if (state.logs.length > maxLogs) {
    state.logs.splice(0, state.logs.length - maxLogs);
  }
}

async function refresh() {
  try {
    state.appState = await api.getState();
    if (state.appState) setLanguage(state.appState.settings.language);
    applyTheme();
  } catch (err) {
    console.error(err);
  }
  state.loaded = true;
}

async function init() {
  await refresh();
  api.onStateChange((next) => {
    state.appState = next;
    if (next) setLanguage(next.settings.language);
    applyTheme();
  });
  api.onLogsBatch((batch) => appendLogs(batch));
  api.onUpdateProgress((progress) => {
    state.download = progress;
  });
  // 「跟随系统」时响应 Windows 深浅色切换
  const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
  mq?.addEventListener?.("change", () => {
    if (!state.themeOverride && (state.appState?.settings.theme ?? "system") === "system") {
      applyTheme();
    }
  });
}

function setView(view: View) {
  state.view = view;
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
  state.busy = true;
  try {
    await api.saveProfile(profile);
    state.profileModalOpen = false;
    await refresh();
  } catch (err) {
    fail(err);
  } finally {
    state.busy = false;
  }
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
  await act(async () => {
    await api.activateProfile(id);
  });
}

async function start() {
  await act(async () => {
    await api.start();
  });
}

async function stop() {
  state.busy = true;
  try {
    await api.stop();
    await refresh();
  } finally {
    state.busy = false;
  }
}

async function restart() {
  await act(async () => {
    await api.restart();
  });
}

async function loadLogs() {
  state.logs = await api.getLogs();
}

async function clearLogs() {
  state.logs = [];
  state.pendingLogs = [];
  await api.clearLogs();
}

function toggleLogsPause() {
  state.logsPaused = !state.logsPaused;
  if (!state.logsPaused && state.pendingLogs.length) {
    appendLogs(state.pendingLogs);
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

async function saveProxy(proxy: api.ProxyConfig) {
  const profile = state.appState?.profiles.find((p) => p.id === state.proxyProfileId);
  if (!profile) return;
  const idx = profile.proxies.findIndex((p) => p.id === proxy.id);
  if (idx >= 0) {
    profile.proxies[idx] = proxy;
  } else {
    proxy.id = proxy.id || crypto.randomUUID();
    profile.proxies.push(proxy);
  }
  state.proxyModalOpen = false;
  await saveProfile(profile);
}

async function deleteProxy(profileId: string, proxyId: string) {
  const profile = state.appState?.profiles.find((p) => p.id === profileId);
  if (!profile) return;
  profile.proxies = profile.proxies.filter((p) => p.id !== proxyId);
  await saveProfile(profile);
}

/** Enables/disables a tunnel; a disabled one is left out of the frpc config. */
async function toggleProxy(profileId: string, proxyId: string, disabled: boolean) {
  const profile = state.appState?.profiles.find((p) => p.id === profileId);
  if (!profile) return;
  const proxy = profile.proxies.find((p) => p.id === proxyId);
  if (!proxy) return;
  proxy.disabled = disabled;
  await saveProfile(profile);
}

async function updateSettings(settings: api.Settings) {
  await act(async () => {
    await api.updateSettings(settings);
  });
}

async function checkForUpdate() {
  await act(async () => {
    await api.checkForUpdate();
  });
}

async function installUpdate() {
  // The download runs in the background; progress arrives via onUpdateProgress.
  state.busy = true;
  try {
    await api.installUpdate();
  } catch (err) {
    fail(err);
  } finally {
    state.busy = false;
  }
}

/** Opens (or reveals) the frpc TOML generated for the active profile. */
async function openConfigFile(reveal = false) {
  try {
    await api.openConfigFile(activeProfile.value?.id ?? "", reveal);
  } catch (err) {
    fail(err);
  }
}

export function useStore() {
  return {
    state,
    activeProfile,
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
    updateSettings,
    checkForUpdate,
    installUpdate,
    openConfigFile,
  };
}
