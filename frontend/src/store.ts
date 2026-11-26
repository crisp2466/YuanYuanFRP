import { reactive, computed } from "vue";
import * as api from "./api";
import { setLanguage } from "./i18n";

export type View = "dashboard" | "tunnels" | "logs" | "settings";

const maxLogs = 1000;

const state = reactive({
  loaded: false,
  appState: null as api.AppState | null,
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
});

const activeProfile = computed(() => {
  const s = state.appState;
  if (!s) return null;
  return s.profiles.find((p) => p.id === s.activeProfileId) ?? null;
});

function applyTheme() {
  const theme = state.appState?.settings.theme ?? "system";
  let resolved = theme;
  if (theme === "system") {
    resolved = window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  document.documentElement.setAttribute("data-theme", resolved);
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
}

function setView(view: View) {
  state.view = view;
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
  } finally {
    state.busy = false;
  }
}

async function deleteProfile(id: string) {
  state.busy = true;
  try {
    await api.deleteProfile(id);
    await refresh();
  } finally {
    state.busy = false;
  }
}

async function duplicateProfile(id: string) {
  state.busy = true;
  try {
    await api.duplicateProfile(id);
    await refresh();
  } finally {
    state.busy = false;
  }
}

async function activateProfile(id: string) {
  state.busy = true;
  try {
    await api.activateProfile(id);
    await refresh();
  } finally {
    state.busy = false;
  }
}

async function start() {
  state.busy = true;
  try {
    await api.start();
    await refresh();
  } finally {
    state.busy = false;
  }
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
  state.busy = true;
  try {
    await api.restart();
    await refresh();
  } finally {
    state.busy = false;
  }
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

async function updateSettings(settings: api.Settings) {
  state.busy = true;
  try {
    await api.updateSettings(settings);
    await refresh();
  } finally {
    state.busy = false;
  }
}

async function checkForUpdate() {
  state.busy = true;
  try {
    await api.checkForUpdate();
    await refresh();
  } finally {
    state.busy = false;
  }
}

async function installUpdate() {
  state.busy = true;
  try {
    await api.installUpdate();
    await refresh();
  } finally {
    state.busy = false;
  }
}

export function useStore() {
  return {
    state,
    activeProfile,
    init,
    refresh,
    setView,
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
    updateSettings,
    checkForUpdate,
    installUpdate,
  };
}
