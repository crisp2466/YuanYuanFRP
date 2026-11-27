import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// ---------------------------------------------------------------------------
// Wire types — mirror src-tauri/src/types.rs (camelCase over the bridge).
// ---------------------------------------------------------------------------

export type ProxyType = "tcp" | "udp" | "http" | "https";

export interface ProxyConfig {
  id: string;
  name: string;
  type: ProxyType;
  localIP: string;
  localPort: number;
  remotePort: number;
  customDomains: string[];
  disabled: boolean;
}

export interface Profile {
  id: string;
  name: string;
  serverAddr: string;
  serverPort: number;
  token: string;
  proxies: ProxyConfig[];
  createdAt: string;
  updatedAt: string;
}

export interface Settings {
  language: string;
  theme: string;
  closeToTray: boolean;
  autoStart: boolean;
  autoConnect: boolean;
  autoUpdate: boolean;
  startMinimized: boolean;
  frpcSource: string;
  autoReconnect: boolean;
}

export interface RuntimeInfo {
  installed: boolean;
  version: string;
  latestVersion: string;
  path: string;
  updateAvailable: boolean;
  pid: number;
  startedAt: string;
}

export interface AppState {
  profiles: Profile[];
  activeProfileId: string;
  running: boolean;
  status: string;
  settings: Settings;
  runtime: RuntimeInfo;
}

export interface LogEntry {
  id: number;
  time: string;
  level: string;
  message: string;
}

export interface ValidationIssue {
  field: string;
  message: string;
}

export interface DownloadProgress {
  active: boolean;
  stage: string;
  percent: number;
  downloaded: number;
  total: number;
  error: string;
}

export type Unsubscribe = () => void;

// ---------------------------------------------------------------------------
// Environment detection
// ---------------------------------------------------------------------------

function isTauriEnvironment(): boolean {
  if (typeof window === "undefined") return false;
  return "__TAURI_INTERNALS__" in window || "__TAURI__" in window;
}

const isTauri = isTauriEnvironment();

export function isTauriApp(): boolean {
  return isTauri;
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

export async function getState(): Promise<AppState> {
  if (isTauri) return invoke<AppState>("get_state");
  return mockState();
}

export async function saveProfile(profile: Profile): Promise<Profile> {
  if (isTauri) return invoke<Profile>("save_profile", { profile });
  return saveMockProfile(profile);
}

export async function deleteProfile(id: string): Promise<void> {
  if (isTauri) return invoke<void>("delete_profile", { id });
  mockStateValue.profiles = mockStateValue.profiles.filter((p) => p.id !== id);
}

export async function duplicateProfile(id: string): Promise<Profile> {
  if (isTauri) return invoke<Profile>("duplicate_profile", { id });
  const src = mockStateValue.profiles.find((p) => p.id === id);
  if (!src) throw new Error("配置不存在");
  const clone: Profile = {
    ...src,
    id: crypto.randomUUID(),
    name: `${src.name} 副本`,
    proxies: src.proxies.map((p) => ({ ...p, id: crypto.randomUUID() })),
  };
  mockStateValue.profiles.push(clone);
  return clone;
}

export async function activateProfile(id: string): Promise<void> {
  if (isTauri) return invoke<void>("activate_profile", { id });
  mockStateValue.activeProfileId = id;
}

export async function start(): Promise<void> {
  if (isTauri) return invoke<void>("start");
  mockStateValue.running = true;
  mockStateValue.status = "running";
}

export async function stop(): Promise<void> {
  if (isTauri) return invoke<void>("stop");
  mockStateValue.running = false;
  mockStateValue.status = "stopped";
}

export async function restart(): Promise<void> {
  if (isTauri) return invoke<void>("restart");
  mockStateValue.status = "running";
}

export async function getLogs(): Promise<LogEntry[]> {
  if (isTauri) return invoke<LogEntry[]>("get_logs");
  return mockLogs();
}

export async function clearLogs(): Promise<void> {
  if (isTauri) return invoke<void>("clear_logs");
}

export async function validateProfile(profile: Profile): Promise<ValidationIssue[]> {
  if (isTauri) return invoke<ValidationIssue[]>("validate_profile", { profile });
  return [];
}

export async function updateSettings(settings: Settings): Promise<void> {
  if (isTauri) return invoke<void>("update_settings", { settings });
  mockStateValue.settings = settings;
}

export async function checkForUpdate(): Promise<RuntimeInfo> {
  if (isTauri) return invoke<RuntimeInfo>("check_for_update");
  return { ...mockStateValue.runtime, latestVersion: "0.72.0", updateAvailable: true };
}

export async function installUpdate(): Promise<void> {
  if (isTauri) return invoke<void>("install_update");
  mockStateValue.runtime = {
    ...mockStateValue.runtime,
    installed: true,
    version: "0.72.0",
    latestVersion: "0.72.0",
    updateAvailable: false,
  };
}

export async function hideWindow(): Promise<void> {
  if (isTauri) return invoke<void>("hide_window");
}

export async function showWindow(): Promise<void> {
  if (isTauri) return invoke<void>("show_window");
}

export async function quit(): Promise<void> {
  if (isTauri) return invoke<void>("quit");
}

/** Opens (or reveals) the frpc TOML generated for a profile. */
export async function openConfigFile(profileId: string, reveal = false): Promise<string> {
  if (isTauri) return invoke<string>("open_config_file", { profileId, reveal });
  return "(browser preview) toml/<profile-id>.toml";
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

function subscribe<T>(event: string, cb: (payload: T) => void): Unsubscribe {
  if (!isTauri) return () => {};
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  listen<T>(event, (e) => {
    if (e.payload) cb(e.payload);
  }).then((fn) => {
    if (disposed) fn();
    else unlisten = fn;
  });
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export function onStateChange(cb: (state: AppState) => void): Unsubscribe {
  return subscribe<AppState>("state:changed", cb);
}

export function onLogsBatch(cb: (logs: LogEntry[]) => void): Unsubscribe {
  return subscribe<LogEntry[]>("logs:batch", cb);
}

export function onUpdateProgress(cb: (progress: DownloadProgress) => void): Unsubscribe {
  return subscribe<DownloadProgress>("update:progress", cb);
}

// ---------------------------------------------------------------------------
// Browser preview data (never used inside the Tauri shell)
// ---------------------------------------------------------------------------

const mockStateValue: AppState = {
  profiles: [
    {
      id: "demo-home",
      name: "家庭服务器",
      serverAddr: "frp.example.com",
      serverPort: 7000,
      token: "demo-token",
      proxies: [
        {
          id: "p1",
          name: "SSH",
          type: "tcp",
          localIP: "127.0.0.1",
          localPort: 22,
          remotePort: 6022,
          customDomains: [],
          disabled: false,
        },
        {
          id: "p2",
          name: "Web",
          type: "http",
          localIP: "127.0.0.1",
          localPort: 8080,
          remotePort: 0,
          customDomains: ["home.example.com"],
          disabled: false,
        },
      ],
      createdAt: "2026-11-26T12:00:00Z",
      updatedAt: "2026-11-26T12:00:00Z",
    },
    {
      id: "demo-office",
      name: "办公网络",
      serverAddr: "10.0.0.5",
      serverPort: 7000,
      token: "",
      proxies: [
        {
          id: "p3",
          name: "RDP",
          type: "tcp",
          localIP: "127.0.0.1",
          localPort: 3389,
          remotePort: 6389,
          customDomains: [],
          disabled: false,
        },
      ],
      createdAt: "2026-11-26T12:00:00Z",
      updatedAt: "2026-11-26T12:00:00Z",
    },
  ],
  activeProfileId: "demo-home",
  running: false,
  status: "stopped",
  settings: {
    language: "zh-CN",
    theme: "dark",
    closeToTray: true,
    autoStart: false,
    autoConnect: false,
    autoUpdate: true,
    startMinimized: false,
    frpcSource: "ghproxy",
    autoReconnect: true,
  },
  runtime: {
    installed: false,
    version: "",
    latestVersion: "0.72.0",
    path: "",
    updateAvailable: true,
    pid: 0,
    startedAt: "",
  },
};

function mockState(): AppState {
  return JSON.parse(JSON.stringify(mockStateValue));
}

function saveMockProfile(profile: Profile): Profile {
  const idx = mockStateValue.profiles.findIndex((p) => p.id === profile.id);
  if (idx >= 0) {
    mockStateValue.profiles[idx] = { ...profile };
  } else {
    const id = profile.id || crypto.randomUUID();
    mockStateValue.profiles.push({ ...profile, id });
    profile.id = id;
  }
  return profile;
}

function mockLogs(): LogEntry[] {
  return [
    { id: 1, time: "2026-11-26T13:00:00Z", level: "info", message: "[I] frpc 已启动（预览模式）" },
    { id: 2, time: "2026-11-26T13:00:01Z", level: "info", message: "[I] login to server success" },
  ];
}
