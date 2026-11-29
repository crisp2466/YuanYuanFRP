//! Persistent storage for profiles, settings and the active selection.
//! Files live under `%APPDATA%\YuanYuanFRP` (the NSIS uninstaller's
//! "Delete app data" checkbox also clears the older `cn.yuanyuan.frp` folder).

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::id::new_id;
use crate::types::{Profile, Settings, FRPC_SOURCE_GHFAST, FRPC_SOURCE_GHPROXY, FRPC_SOURCE_GITHUB};
use crate::validation::{valid_profile_id, validate_profile};

const PROFILES_FILE: &str = "profiles.json";
const SETTINGS_FILE: &str = "settings.json";
const ACTIVE_FILE: &str = "active.json";
const LANGUAGES: &[&str] = &["zh-CN", "en"];
const THEMES: &[&str] = &["system", "dark", "light"];
const THEME_STYLES: &[&str] = &["material", "glass", "fluent"];
const THEME_COLORS: &[&str] = &["violet", "blue", "teal", "green", "orange", "pink"];
const DEFAULT_THEME_COLOR: &str = "teal";
const FRPC_SOURCES: &[&str] = &[FRPC_SOURCE_GHPROXY, FRPC_SOURCE_GHFAST, FRPC_SOURCE_GITHUB];

pub struct Store {
    dir: PathBuf,
    profiles: Vec<Profile>,
    settings: Settings,
    active_profile_id: String,
    blocked_files: BTreeMap<&'static str, String>,
    load_warnings: Vec<String>,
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

    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", year, m, d, h, mi, s)
}

impl Store {
    pub fn load(dir: PathBuf) -> Self {
        let mut blocked_files = BTreeMap::new();
        let mut profiles =
            read_store_file::<Option<Vec<Profile>>>(&dir, PROFILES_FILE, &mut blocked_files)
                .flatten()
                .unwrap_or_default();
        let mut profile_ids = HashSet::new();
        if profiles.iter().any(|profile| {
            !valid_profile_id(&profile.id) || !profile_ids.insert(profile.id.to_ascii_lowercase())
        }) {
            blocked_files.insert(PROFILES_FILE, "配置标识无效或重复".into());
            profiles.clear();
        }
        for profile in &mut profiles {
            normalize_proxy_ids(profile);
        }

        let mut settings: Settings =
            read_store_file(&dir, SETTINGS_FILE, &mut blocked_files).unwrap_or_default();
        if blocked_files.contains_key(SETTINGS_FILE) {
            settings.auto_update = false;
            settings.auto_check_app_updates = Some(false);
        }
        if !settings.auto_update {
            settings.auto_install_frpc.get_or_insert(false);
        }
        let mut load_warnings = Vec::new();
        if validate_settings(&settings).is_err() {
            load_warnings.push("settings.json 包含不支持的选项，已使用对应默认值".into());
        }
        normalize_settings(&mut settings);

        #[derive(serde::Deserialize)]
        struct Active {
            #[serde(default)]
            id: String,
        }
        let mut active_profile_id =
            read_store_file::<Active>(&dir, ACTIVE_FILE, &mut blocked_files)
                .map(|a| a.id)
                .unwrap_or_default();

        if !active_profile_id.is_empty() && !profiles.iter().any(|p| p.id == active_profile_id) {
            active_profile_id.clear();
            load_warnings.push("active.json 指向无法读取的配置，启动时未选中配置".into());
        }

        load_warnings.extend(blocked_files.iter().map(|(file, reason)| {
            format!("无法读取 {file}：{reason}。已保留原文件，修复后请重新启动应用")
        }));
        Self {
            dir,
            profiles,
            settings,
            active_profile_id,
            blocked_files,
            load_warnings,
        }
    }

    pub fn take_load_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.load_warnings)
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
        self.ensure_writable(PROFILES_FILE)?;
        if let Some(issue) = validate_profile(&profile, &self.profiles, &profile.id).first() {
            return Err(issue.message.clone());
        }
        if self
            .profiles
            .iter()
            .any(|saved| saved.id != profile.id && saved.id.eq_ignore_ascii_case(&profile.id))
        {
            return Err("配置标识重复".into());
        }

        let now = now_rfc3339();
        profile.updated_at = now.clone();
        profile.name = profile.name.trim().to_string();
        profile.server_addr = profile.server_addr.trim().to_string();
        profile.public_host = profile.public_host.trim().to_string();
        normalize_proxy_ids(&mut profile);
        for proxy in &mut profile.proxies {
            if !proxy.disabled {
                proxy.name = proxy.name.trim().to_string();
                proxy.local_ip = match proxy.local_ip.trim() {
                    "" => "127.0.0.1".into(),
                    ip => ip.to_string(),
                };
                for domain in &mut proxy.custom_domains {
                    *domain = domain.trim().to_string();
                }
            }
        }

        let mut profiles = self.profiles.clone();
        if profile.id.is_empty() {
            profile.id = new_profile_id(&profiles);
            profile.created_at = now;
            profiles.push(profile.clone());
        } else if let Some(saved) = profiles.iter_mut().find(|p| p.id == profile.id) {
            profile.created_at.clone_from(&saved.created_at);
            if profile.created_at.is_empty() {
                profile.created_at = now;
            }
            *saved = profile.clone();
        } else {
            profile.created_at = now;
            profiles.push(profile.clone());
        }

        self.persist_profiles(profiles)?;
        Ok(profile)
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<(), String> {
        self.ensure_writable(PROFILES_FILE)?;
        if id == self.active_profile_id {
            return Err("无法删除已选中的配置，请先切换或取消选择".into());
        }
        let mut profiles = self.profiles.clone();
        let index = profiles
            .iter()
            .position(|profile| profile.id == id)
            .ok_or_else(|| "配置不存在".to_string())?;
        profiles.remove(index);

        // The generated file contains the profile's token and can be rebuilt
        // if persisting the deletion fails.
        let generated = self.dir.join("toml").join(format!("{id}.toml"));
        if let Err(err) = fs::remove_file(generated) {
            if err.kind() != io::ErrorKind::NotFound {
                return Err(format!("无法删除生成的配置文件：{err}"));
            }
        }
        self.persist_profiles(profiles)
    }

    pub fn duplicate_profile(&mut self, id: &str) -> Result<Profile, String> {
        let src = self
            .find_profile(id)
            .cloned()
            .ok_or_else(|| "配置不存在".to_string())?;

        let mut clone = src;
        clone.id.clear();
        clone.name = unique_copy_name(&self.profiles, &clone.name);
        for proxy in &mut clone.proxies {
            proxy.id = new_id();
        }
        self.save_profile(clone)
    }

    pub fn set_active_profile(&mut self, id: &str) -> Result<(), String> {
        self.ensure_writable(ACTIVE_FILE)?;
        if !id.is_empty() && !self.profiles.iter().any(|p| p.id == id) {
            return Err("配置不存在".into());
        }
        let payload = serde_json::json!({ "id": id });
        write_json(&self.dir, ACTIVE_FILE, &payload)?;
        self.active_profile_id = id.to_string();
        Ok(())
    }

    pub fn update_settings(&mut self, mut settings: Settings) -> Result<(), String> {
        self.ensure_writable(SETTINGS_FILE)?;
        validate_settings(&settings)?;
        normalize_settings(&mut settings);
        write_json(&self.dir, SETTINGS_FILE, &settings)?;
        self.settings = settings;
        Ok(())
    }

    fn ensure_writable(&self, file: &str) -> Result<(), String> {
        match self.blocked_files.get(file) {
            Some(reason) => Err(format!(
                "无法写入 {file}：{reason}。请修复文件后重新启动应用"
            )),
            None => Ok(()),
        }
    }

    fn persist_profiles(&mut self, profiles: Vec<Profile>) -> Result<(), String> {
        write_json(&self.dir, PROFILES_FILE, &profiles)?;
        self.profiles = profiles;
        Ok(())
    }
}

fn unique_copy_name(profiles: &[Profile], base: &str) -> String {
    let base = base.trim();
    let mut name = format!("{} 副本", base);
    let mut counter = 1;
    while profiles
        .iter()
        .any(|p| p.name.trim().eq_ignore_ascii_case(&name))
    {
        name = format!("{} 副本 {}", base, counter);
        counter += 1;
    }
    name
}

fn new_profile_id(profiles: &[Profile]) -> String {
    loop {
        let id = new_id();
        if !profiles
            .iter()
            .any(|saved| saved.id.eq_ignore_ascii_case(&id))
        {
            return id;
        }
    }
}

fn normalize_proxy_ids(profile: &mut Profile) {
    let mut ids = HashSet::new();
    for proxy in &mut profile.proxies {
        if proxy.id.is_empty() || !ids.insert(proxy.id.clone()) {
            loop {
                let id = new_id();
                if ids.insert(id.clone()) {
                    proxy.id = id;
                    break;
                }
            }
        }
    }
}

pub fn validate_settings(settings: &Settings) -> Result<(), String> {
    for (value, options, label) in [
        (&settings.language, LANGUAGES, "界面语言"),
        (&settings.theme, THEMES, "主题"),
        (&settings.theme_style, THEME_STYLES, "主题风格"),
        (&settings.theme_color, THEME_COLORS, "主题配色"),
        (&settings.frpc_source, FRPC_SOURCES, "frpc 下载源"),
    ] {
        let value = value.trim();
        if !value.is_empty() && !options.contains(&value) {
            return Err(format!("{label}无效"));
        }
    }
    Ok(())
}

fn normalize_settings(settings: &mut Settings) {
    if let Some(allowed) = settings.auto_install_frpc {
        settings.auto_update = allowed;
    }
    for (value, options) in [
        (&mut settings.language, LANGUAGES),
        (&mut settings.theme, THEMES),
        (&mut settings.theme_style, THEME_STYLES),
        (&mut settings.frpc_source, FRPC_SOURCES),
    ] {
        let trimmed = value.trim();
        *value = if options.contains(&trimmed) {
            trimmed.to_string()
        } else {
            options[0].to_string()
        };
    }
    let color = settings.theme_color.trim().to_string();
    settings.theme_color = if THEME_COLORS.contains(&color.as_str()) {
        color
    } else {
        DEFAULT_THEME_COLOR.to_string()
    };
}

fn read_store_file<T: serde::de::DeserializeOwned>(
    dir: &Path,
    name: &'static str,
    blocked: &mut BTreeMap<&'static str, String>,
) -> Option<T> {
    let data = match fs::read(dir.join(name)) {
        Ok(data) => data,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return None,
        Err(err) => {
            blocked.insert(name, err.to_string());
            return None;
        }
    };
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
    match serde_json::from_slice(data) {
        Ok(value) => Some(value),
        Err(err) => {
            blocked.insert(
                name,
                format!(
                    "JSON 格式或字段类型无效（第 {} 行，第 {} 列）",
                    err.line(),
                    err.column()
                ),
            );
            None
        }
    }
}

fn write_json<T: serde::Serialize>(dir: &Path, name: &str, value: &T) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(value).map_err(|err| format!("无法编码 {name}：{err}"))?;
    atomic_write(&dir.join(name), &data).map_err(|err| format!("无法写入 {name}：{err}"))
}

/// Replaces a file only after all data have been written. Temporary files are
/// unique within the destination directory and have owner-only access on Unix.
pub(crate) fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let (temporary, mut file) = loop {
        let temporary = dir.join(format!(".write-{}.tmp", new_id()));
        match options.open(&temporary) {
            Ok(file) => break (temporary, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    };

    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProxyConfig;

    struct ConfigDir(PathBuf);

    impl ConfigDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("yuanyuanfrp-test-{}", new_id()));
            fs::create_dir(&path).expect("create test directory");
            Self(path)
        }
    }

    impl Drop for ConfigDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn example_profile() -> Profile {
        Profile {
            name: " Home ".into(),
            server_addr: " localhost ".into(),
            server_port: 7000,
            ..Profile::default()
        }
    }

    #[test]
    fn formats_epoch() {
        assert_eq!(format_epoch(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_epoch(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn failed_writes_leave_all_in_memory_state_intact() {
        let dir = ConfigDir::new();
        let mut store = Store::load(dir.0.clone());
        let profile = store.save_profile(example_profile()).unwrap();
        assert_eq!(profile.name, "Home");
        assert_eq!(profile.server_addr, "localhost");

        fs::remove_file(dir.0.join(PROFILES_FILE)).unwrap();
        for name in [PROFILES_FILE, SETTINGS_FILE, ACTIVE_FILE] {
            fs::create_dir(dir.0.join(name)).unwrap();
        }
        let mut edited = profile.clone();
        edited.name = "Alternate".into();
        assert!(store.save_profile(edited).is_err());
        assert!(store.delete_profile(&profile.id).is_err());
        assert_eq!(store.profiles()[0].name, "Home");
        assert!(store.set_active_profile(&profile.id).is_err());
        assert_eq!(store.active_profile_id(), "");
        let settings = Settings {
            theme: "light".into(),
            ..Settings::default()
        };
        assert!(store.update_settings(settings).is_err());
        assert_eq!(store.settings().theme, Settings::default().theme);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 3);
    }

    #[test]
    fn damaged_files_are_reported_and_cannot_be_overwritten() {
        let dir = ConfigDir::new();
        let broken = br#"{"unexpected":"sample-value""#;
        fs::write(dir.0.join(PROFILES_FILE), broken).unwrap();
        fs::write(dir.0.join(SETTINGS_FILE), broken).unwrap();
        let mut store = Store::load(dir.0.clone());

        let warnings = store.take_load_warnings();
        assert_eq!(warnings.len(), 2);
        assert!(warnings
            .iter()
            .all(|warning| !warning.contains("sample-value")));
        assert!(!store.settings().auto_update);
        assert_eq!(store.settings().auto_install_frpc, Some(false));
        assert_eq!(store.settings().auto_check_app_updates, Some(false));
        assert!(store.save_profile(example_profile()).is_err());
        assert!(store.update_settings(Settings::default()).is_err());
        assert_eq!(fs::read(dir.0.join(PROFILES_FILE)).unwrap(), broken);
        assert_eq!(fs::read(dir.0.join(SETTINGS_FILE)).unwrap(), broken);
    }

    #[test]
    fn loads_legacy_fields_and_preserves_state_on_reopen() {
        let dir = ConfigDir::new();
        fs::write(
            dir.0.join(SETTINGS_FILE),
            b"\xef\xbb\xbf{\"language\":\"en\",\"autoUpdate\":false}",
        )
        .unwrap();
        let mut store = Store::load(dir.0.clone());
        assert!(store.take_load_warnings().is_empty());
        assert_eq!(store.settings().language, "en");
        assert_eq!(store.settings().theme, "system");
        assert!(store.settings().auto_reconnect);
        assert!(!store.settings().auto_update);
        assert_eq!(store.settings().auto_install_frpc, Some(false));
        assert_eq!(store.settings().auto_check_app_updates, None);

        let mut profile = example_profile();
        let disabled = ProxyConfig {
            id: "shared".into(),
            disabled: true,
            ..ProxyConfig::default()
        };
        profile.proxies = vec![disabled.clone(), disabled];
        let profile = store.save_profile(profile).unwrap();
        assert_ne!(profile.proxies[0].id, profile.proxies[1].id);
        assert!(store.save_profile(example_profile()).is_err());
        store.set_active_profile(&profile.id).unwrap();
        let mut reopened = Store::load(dir.0.clone());
        assert_eq!(reopened.active_profile_id(), profile.id);
        assert!(reopened.active_profile().unwrap().proxies[1].disabled);
        assert!(reopened.delete_profile(&profile.id).is_err());
        reopened.set_active_profile("").unwrap();

        let toml_dir = dir.0.join("toml");
        let generated = crate::toml::write_toml(&profile, &toml_dir).unwrap();
        assert!(Path::new(&generated).is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let permissions = fs::metadata(&generated).unwrap().permissions().mode();
            assert_eq!(permissions & 0o077, 0);
        }
        reopened.delete_profile(&profile.id).unwrap();
        assert!(!Path::new(&generated).exists());
        assert!(Store::load(dir.0.clone()).profiles().is_empty());
    }

    #[test]
    fn update_permissions_require_explicit_opt_in_and_persist_independently() {
        let dir = ConfigDir::new();
        fs::write(dir.0.join(SETTINGS_FILE), br#"{"autoUpdate":true}"#).unwrap();
        let mut store = Store::load(dir.0.clone());
        assert_eq!(store.settings().auto_install_frpc, None);
        assert_eq!(store.settings().auto_check_app_updates, None);

        let mut settings = store.settings().clone();
        settings.auto_check_app_updates = Some(true);
        store.update_settings(settings).unwrap();
        let mut reopened = Store::load(dir.0.clone());
        assert_eq!(reopened.settings().auto_install_frpc, None);
        assert_eq!(reopened.settings().auto_check_app_updates, Some(true));

        let mut settings = reopened.settings().clone();
        settings.auto_install_frpc = Some(true);
        settings.auto_check_app_updates = Some(false);
        reopened.update_settings(settings).unwrap();
        let reopened = Store::load(dir.0.clone());
        assert_eq!(reopened.settings().auto_install_frpc, Some(true));
        assert_eq!(reopened.settings().auto_check_app_updates, Some(false));
    }
}
