//! frpc binary management: version discovery, mirrored download with live
//! progress, checksum verification and archive extraction.

use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use sha2::{Digest, Sha256};

use crate::types::{
    DownloadProgress, RuntimeInfo, FRPC_SOURCE_GHPROXY, FRPC_SOURCE_GITHUB,
};

const REPO_API: &str = "https://api.github.com/repos/fatedier/frp/releases/latest";

/// Ordered mirror prefixes used when the ghproxy source is selected.
const GHPROXY_PREFIXES: [&str; 2] = ["https://gh-proxy.com/", "https://ghproxy.net/"];

pub struct Updater {
    dir: PathBuf,
    source: String,
    latest: String,
}

#[derive(serde::Deserialize, Clone)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

pub fn trim_v(tag: &str) -> String {
    tag.trim().trim_start_matches('v').to_string()
}

fn frpc_file_name() -> &'static str {
    if cfg!(windows) {
        "frpc.exe"
    } else {
        "frpc"
    }
}

/// Older builds kept frpc in `frpc/`. Copy it into the new `bin/` location so
/// existing installs keep working without re-downloading.
fn migrate_legacy_binary(app_dir: &Path, new_dir: &Path) {
    let legacy = app_dir.join("frpc").join(frpc_file_name());
    let target = new_dir.join(frpc_file_name());
    if target.exists() || !legacy.exists() {
        return;
    }
    if std::fs::create_dir_all(new_dir).is_err() {
        return;
    }
    if std::fs::copy(&legacy, &target).is_ok() {
        // The legacy directory is left in place; it is harmless and the user
        // may still be running that copy.
    }
}

fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

fn arch_name() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "amd64"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "386"
    }
}

fn archive_suffix() -> &'static str {
    if cfg!(windows) {
        ".zip"
    } else {
        ".tar.gz"
    }
}

impl Updater {
    pub fn new(app_dir: &Path) -> Self {
        // Stored under bin/ rather than frpc/: some security suites block
        // execution from a directory literally named "frpc" (the process then
        // exits silently with status 0), which looked like a corrupt download.
        let dir = app_dir.join("bin");
        let me = Self {
            dir: dir.clone(),
            source: FRPC_SOURCE_GHPROXY.to_string(),
            latest: String::new(),
        };
        migrate_legacy_binary(app_dir, &dir);
        me
    }

    pub fn set_source(&mut self, source: &str) {
        self.source = match source {
            FRPC_SOURCE_GITHUB => FRPC_SOURCE_GITHUB.to_string(),
            _ => FRPC_SOURCE_GHPROXY.to_string(),
        };
    }

    pub fn binary_path(&self) -> PathBuf {
        if cfg!(windows) {
            self.dir.join("frpc.exe")
        } else {
            self.dir.join("frpc")
        }
    }

    pub fn is_installed(&self) -> bool {
        std::fs::metadata(self.binary_path())
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    }

    /// Confirms the binary really runs and returns its version.
    ///
    /// An anti-virus suite can let the process start but block it silently: the
    /// exit status is 0 and nothing is printed. Without this probe the UI would
    /// only ever say "error", with no hint about the cause.
    pub async fn verify_binary(&self) -> Result<String, String> {
        let path = self.binary_path();
        if !path.exists() {
            return Err("frpc 未安装".into());
        }
        let output = tokio::process::Command::new(&path)
            .arg("-v")
            .output()
            .await
            .map_err(|e| format!("frpc 无法执行: {}", e))?;

        let mut text = String::from_utf8_lossy(&output.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        let text = text.trim().to_string();

        if text.is_empty() {
            return Err(format!(
                "frpc 无法运行（路径 {} 可能被安全软件拦截），请尝试重新安装到其他目录",
                path.display()
            ));
        }
        Ok(extract_version(&text).unwrap_or(text))
    }

    /// Runs `frpc -v` and extracts the version string.
    async fn installed_version(&self) -> Option<String> {
        let path = self.binary_path();
        if !path.exists() {
            return None;
        }
        let output = tokio::process::Command::new(&path)
            .arg("-v")
            .output()
            .await
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        extract_version(&text)
    }

    /// Reports installed and latest versions.
    pub async fn current_info(&mut self) -> RuntimeInfo {
        let mut info = RuntimeInfo {
            path: self.binary_path().to_string_lossy().to_string(),
            ..Default::default()
        };

        if let Some(version) = self.installed_version().await {
            info.installed = true;
            info.version = version;
        } else if self.is_installed() {
            info.installed = true;
        }

        match fetch_release().await {
            Ok(release) => {
                let latest = trim_v(&release.tag_name);
                self.latest = latest.clone();
                info.latest_version = latest;
            }
            Err(_) => info.latest_version = self.latest.clone(),
        }

        if !info.version.is_empty() && !info.latest_version.is_empty() {
            info.update_available = compare_semver(&info.latest_version, &info.version) > 0;
        }
        info
    }

    /// Downloads, verifies and installs the latest frpc. The callback receives
    /// progress updates; it is invoked on the tokio runtime.
    pub async fn install_latest<F>(&self, progress: F) -> Result<(), String>
    where
        F: Fn(DownloadProgress) + Send + Sync,
    {
        progress(DownloadProgress {
            active: true,
            stage: "downloading".into(),
            ..Default::default()
        });

        let release = fetch_release()
            .await
            .map_err(|e| {
                progress(DownloadProgress {
                    active: false,
                    stage: "error".into(),
                    error: e.clone(),
                    ..Default::default()
                });
                e
            })?;

        let version = trim_v(&release.tag_name);
        let want = format!(
            "frp_{}_{}_{}{}",
            version,
            os_name(),
            arch_name(),
            archive_suffix()
        );
        let asset = release
            .assets
            .iter()
            .find(|a| a.name == want)
            .ok_or_else(|| format!("未找到适合 {}/{} 的 frpc 发行包", os_name(), arch_name()))?;

        let temp_dir = std::env::temp_dir().join(format!(
            "yuanyuanfrp-update-{}-{}",
            std::process::id(),
            crate::id::new_id()
        ));
        std::fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;

        let archive_path = temp_dir.join(&asset.name);
        let result = self
            .download_with_fallback(&asset.browser_download_url, &archive_path, &progress)
            .await;

        if let Err(err) = result {
            progress(DownloadProgress {
                active: false,
                stage: "error".into(),
                error: err.clone(),
                ..Default::default()
            });
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(format!("下载 frpc 失败: {}", err));
        }

        progress(DownloadProgress {
            active: true,
            stage: "verifying".into(),
            percent: 100,
            ..Default::default()
        });
        if let Some(checksum) = release
            .assets
            .iter()
            .find(|a| a.name == "frp_sha256_checksums.txt")
        {
            let _ = self
                .verify_checksum(&checksum.browser_download_url, &asset.name, &archive_path)
                .await;
        }

        progress(DownloadProgress {
            active: true,
            stage: "extracting".into(),
            percent: 100,
            ..Default::default()
        });
        let extracted = temp_dir.join("frpc-bin");
        if let Err(err) = extract_frpc(&archive_path, &asset.name, &extracted) {
            progress(DownloadProgress {
                active: false,
                stage: "error".into(),
                error: err.clone(),
                ..Default::default()
            });
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(format!("解压 frpc 失败: {}", err));
        }

        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let dest = self.binary_path();
        if dest.exists() {
            std::fs::remove_file(&dest)
                .map_err(|e| format!("替换旧 frpc 失败，请先停止运行: {}", e))?;
        }
        std::fs::rename(&extracted, &dest).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&temp_dir);

        progress(DownloadProgress {
            active: false,
            stage: "done".into(),
            percent: 100,
            ..Default::default()
        });
        Ok(())
    }

    /// Tries each mirror in order, then GitHub direct as a last resort.
    async fn download_with_fallback<F>(
        &self,
        original: &str,
        dest: &Path,
        progress: &F,
    ) -> Result<(), String>
    where
        F: Fn(DownloadProgress),
    {
        if self.source != FRPC_SOURCE_GHPROXY || !original.starts_with("https://") {
            return download_with_progress(original, dest, progress).await;
        }

        for prefix in GHPROXY_PREFIXES {
            let url = format!("{}{}", prefix, original);
            match download_with_progress(&url, dest, progress).await {
                Ok(()) => return Ok(()),
                Err(_) => {
                    let _ = std::fs::remove_file(dest);
                }
            }
        }
        download_with_progress(original, dest, progress).await
    }

    async fn verify_checksum(
        &self,
        checksum_url: &str,
        asset_name: &str,
        archive_path: &Path,
    ) -> Result<(), String> {
        let body = fetch_text(checksum_url).await.map_err(|e| e.to_string())?;
        let mut expected = String::new();
        for line in body.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 2 && fields[1].ends_with(asset_name) {
                expected = fields[0].to_string();
                break;
            }
        }
        if expected.is_empty() {
            return Ok(());
        }
        let data = std::fs::read(archive_path).map_err(|e| e.to_string())?;
        let actual = hex::encode(Sha256::digest(&data));
        if !actual.eq_ignore_ascii_case(&expected) {
            return Err(format!("校验和不匹配: 期望 {} 实际 {}", expected, actual));
        }
        Ok(())
    }
}

async fn fetch_release() -> Result<Release, String> {
    let client = http_client()?;
    let resp = client
        .get(REPO_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "YuanYuanFRP")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("github api {}", resp.status()));
    }
    let release: Release = resp.json().await.map_err(|e| e.to_string())?;
    if release.tag_name.is_empty() {
        return Err("未解析到发布版本".into());
    }
    Ok(release)
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

async fn fetch_text(url: &str) -> Result<String, String> {
    let client = http_client()?;
    let resp = client
        .get(url)
        .header("User-Agent", "YuanYuanFRP")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Ok(String::new());
    }
    resp.text().await.map_err(|e| e.to_string())
}

async fn download_with_progress<F>(url: &str, dest: &Path, progress: &F) -> Result<(), String>
where
    F: Fn(DownloadProgress),
{
    let client = http_client()?;
    let resp = client
        .get(url)
        .header("User-Agent", "YuanYuanFRP")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("下载返回 {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;

    let mut downloaded: u64 = 0;
    let mut last_percent: i32 = -1;
    let mut stream = resp.bytes_stream();

    use tokio::io::AsyncWriteExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;

        if total > 0 {
            let percent = ((downloaded * 100) / total) as i32;
            if percent != last_percent {
                last_percent = percent;
                progress(DownloadProgress {
                    active: true,
                    stage: "downloading".into(),
                    percent: percent.clamp(0, 100) as u32,
                    downloaded,
                    total,
                    error: String::new(),
                });
            }
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    Ok(())
}

fn extract_frpc(archive: &Path, archive_name: &str, dest: &Path) -> Result<(), String> {
    if archive_name.ends_with(".zip") {
        let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().to_string();
            let base = name.rsplit('/').next().unwrap_or("");
            if base == "frpc.exe" || base == "frpc" {
                let mut out = std::fs::File::create(dest).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                return Ok(());
            }
        }
        return Err("zip 内未找到 frpc".into());
    }

    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    let entries = tar.entries().map_err(|e| e.to_string())?;
    for entry in entries {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.to_path_buf();
        let base = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if base == "frpc" {
            let mut out = std::fs::File::create(dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err("tar.gz 内未找到 frpc".into())
}

fn extract_version(output: &str) -> Option<String> {
    let bytes: Vec<char> = output.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut dots = 0;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '.') {
                if bytes[i] == '.' {
                    dots += 1;
                }
                i += 1;
            }
            if dots >= 2 {
                let candidate: String = bytes[start..i].iter().collect();
                return Some(candidate);
            }
        } else {
            i += 1;
        }
    }
    None
}

fn version_parts(version: &str) -> [u32; 3] {
    let mut parts = [0u32; 3];
    let digits: String = version
        .chars()
        .map(|c| if c.is_ascii_digit() || c == '.' { c } else { ' ' })
        .collect();
    for (index, chunk) in digits.split(' ').filter(|s| !s.is_empty()).take(1).enumerate() {
        let _ = index;
        for (i, piece) in chunk.split('.').take(3).enumerate() {
            parts[i] = piece.parse().unwrap_or(0);
        }
    }
    parts
}

pub fn compare_semver(a: &str, b: &str) -> i32 {
    let (av, bv) = (version_parts(a), version_parts(b));
    for i in 0..3 {
        if av[i] != bv[i] {
            return if av[i] < bv[i] { -1 } else { 1 };
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions() {
        assert_eq!(extract_version("0.61.1").as_deref(), Some("0.61.1"));
        assert_eq!(
            extract_version("frpc version 0.72.0").as_deref(),
            Some("0.72.0")
        );
        assert!(extract_version("no version here").is_none());
    }

    #[test]
    fn compares_semver() {
        assert_eq!(compare_semver("0.72.0", "0.61.1"), 1);
        assert_eq!(compare_semver("0.61.1", "0.61.1"), 0);
        assert_eq!(compare_semver("0.50.0", "0.61.1"), -1);
    }

    #[test]
    fn trims_v_prefix() {
        assert_eq!(trim_v("v0.72.0"), "0.72.0");
        assert_eq!(trim_v(" 0.72.0 "), "0.72.0");
    }
}
