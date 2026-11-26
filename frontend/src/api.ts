import { Events } from "@wailsio/runtime";
import * as AppService from "../bindings/yuanyuanfrp/appservice.js";
import * as core from "../bindings/yuanyuanfrp/internal/core/models.js";

export type Profile = core.Profile;
export type ProxyConfig = core.ProxyConfig;
export type Settings = core.Settings;
export type AppState = core.AppState;
export type RuntimeInfo = core.RuntimeInfo;
export type LogEntry = core.LogEntry;
export type ValidationIssue = core.ValidationIssue;
export type DownloadProgress = core.DownloadProgress;

export type Unsubscribe = () => void;

function isWailsEnvironment(): boolean {
  if (typeof window === "undefined") return false;
  const anyWindow = window as unknown as {
    chrome?: { webview?: unknown };
    webkit?: { messageHandlers?: { wails?: unknown } };
  };
  return Boolean(anyWindow.chrome?.webview || anyWindow.webkit?.messageHandlers?.wails);
}

const isWails = isWailsEnvironment();

export function isWailsApp(): boolean {
  return isWails;
}

export async function getState(): Promise<AppState> {
  if (isWails) return AppService.GetState();
  return mockState();
}

export async function saveProfile(profile: Profile): Promise<Profile> {
  if (isWails) return AppService.SaveProfile(profile);
  return saveMockProfile(profile);
}

export async function deleteProfile(id: string): Promise<void> {
  if (isWails) return AppService.DeleteProfile(id);
  mockStateValue.profiles = mockStateValue.profiles.filter((p) => p.id !== id);
}

export async function duplicateProfile(id: string): Promise<Profile> {
  if (isWails) return AppService.DuplicateProfile(id);
  const src = mockStateValue.profiles.find((p) => p.id === id);
  if (!src) throw new Error("配置不存在");
  const clone: Profile = { ...src, id: crypto.randomUUID(), name: `${src.name} 副本`, proxies: src.proxies.map((p) => ({ ...p, id: crypto.randomUUID() })) };
  mockStateValue.profiles.push(clone);
  return clone;
}

export async function activateProfile(id: string): Promise<void> {
  if (isWails) return AppService.ActivateProfile(id);
  mockStateValue.activeProfileId = id;
}

export async function start(): Promise<void> {
  if (isWails) return AppService.Start();
  mockStateValue.running = true;
  mockStateValue.status = "running";
}

export async function stop(): Promise<void> {
  if (isWails) return AppService.Stop();
  mockStateValue.running = false;
  mockStateValue.status = "stopped";
}

export async function restart(): Promise<void> {
  if (isWails) return AppService.Restart();
  mockStateValue.status = "running";
}

export async function getLogs(): Promise<LogEntry[]> {
  if (isWails) return AppService.GetLogs();
  return mockLogs();
}

export async function clearLogs(): Promise<void> {
  if (isWails) return AppService.ClearLogs();
}

export async function validateProfile(profile: Profile): Promise<ValidationIssue[]> {
  if (isWails) return AppService.ValidateProfile(profile);
  return [];
}

export async function updateSettings(settings: Settings): Promise<void> {
  if (isWails) return AppService.UpdateSettings(settings);
  mockStateValue.settings = settings;
}

export async function checkForUpdate(): Promise<RuntimeInfo> {
  if (isWails) return AppService.CheckForUpdate();
  return { ...mockStateValue.runtime, latestVersion: "0.61.1", updateAvailable: true };
}

export async function installUpdate(): Promise<void> {
  if (isWails) return AppService.InstallUpdate();
  mockStateValue.runtime = { ...mockStateValue.runtime, installed: true, version: "0.61.1", latestVersion: "0.61.1", updateAvailable: false };
}

export async function hideWindow(): Promise<void> {
  if (isWails) return AppService.HideWindow();
}

export async function showWindow(): Promise<void> {
  if (isWails) return AppService.ShowWindow();
}

export async function quit(): Promise<void> {
  if (isWails) return AppService.Quit();
}

export function onStateChange(cb: (state: AppState) => void): Unsubscribe {
  if (!isWails) return () => {};
  return Events.On("state:changed", (event) => {
    if (event.data) cb(event.data as AppState);
  });
}

export function onLogsBatch(cb: (logs: LogEntry[]) => void): Unsubscribe {
  if (!isWails) return () => {};
  return Events.On("logs:batch", (event) => {
    if (event.data) cb(event.data as LogEntry[]);
  });
}

export function onUpdateProgress(cb: (progress: DownloadProgress) => void): Unsubscribe {
  if (!isWails) return () => {};
  return Events.On("update:progress", (event) => {
    if (event.data) cb(event.data as DownloadProgress);
  });
}

// Browser preview only. Production always uses the real Wails API above.
const mockStateValue: AppState = {
  profiles: [
    {
      id: "demo-home",
      name: "家庭服务器",
      serverAddr: "frp.example.com",
      serverPort: 7000,
      token: "demo-token",
      proxies: [
        { id: "p1", name: "SSH", type: core.ProxyType.ProxyTypeTCP, localIP: "127.0.0.1", localPort: 22, remotePort: 6022, customDomains: [] },
        { id: "p2", name: "Web", type: core.ProxyType.ProxyTypeHTTP, localIP: "127.0.0.1", localPort: 8080, remotePort: 0, customDomains: ["home.example.com"] },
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
        { id: "p3", name: "RDP", type: core.ProxyType.ProxyTypeTCP, localIP: "127.0.0.1", localPort: 3389, remotePort: 6389, customDomains: [] },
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
  },
  runtime: {
    installed: false,
    version: "",
    latestVersion: "0.61.1",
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
