//! Persistent storage for profiles, settings and the active selection.
//! Files live under `%APPDATA%\cn.yuanyuan.frp` (the bundle id, which the
//! NSIS uninstaller's "Delete app data" checkbox also clears).

use std::path::{Path, PathBuf};

use crate::id::new_id;
use crate::types::{Profile, Settings};

pub struct Store {
    dir: PathBuf,
    profiles: Vec<Profile>,
    settings: Settings,
    active_profile_id: String,
}

pub fn now_rfc3339() -> String {
    // RFC3339 with second precision; the UI only needs a stable timestamp.
    let now = std::time::SystemTime::now();
    let secs = now
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_epoch(secs)
}

/// Formats a Unix timestamp as RFC3339 UTC without pulling in chrono.
fn format_epoch(secs: u64) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);

    // Civil-from-days conversion (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, m, d, h, mi, s
    )
}

impl Store {
    pub fn load(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);

        let profiles: Vec<Profile> = read_json(&dir.join("profiles.json")).unwrap_or_default();
        let settings: Settings = read_json(&dir.join("settings.json")).unwrap_or_default();

        #[derive(serde::Deserialize)]
        struct Active {
            #[serde(default)]
            id: String,
        }
        let mut active_profile_id = read_json::<Active>(&dir.join("active.json"))
            .map(|a| a.id)
            .unwrap_or_default();

        if !active_profile_id.is_empty() && !profiles.iter().any(|p| p.id == active_profile_id) {
            active_profile_id.clear();
        }

        Self {
            dir,
            profiles,
            settings,
            active_profile_id,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn active_profile_id(&self) -> &str {
        &self.active_profile_id
    }

    pub fn find_profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn active_profile(&self) -> Option<Profile> {
        self.find_profile(&self.active_profile_id).cloned()
    }

    /// Creates or updates a profile. Empty id means create.
    pub fn save_profile(&mut self, mut profile: Profile) -> Result<Profile, String> {
        if profile.name.trim().is_empty() {
            return Err("配置名称不能为空".into());
        }
        let now = now_rfc3339();
        profile.updated_at = now.clone();
        profile.name = profile.name.trim().to_string();
        profile.server_addr = profile.server_addr.trim().to_string();
        for proxy in &mut profile.proxies {
            if proxy.id.is_empty() {
                proxy.id = new_id();
            }
            if proxy.local_ip.is_empty() {
                proxy.local_ip = "127.0.0.1".into();
            }
        }

        if profile.id.is_empty() {
            profile.id = new_id();
            profile.created_at = now;
            self.profiles.push(profile.clone());
        } else if let Some(index) = self.profiles.iter().position(|p| p.id == profile.id) {
            profile.created_at = self.profiles[index].created_at.clone();
            if profile.created_at.is_empty() {
                profile.created_at = now;
            }
            self.profiles[index] = profile.clone();
        } else {
            profile.created_at = now;
            self.profiles.push(profile.clone());
        }

        self.persist_profiles()?;
        Ok(profile)
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<(), String> {
        if id == self.active_profile_id {
            return Err("无法删除正在使用的配置，请先切换或停止运行".into());
        }
        let before = self.profiles.len();
        self.profiles.retain(|p| p.id != id);
        if self.profiles.len() == before {
            return Err("配置不存在".into());
        }
        self.persist_profiles()
    }

    pub fn duplicate_profile(&mut self, id: &str) -> Result<Profile, String> {
        let src = self
            .find_profile(id)
            .cloned()
            .ok_or_else(|| "配置不存在".to_string())?;

        let mut clone = src.clone();
        clone.id = new_id();
        clone.name = unique_copy_name(&self.profiles, &src.name);
        clone.created_at = now_rfc3339();
        clone.updated_at = clone.created_at.clone();
        for proxy in &mut clone.proxies {
            proxy.id = new_id();
        }
        self.save_profile(clone)
    }

    pub fn set_active_profile(&mut self, id: &str) -> Result<(), String> {
        if !id.is_empty() && !self.profiles.iter().any(|p| p.id == id) {
            return Err("配置不存在".into());
        }
        self.active_profile_id = id.to_string();
        let payload = serde_json::json!({ "id": id });
        write_json(&self.dir.join("active.json"), &payload)
    }

    pub fn update_settings(&mut self, mut settings: Settings) -> Result<(), String> {
        if settings.language.is_empty() {
            settings.language = "zh-CN".into();
        }
        if settings.theme.is_empty() {
            settings.theme = "dark".into();
        }
        if settings.frpc_source.is_empty() {
            settings.frpc_source = crate::types::FRPC_SOURCE_GHPROXY.into();
        }
        self.settings = settings.clone();
        write_json(&self.dir.join("settings.json"), &settings)
    }

    fn persist_profiles(&self) -> Result<(), String> {
        write_json(&self.dir.join("profiles.json"), &self.profiles)
    }
}

fn unique_copy_name(profiles: &[Profile], base: &str) -> String {
    let mut name = format!("{} 副本", base);
    let mut counter = 1;
    while profiles.iter().any(|p| p.name == name) {
        name = format!("{} 副本 {}", base, counter);
        counter += 1;
    }
    name
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let data = std::fs::read(path).ok()?;
    if data.is_empty() {
        return None;
    }
    serde_json::from_slice(&data).ok()
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::format_epoch;

    #[test]
    fn formats_epoch() {
        assert_eq!(format_epoch(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_epoch(1_700_000_000), "2023-11-14T22:13:20Z");
    }
}
