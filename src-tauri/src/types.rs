//! Shared data models. Field names are camelCase on the wire so the
//! existing Vue frontend keeps working unchanged.

use serde::{Deserialize, Serialize};

pub const PROXY_TYPE_TCP: &str = "tcp";
pub const PROXY_TYPE_UDP: &str = "udp";
pub const PROXY_TYPE_HTTP: &str = "http";
pub const PROXY_TYPE_HTTPS: &str = "https";

/// Valid proxy types accepted by the UI.
pub fn valid_proxy_types() -> [&'static str; 4] {
    [
        PROXY_TYPE_TCP,
        PROXY_TYPE_UDP,
        PROXY_TYPE_HTTP,
        PROXY_TYPE_HTTPS,
    ]
}

fn null_to_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    let opt = Option::<T>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProxyConfig {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub proxy_type: String,
    // "localIP" does not round-trip through serde's camelCase rule (which would
    // produce "localIp"), and the frontend uses the all-caps IP spelling.
    // The alias keeps files written by older builds readable.
    #[serde(
        rename = "localIP",
        alias = "localIp",
        default,
        deserialize_with = "null_to_default"
    )]
    pub local_ip: String,
    #[serde(default)]
    pub local_port: u16,
    #[serde(default)]
    pub remote_port: u16,
    #[serde(default, deserialize_with = "null_to_default")]
    pub custom_domains: Vec<String>,
    /// A disabled tunnel is kept in the profile but omitted from the generated
    /// frpc config, so it is not published when frpc starts.
    #[serde(default)]
    pub disabled: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub server_addr: String,
    #[serde(default)]
    pub server_port: u16,
    #[serde(default, deserialize_with = "null_to_default")]
    pub public_host: String,
    #[serde(default)]
    pub token: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub proxies: Vec<ProxyConfig>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

pub const FRPC_SOURCE_GITHUB: &str = "github";
pub const FRPC_SOURCE_GHPROXY: &str = "ghproxy";
pub const FRPC_SOURCE_GHFAST: &str = "ghfast";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub theme_style: String,
    pub theme_color: String,
    pub close_to_tray: bool,
    pub auto_start: bool,
    pub auto_connect: bool,
    /// Legacy preference. A true value was the default and does not imply consent.
    pub auto_update: bool,
    pub auto_install_frpc: Option<bool>,
    pub auto_check_app_updates: Option<bool>,
    pub start_minimized: bool,
    pub frpc_source: String,
    /// Restart frpc automatically 5 seconds after it drops unexpectedly.
    pub auto_reconnect: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "zh-CN".into(),
            theme: "system".into(),
            theme_style: "material".into(),
            theme_color: "teal".into(),
            close_to_tray: true,
            auto_start: false,
            auto_connect: false,
            auto_update: true,
            auto_install_frpc: None,
            auto_check_app_updates: None,
            start_minimized: false,
            frpc_source: FRPC_SOURCE_GHPROXY.into(),
            auto_reconnect: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    #[serde(default)]
    pub probed: bool,
    pub installed: bool,
    pub version: String,
    pub latest_version: String,
    pub path: String,
    pub update_available: bool,
    pub pid: i32,
    pub started_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProfileProcess {
    pub profile_id: String,
    pub status: String,
    pub running: bool,
    pub reconnecting: bool,
    pub pid: i32,
    pub started_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub profiles: Vec<Profile>,
    pub active_profile_id: String,
    pub running: bool,
    pub status: String,
    pub settings: Settings,
    pub runtime: RuntimeInfo,
    #[serde(default)]
    pub processes: Vec<ProfileProcess>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: i64,
    pub time: String,
    pub level: String,
    pub message: String,
    /// Empty for application-wide messages that belong to no profile.
    pub profile_id: String,
    /// Tunnel name parsed from the frpc line; empty for connection-level output.
    pub tunnel: String,
    /// "frpc" for child output, "app" for messages produced by the client.
    #[serde(default)]
    pub source: String,
}

/// Emitted when an frpc process fails after it was started, so the UI can
/// report the reason instead of only appending it to the log history.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProcessFailure {
    pub profile_id: String,
    pub profile_name: String,
    pub status: String,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub field: String,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub active: bool,
    pub stage: String,
    pub percent: u32,
    pub downloaded: u64,
    pub total: u64,
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateProgress {
    pub stage: String,
    pub percent: u32,
    pub downloaded: u64,
    pub total: u64,
    pub error: String,
}

pub const STATUS_STOPPED: &str = "stopped";
pub const STATUS_RUNNING: &str = "running";
pub const STATUS_ERROR: &str = "error";
