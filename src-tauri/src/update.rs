//! Downloads and verifies official frpc releases before replacing the installed binary.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::types::{
    AppUpdateProgress, DownloadProgress, RuntimeInfo, FRPC_SOURCE_GHFAST, FRPC_SOURCE_GHPROXY,
    FRPC_SOURCE_GITHUB,
};

const REPO_API: &str = "https://api.github.com/repos/fatedier/frp/releases/latest";
const RELEASES_API: &str = "https://api.github.com/repos/fatedier/frp/releases?per_page=15";
const APP_RELEASE_API: &str = "https://api.github.com/repos/paeardog/YuanYuanFRP/releases/latest";
const APP_RELEASE_DOWNLOADS: &str = "https://github.com/paeardog/YuanYuanFRP/releases/download";
pub const APP_RELEASES_PAGE: &str = "https://github.com/paeardog/YuanYuanFRP/releases";
const RELEASE_DOWNLOADS: &str = "https://github.com/fatedier/frp/releases/download";
const CHECKSUM_FILE: &str = "frp_sha256_checksums.txt";
const GHPROXY_PREFIXES: [&str; 2] = ["https://gh-proxy.com/", "https://ghproxy.net/"];
const GHFAST_PREFIXES: [&str; 1] = ["https://ghfast.top/"];

/// Mirror prefixes tried in order for a download source; GitHub is always the final fallback.
fn mirror_prefixes(source: &str) -> &'static [&'static str] {
    match source {
        FRPC_SOURCE_GHFAST => &GHFAST_PREFIXES,
        FRPC_SOURCE_GHPROXY => &GHPROXY_PREFIXES,
        _ => &[],
    }
}
const METADATA_TIMEOUT: Duration = Duration::from_secs(15);
const LIST_TIMEOUT: Duration = Duration::from_secs(45);
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CHECKSUM_BYTES: usize = 64 * 1024;

pub struct Updater {
    dir: PathBuf,
    source: String,
    latest: String,
}

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppReleaseCheck {
    latest_version: Option<String>,
    update_available: bool,
}

pub struct AppUpdatePackage {
    pub dir: PathBuf,
    pub installer: PathBuf,
}

pub async fn check_app_release(current_version: &str) -> Result<AppReleaseCheck, String> {
    let release = fetch_app_release(&http_client()?).await?;
    app_release_check(current_version, release.as_ref().map(|release| release.version()))
}

async fn fetch_app_release(client: &reqwest::Client) -> Result<Option<Release>, String> {
    let response = client
        .get(APP_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .timeout(METADATA_TIMEOUT)
        .send()
        .await
        .map_err(request_error)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        // GitHub returns 404 when the public repository has no stable release.
        return Ok(None);
    }
    let release: Release = response
        .error_for_status()
        .map_err(request_error)?
        .json()
        .await
        .map_err(request_error)?;
    Ok(Some(release))
}

fn app_release_check(
    current_version: &str,
    latest_version: Option<&str>,
) -> Result<AppReleaseCheck, String> {
    let update_available = if let Some(latest) = latest_version {
        let latest = version_parts(latest).ok_or("GitHub 发行标签没有有效的版本号")?;
        let current = version_parts(current_version).ok_or("当前应用版本号无效")?;
        latest > current
    } else {
        false
    };
    Ok(AppReleaseCheck {
        latest_version: latest_version.map(str::to_owned),
        update_available,
    })
}

pub fn cleanup_app_updates(temp_root: &Path) {
    let Ok(entries) = std::fs::read_dir(temp_root) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with("app-update-") {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn app_installer_name(version: &str) -> String {
    format!("YuanYuanFRP-Setup-{version}.exe")
}

fn app_asset_digest(asset: &Asset) -> Result<[u8; 32], String> {
    asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .and_then(parse_digest)
        .ok_or_else(|| format!("{} 缺少有效的 SHA-256 校验信息", asset.name))
}

pub async fn download_app_update<F>(
    current_version: &str,
    temp_root: &Path,
    progress: F,
) -> Result<AppUpdatePackage, String>
where
    F: Fn(AppUpdateProgress) + Send + Sync,
{
    let release = fetch_app_release(&http_client()?)
        .await?
        .ok_or_else(|| "GitHub 上还没有正式发行版".to_string())?;
    let version = release.version();
    let latest = version_parts(version).ok_or("GitHub 发行标签没有有效的版本号")?;
    let current = version_parts(current_version).ok_or("当前应用版本号无效")?;
    if latest <= current {
        return Err("当前已是最新版本，无需下载".into());
    }

    let name = app_installer_name(version);
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == name && asset.size > 0)
        .ok_or_else(|| format!("最新发行版未找到 Windows 安装包：{name}"))?;
    let expected = app_asset_digest(asset)?;
    let dir = temp_root.join(format!("app-update-{}", crate::id::new_id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建应用更新目录失败：{e}"))?;
    let installer = dir.join(&name);
    let client = http_client()?;
    progress(AppUpdateProgress {
        stage: "downloading".into(),
        total: asset.size,
        ..Default::default()
    });
    let result = download_verified(
        &client,
        &release.app_download_url(&asset.name),
        &installer,
        asset.size,
        &expected,
        &|update| {
            progress(AppUpdateProgress {
                stage: update.stage,
                percent: update.percent,
                downloaded: update.downloaded,
                total: update.total,
                error: update.error,
            });
        },
    )
    .await;
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(error);
    }
    Ok(AppUpdatePackage { dir, installer })
}

struct StagingDirectory(PathBuf);

impl StagingDirectory {
    fn new(parent: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(parent)?;
        let path = parent.join(format!(".yuanyuanfrp-update-{}", crate::id::new_id()));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for StagingDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn frpc_file_name() -> &'static str {
    if cfg!(windows) {
        "frpc.exe"
    } else {
        "frpc"
    }
}

/// frpc always lives in the per-user data directory, independent of where the
/// app itself is installed, so upgrades and re-installs keep one copy.
fn managed_binary_dir(store_dir: &Path) -> PathBuf {
    let dir = store_dir.join("bin");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Keep the legacy copy in place, and promote a complete copy on the same filesystem.
/// Older builds kept frpc in `<安装目录>\frpc` and then `<安装目录>\bin`.
fn migrate_legacy_binary(app_dir: &Path, new_dir: &Path) {
    let target = new_dir.join(frpc_file_name());
    if target.exists() {
        return;
    }
    for legacy_dir in [app_dir.join("bin"), app_dir.join("frpc")] {
        let legacy = legacy_dir.join(frpc_file_name());
        if !is_executable_file(&legacy) {
            continue;
        }
        let Ok(stage) = StagingDirectory::new(new_dir) else {
            return;
        };
        let staged = stage.0.join(frpc_file_name());
        if std::fs::copy(&legacy, &staged).is_ok() && std::fs::rename(&staged, &target).is_ok() {
            return;
        }
    }
}

fn archive_name(version: &str) -> Result<String, String> {
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "darwin",
        "linux" => "linux",
        other => return Err(format!("不支持的 frpc 操作系统：{other}")),
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "386",
        other => return Err(format!("不支持的 frpc 架构：{other}")),
    };
    let suffix = if cfg!(windows) { ".zip" } else { ".tar.gz" };
    Ok(format!("frp_{version}_{os}_{arch}{suffix}"))
}

impl Updater {
    pub fn new(app_dir: &Path, store_dir: &Path) -> Self {
        // Some security suites silently block executables in a directory named "frpc".
        let dir = managed_binary_dir(store_dir);
        migrate_legacy_binary(app_dir, &dir);
        Self {
            dir,
            source: FRPC_SOURCE_GHPROXY.into(),
            latest: String::new(),
        }
    }

    pub fn set_source(&mut self, source: &str) {
        self.source = match source {
            FRPC_SOURCE_GITHUB => FRPC_SOURCE_GITHUB.into(),
            FRPC_SOURCE_GHFAST => FRPC_SOURCE_GHFAST.into(),
            _ => FRPC_SOURCE_GHPROXY.into(),
        };
    }

    pub fn binary_path(&self) -> PathBuf {
        self.dir.join(frpc_file_name())
    }

    pub async fn verify_binary(&self) -> Result<String, String> {
        probe_version(&self.binary_path()).await
    }

    pub async fn installed_info(&self) -> RuntimeInfo {
        let version = self.verify_binary().await.unwrap_or_default();
        self.info_for_version(&version)
    }

    pub fn info_for_version(&self, version: &str) -> RuntimeInfo {
        let update_available = matches!(
            (version_parts(&self.latest), version_parts(version)),
            (Some(latest), Some(installed)) if latest > installed
        );
        RuntimeInfo {
            probed: true,
            path: self.binary_path().to_string_lossy().into_owned(),
            installed: !version.is_empty(),
            version: version.into(),
            latest_version: self.latest.clone(),
            update_available,
            ..Default::default()
        }
    }

    pub async fn latest_version() -> Result<String, String> {
        let client = http_client()?;
        Ok(fetch_release(&client).await?.version().into())
    }

    pub fn set_latest_version(&mut self, latest: String) {
        self.latest = latest;
    }

    /// Every attempt emits a terminal event, including metadata and staging failures.
    pub async fn install_latest<F>(&mut self, progress: F) -> Result<(), String>
    where
        F: Fn(DownloadProgress) + Send + Sync,
    {
        progress(active_progress("downloading", 0, 0));
        let result = self.install_inner(None, &progress).await;
        progress(terminal_progress(&result));
        result
    }

    /// Same guarantees as [`Self::install_latest`], for a user-pinned release.
    pub async fn install_version<F>(&mut self, version: &str, progress: F) -> Result<(), String>
    where
        F: Fn(DownloadProgress) + Send + Sync,
    {
        progress(active_progress("downloading", 0, 0));
        let result = self.install_inner(Some(version), &progress).await;
        progress(terminal_progress(&result));
        result
    }

    async fn install_inner(
        &mut self,
        version: Option<&str>,
        progress: &impl Fn(DownloadProgress),
    ) -> Result<(), String> {
        let client = http_client()?;
        let release = match version {
            Some(version) => fetch_releases(&client)
                .await?
                .into_iter()
                .find(|release| release.version() == version)
                .ok_or_else(|| format!("未找到 frpc 官方版本：{version}"))?,
            None => fetch_release(&client).await?,
        };
        self.latest = release.version().into();
        let name = archive_name(release.version())?;
        let asset = release
            .assets
            .iter()
            .find(|asset| asset.name == name && asset.size > 0)
            .ok_or_else(|| format!("未找到适用的 frpc 发行包：{name}"))?;
        let expected = release.expected_digest(&client, asset).await?;

        let stage =
            StagingDirectory::new(&self.dir).map_err(|e| format!("创建 frpc 更新目录失败：{e}"))?;
        let archive = stage.0.join("frp.archive");
        let original_url = release.download_url(&asset.name);
        self.download_with_fallback(
            &client,
            &original_url,
            &archive,
            asset.size,
            &expected,
            progress,
        )
        .await?;

        progress(active_progress("extracting", asset.size, asset.size));
        let staged_binary = stage.0.join(frpc_file_name());
        extract_frpc(&archive, &asset.name, &staged_binary)
            .map_err(|e| format!("解压 frpc 失败：{e}"))?;
        promote_binary(&staged_binary, &self.binary_path(), release.version()).await
    }

    /// Try each mirror in order, then GitHub. Invalid archives follow the same
    /// fallback path as failed requests.
    async fn download_with_fallback(
        &self,
        client: &reqwest::Client,
        original: &str,
        dest: &Path,
        size: u64,
        expected_digest: &[u8; 32],
        progress: &impl Fn(DownloadProgress),
    ) -> Result<(), String> {
        let mut sources: Vec<(&str, String)> = mirror_prefixes(&self.source)
            .iter()
            .map(|prefix| (*prefix, format!("{prefix}{original}")))
            .collect();
        sources.push(("GitHub", original.to_string()));

        let mut errors = Vec::new();
        for (source, url) in sources {
            progress(active_progress("downloading", 0, size));
            match download_verified(client, &url, dest, size, expected_digest, progress).await {
                Ok(()) => return Ok(()),
                Err(error) => errors.push(format!("{source}：{error}")),
            }
        }
        Err(format!("下载 frpc 失败（{}）", errors.join("；")))
    }
}

impl Release {
    fn version(&self) -> &str {
        self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name)
    }

    fn download_url(&self, name: &str) -> String {
        format!("{RELEASE_DOWNLOADS}/{}/{name}", self.tag_name)
    }

    fn app_download_url(&self, name: &str) -> String {
        format!("{APP_RELEASE_DOWNLOADS}/{}/{name}", self.tag_name)
    }

    async fn expected_digest(
        &self,
        client: &reqwest::Client,
        asset: &Asset,
    ) -> Result<[u8; 32], String> {
        if let Some(digest) = &asset.digest {
            return digest
                .strip_prefix("sha256:")
                .and_then(parse_digest)
                .ok_or_else(|| "GitHub 发行包的 SHA-256 格式不正确".into());
        }
        if !self.assets.iter().any(|entry| entry.name == CHECKSUM_FILE) {
            return Err("官方发行包缺少 SHA-256 校验信息".into());
        }
        let response = client
            .get(self.download_url(CHECKSUM_FILE))
            .timeout(METADATA_TIMEOUT)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| format!("下载官方 SHA-256 校验文件失败：{}", request_error(e)))?;

        let mut stream = response.bytes_stream();
        let mut body = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk
                .map_err(|e| format!("读取官方 SHA-256 校验文件失败：{}", request_error(e)))?;
            if chunk.len() > MAX_CHECKSUM_BYTES - body.len() {
                return Err("官方 SHA-256 校验文件超过大小限制".into());
            }
            body.extend_from_slice(&chunk);
        }
        let body =
            std::str::from_utf8(&body).map_err(|_| "官方 SHA-256 校验文件编码无效".to_string())?;
        checksum_for_asset(body, &asset.name)
    }
}

async fn fetch_release(client: &reqwest::Client) -> Result<Release, String> {
    let response = client
        .get(REPO_API)
        .header("Accept", "application/vnd.github+json")
        .timeout(METADATA_TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("检查 frpc 官方版本失败：{}", request_error(e)))?;
    let release: Release = response
        .json()
        .await
        .map_err(|e| format!("解析 frpc 发行信息失败：{}", request_error(e)))?;
    if version_parts(release.version()).is_none() {
        return Err("frpc 官方发行标签没有有效的版本号".into());
    }
    Ok(release)
}

async fn fetch_releases(client: &reqwest::Client) -> Result<Vec<Release>, String> {
    let response = client
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .timeout(LIST_TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("检查 frpc 官方版本列表失败：{}", request_error(e)))?;
    let releases: Vec<Release> = response
        .json()
        .await
        .map_err(|e| format!("解析 frpc 发行列表失败：{}", request_error(e)))?;
    let releases = releases
        .into_iter()
        .filter(|release| version_parts(release.version()).is_some())
        .collect::<Vec<_>>();
    if releases.is_empty() {
        return Err("frpc 官方发行列表为空".into());
    }
    Ok(releases)
}

pub async fn list_versions() -> Result<Vec<String>, String> {
    let client = http_client()?;
    Ok(fetch_releases(&client)
        .await?
        .into_iter()
        .map(|release| release.version().into())
        .collect())
}

fn terminal_progress(result: &Result<(), String>) -> DownloadProgress {
    match result {
        Ok(()) => DownloadProgress {
            stage: "done".into(),
            percent: 100,
            ..Default::default()
        },
        Err(error) => DownloadProgress {
            stage: "error".into(),
            error: error.clone(),
            ..Default::default()
        },
    }
}

fn http_client() -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .user_agent("YuanYuanFRP")
        .https_only(true)
        .timeout(Duration::from_secs(300))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(20));
    // A managed HTTPS proxy may use a CA supplied by the machine's operator.
    if let Some(path) = std::env::var_os("SSL_CERT_FILE").filter(|path| !path.is_empty()) {
        let pem = std::fs::read(path).map_err(|e| format!("读取 SSL_CERT_FILE 失败：{e}"))?;
        let certificates = reqwest::Certificate::from_pem_bundle(&pem)
            .map_err(|_| "SSL_CERT_FILE 不是有效的 PEM 证书文件".to_string())?;
        if certificates.is_empty() {
            return Err("SSL_CERT_FILE 未包含证书".into());
        }
        for certificate in certificates {
            builder = builder.add_root_certificate(certificate);
        }
    }
    builder.build().map_err(request_error)
}

fn request_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        return "请求超时".into();
    }
    if error.is_connect() {
        return "无法建立 HTTPS 连接，请检查网络和受信任的证书".into();
    }
    error.without_url().to_string()
}

fn parse_digest(value: &str) -> Option<[u8; 32]> {
    let mut digest = [0; 32];
    hex::decode_to_slice(value, &mut digest).ok()?;
    Some(digest)
}

fn checksum_for_asset(body: &str, asset_name: &str) -> Result<[u8; 32], String> {
    let mut records = body.lines().filter_map(|line| {
        let (digest, filename) = line.trim_start().split_once(char::is_whitespace)?;
        let filename = filename.trim();
        let filename = filename.strip_prefix('*').unwrap_or(filename);
        (filename == asset_name).then_some(digest)
    });
    let digest = records.next().and_then(parse_digest);
    match digest {
        Some(digest) if records.next().is_none() => Ok(digest),
        _ => Err(format!(
            "官方 SHA-256 校验文件缺少 {asset_name} 的唯一有效记录"
        )),
    }
}

fn active_progress(stage: &str, downloaded: u64, total: u64) -> DownloadProgress {
    let percent = u128::from(downloaded) * 100 / u128::from(total.max(1));
    DownloadProgress {
        active: true,
        stage: stage.into(),
        percent: percent.min(100) as u32,
        downloaded,
        total,
        ..Default::default()
    }
}

async fn download_verified(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    size: u64,
    expected_digest: &[u8; 32],
    progress: &impl Fn(DownloadProgress),
) -> Result<(), String> {
    let response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(request_error)?;
    if let Some(length) = response.content_length() {
        if length != size {
            return Err(format!(
                "发行包大小不匹配（收到 {length} 字节，预期 {size} 字节）"
            ));
        }
    }

    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut stream = response.bytes_stream();
    let mut downloaded = 0;
    let mut last_percent = 0;
    let mut hash = Sha256::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(request_error)?;
        if chunk.len() as u64 > size - downloaded {
            return Err(format!("发行包超过预期大小（{size} 字节）"));
        }
        downloaded += chunk.len() as u64;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        hash.update(&chunk);

        let update = active_progress("downloading", downloaded, size);
        if update.percent != last_percent {
            last_percent = update.percent;
            progress(update);
        }
    }
    if downloaded != size {
        return Err(format!(
            "发行包下载不完整（收到 {downloaded} 字节，预期 {size} 字节）"
        ));
    }
    file.flush().await.map_err(|e| e.to_string())?;

    progress(active_progress("verifying", downloaded, size));
    let actual: [u8; 32] = hash.finalize().into();
    if actual != *expected_digest {
        return Err("SHA-256 不匹配".into());
    }
    Ok(())
}

fn extract_frpc(archive: &Path, archive_name: &str, dest: &Path) -> io::Result<()> {
    let file = std::fs::File::open(archive)?;
    if let Some(stem) = archive_name.strip_suffix(".zip") {
        let expected = format!("{stem}/frpc.exe");
        let mut zip = zip::ZipArchive::new(file)?;
        let mut entry = zip.by_name(&expected)?;
        if entry.is_file() {
            return write_binary(&mut entry, dest);
        }
    } else if let Some(stem) = archive_name.strip_suffix(".tar.gz") {
        let expected = Path::new(stem).join("frpc");
        let decoder = flate2::read::GzDecoder::new(file);
        let mut tar = tar::Archive::new(decoder);
        for entry in tar.entries()? {
            let mut entry = entry?;
            if entry.header().entry_type().is_file() && entry.path()?.as_ref() == expected {
                return write_binary(&mut entry, dest);
            }
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "发行包内未找到 frpc 可执行文件",
    ))
}

fn write_binary(entry: &mut impl Read, dest: &Path) -> io::Result<()> {
    let mut out = std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(dest)?;
    if io::copy(entry, &mut out)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frpc 可执行文件为空",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        out.set_permissions(std::fs::Permissions::from_mode(0o755))?;
    }
    out.sync_all()
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() == 0 {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

async fn promote_binary(staged: &Path, dest: &Path, expected_version: &str) -> Result<(), String> {
    let actual = probe_version(staged).await?;
    if actual != expected_version {
        return Err(format!(
            "frpc 自检版本不符（检测到 {actual}，预期 {expected_version}）"
        ));
    }
    std::fs::rename(staged, dest)
        .map_err(|e| format!("替换 frpc 失败，请先停止运行并检查安装目录权限：{e}"))
}

async fn probe_version(path: &Path) -> Result<String, String> {
    if !is_executable_file(path) {
        return Err("frpc 不存在或不可执行，请重新安装".into());
    }
    let mut command = tokio::process::Command::new(path);
    command.arg("-v").kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let output = tokio::time::timeout(PROBE_TIMEOUT, command.output())
        .await
        .map_err(|_| "frpc 版本自检超时".to_string())?
        .map_err(|e| format!("frpc 无法执行：{e}"))?;
    if !output.status.success() {
        return Err(format!("frpc 版本自检失败（{}）", output.status));
    }
    let version = [&output.stdout, &output.stderr]
        .into_iter()
        .find_map(|bytes| extract_version(&String::from_utf8_lossy(bytes)).map(str::to_owned));
    version.ok_or_else(|| "frpc 自检未返回有效版本，请检查安装是否完整或是否被安全软件拦截".into())
}

fn extract_version(output: &str) -> Option<&str> {
    let text = output.trim();
    let version = text.strip_prefix("frpc version ").unwrap_or(text);
    let version = version.strip_prefix('v').unwrap_or(version);
    version_parts(version).map(|_| version)
}

fn version_parts(input: &str) -> Option<[u32; 3]> {
    let mut fields = input.split('.');
    let mut parts = [0; 3];
    for part in &mut parts {
        let field = fields.next()?;
        if !field.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *part = field.parse().ok()?;
    }
    fields.next().is_none().then_some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_sources_map_to_their_mirror_prefixes() {
        assert_eq!(mirror_prefixes(FRPC_SOURCE_GHFAST), ["https://ghfast.top/"]);
        assert_eq!(
            mirror_prefixes(FRPC_SOURCE_GHPROXY),
            ["https://gh-proxy.com/", "https://ghproxy.net/"]
        );
        assert!(mirror_prefixes(FRPC_SOURCE_GITHUB).is_empty());
    }

    #[test]
    fn migration_prefers_the_newer_layout_and_preserves_existing_installations() {
        let temp = StagingDirectory::new(&std::env::temp_dir()).unwrap();
        let app_dir = temp.0.join("app");
        let data_dir = temp.0.join("data");
        let new_dir = managed_binary_dir(&data_dir);
        for (directory, mut content) in [("frpc", b"old".as_slice()), ("bin", b"new".as_slice())] {
            let dir = app_dir.join(directory);
            std::fs::create_dir_all(&dir).unwrap();
            write_binary(&mut content, &dir.join(frpc_file_name())).unwrap();
        }
        let target = new_dir.join(frpc_file_name());
        migrate_legacy_binary(&app_dir, &new_dir);
        assert_eq!(std::fs::read(&target).unwrap(), b"new");

        std::fs::remove_file(app_dir.join("bin").join(frpc_file_name())).unwrap();
        migrate_legacy_binary(&app_dir, &new_dir);
        assert_eq!(std::fs::read(&target).unwrap(), b"new");

        std::fs::remove_file(&target).unwrap();
        migrate_legacy_binary(&app_dir, &new_dir);
        assert_eq!(std::fs::read(&target).unwrap(), b"old");
    }

    #[test]
    fn compares_app_releases_and_distinguishes_an_empty_release_list() {
        let absent = app_release_check("0.1.0", None).unwrap();
        assert!(absent.latest_version.is_none());
        assert!(!absent.update_available);

        for (tag, expected) in [("v0.1.0", false), ("v0.0.9", false), ("v0.10.0", true)] {
            let release = Release {
                tag_name: tag.into(),
                assets: Vec::new(),
            };
            let listed = app_release_check("0.1.0", Some(release.version())).unwrap();
            assert_eq!(listed.latest_version.as_deref(), Some(release.version()));
            assert_eq!(listed.update_available, expected);
        }
        assert!(app_release_check("0.1.0", Some("invalid")).is_err());
    }

    #[test]
    fn app_installer_assets_require_the_exact_name_and_sha256() {
        let digest = "daf719b32ca2778770bb92955e231a07414d754378b9af328aa2642862479804";
        let asset = Asset {
            name: app_installer_name("2.1.0"),
            size: 123,
            digest: Some(format!("sha256:{digest}")),
        };
        assert_eq!(app_installer_name("2.1.0"), "YuanYuanFRP-Setup-2.1.0.exe");
        assert_eq!(app_asset_digest(&asset).unwrap(), parse_digest(digest).unwrap());
        let release = Release {
            tag_name: "v2.1.0".into(),
            assets: Vec::new(),
        };
        assert_eq!(
            release.app_download_url(&asset.name),
            "https://github.com/paeardog/YuanYuanFRP/releases/download/v2.1.0/YuanYuanFRP-Setup-2.1.0.exe"
        );
        assert_eq!(
            release.download_url("frpc.exe"),
            "https://github.com/fatedier/frp/releases/download/v2.1.0/frpc.exe"
        );
        assert!(app_asset_digest(&Asset {
            digest: None,
            ..asset
        })
        .is_err());
    }

    #[test]
    fn app_update_cleanup_only_removes_its_own_directories() {
        let root = StagingDirectory::new(&std::env::temp_dir()).unwrap();
        let stale = root.0.join("app-update-stale");
        let keep = root.0.join("keep");
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::create_dir_all(&keep).unwrap();
        cleanup_app_updates(&root.0);
        assert!(!stale.exists());
        assert!(keep.exists());
    }

    const DIGEST: &str = "daf719b32ca2778770bb92955e231a07414d754378b9af328aa2642862479804";

    #[test]
    fn parses_frpc_versions_without_accepting_failure_text() {
        assert_eq!(extract_version("0.61.1\n"), Some("0.61.1"));
        assert_eq!(extract_version("frpc version v0.72.0"), Some("0.72.0"));
        assert_eq!(extract_version("could not load 0.72.0"), None);
        assert_eq!(extract_version("0..72.0"), None);
        assert_eq!(extract_version("0.72.0.1"), None);
        assert!(version_parts("0.100.0") > version_parts("0.72.0"));
    }

    #[test]
    fn official_checksum_requires_exact_asset_and_one_valid_digest() {
        let asset = "frp_0.72.0_linux_amd64.tar.gz";
        let record = format!("{DIGEST}  {asset}");
        let extra = format!("{DIGEST}  prefix-{asset}");
        assert_eq!(
            checksum_for_asset(&format!("{extra}\n{record}"), asset).unwrap(),
            parse_digest(DIGEST).unwrap()
        );
        assert!(checksum_for_asset(&extra, asset).is_err());
        assert!(checksum_for_asset(&format!("{record}\n{record}"), asset).is_err());
        assert!(checksum_for_asset(&format!("truncated {asset}"), asset).is_err());
    }

    #[test]
    fn windows_archive_extracts_only_the_release_executable() {
        use std::io::Write;

        let stage = StagingDirectory::new(&std::env::temp_dir()).unwrap();
        let archive = stage.0.join("frp.archive");
        let binary = stage.0.join("frpc.exe");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("elsewhere/frpc.exe", options).unwrap();
        zip.write_all(b"unrelated").unwrap();
        zip.start_file("frp_0.72.0_windows_amd64/frpc.exe", options)
            .unwrap();
        zip.write_all(b"expected").unwrap();
        zip.finish().unwrap();

        extract_frpc(&archive, "frp_0.72.0_windows_amd64.zip", &binary).unwrap();
        assert_eq!(std::fs::read(&binary).unwrap(), b"expected");
    }

    #[tokio::test]
    async fn staged_download_rejects_same_size_wrong_hash_and_accepts_valid_retry() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/frp.archive", server.local_addr().unwrap());
        let content = b"verified";
        let digest: [u8; 32] = Sha256::digest(content).into();
        let thread = std::thread::spawn(move || {
            for body in [b"modified", content] {
                let (mut connection, _) = server.accept().unwrap();
                let mut request = BufReader::new(&mut connection);
                let mut line = String::new();
                loop {
                    line.clear();
                    let read = request.read_line(&mut line).unwrap();
                    if read == 0 || line == "\r\n" {
                        break;
                    }
                }
                write!(
                    connection,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                connection.write_all(body).unwrap();
            }
        });
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let stage = StagingDirectory::new(&std::env::temp_dir()).unwrap();
        let archive = stage.0.join("frp.archive");
        let result = download_verified(&client, &url, &archive, 8, &digest, &|_| {}).await;
        assert_eq!(result, Err("SHA-256 不匹配".into()));
        download_verified(&client, &url, &archive, 8, &digest, &|_| {})
            .await
            .unwrap();
        assert_eq!(std::fs::read(&archive).unwrap(), content);
        thread.join().unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn failed_self_test_keeps_existing_binary_and_success_replaces_it() {
        let stage = StagingDirectory::new(&std::env::temp_dir()).unwrap();
        let installed = stage.0.join("installed");
        let candidate = stage.0.join("candidate");
        let original = b"#!/bin/sh\necho 0.61.1\n";
        write_binary(&mut original.as_slice(), &installed).unwrap();

        for script in [
            "#!/bin/sh\necho 0.72.0\nexit 1\n",
            "#!/bin/sh\necho 'something failed at 0.72.0'\n",
            "#!/bin/sh\necho 0.71.0\n",
        ] {
            write_binary(&mut script.as_bytes(), &candidate).unwrap();
            assert!(promote_binary(&candidate, &installed, "0.72.0")
                .await
                .is_err());
            assert_eq!(std::fs::read(&installed).unwrap(), original);
            std::fs::remove_file(&candidate).unwrap();
        }

        let replacement = b"#!/bin/sh\necho 0.72.0\n";
        write_binary(&mut replacement.as_slice(), &candidate).unwrap();
        promote_binary(&candidate, &installed, "0.72.0")
            .await
            .unwrap();
        assert!(is_executable_file(&installed));
        assert_eq!(std::fs::read(&installed).unwrap(), replacement);
        assert!(!candidate.exists());
    }
}
