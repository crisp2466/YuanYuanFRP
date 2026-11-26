// Package update manages downloading and replacing the bundled frpc binary.
package update

import (
	"archive/tar"
	"archive/zip"
	"compress/gzip"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strconv"
	"strings"
	"sync"

	"yuanyuanfrp/internal/core"
)

const repoAPI = "https://api.github.com/repos/fatedier/frp/releases/latest"

// ghproxy prefixes rewrite a GitHub asset URL to a China-friendly mirror.
// Ordered by preference; the manager tries each in turn on failure.
var ghproxyPrefixes = []string{
	"https://gh-proxy.com/",
	"https://ghproxy.net/",
}

// ProgressFunc receives download progress updates.
type ProgressFunc func(core.DownloadProgress)

// Manager knows where frpc lives and how to fetch/verify releases.
type Manager struct {
	dir      string
	mu       sync.Mutex
	latest   string
	source   string
	progress ProgressFunc
}

// NewManager points at dir/frpc.
func NewManager(dir string) *Manager {
	return &Manager{dir: filepath.Join(dir, "frpc"), source: core.FrpcSourceGhproxy}
}

// SetSource switches the download mirror. Empty defaults to ghproxy.
func (m *Manager) SetSource(source string) {
	m.mu.Lock()
	defer m.mu.Unlock()
	switch source {
	case core.FrpcSourceGithub:
		m.source = core.FrpcSourceGithub
	default:
		m.source = core.FrpcSourceGhproxy
	}
}

// Source returns the current mirror.
func (m *Manager) Source() string {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.source
}

// SetProgressCallback registers a callback invoked during download/install.
func (m *Manager) SetProgressCallback(fn ProgressFunc) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.progress = fn
}

func (m *Manager) emitProgress(p core.DownloadProgress) {
	m.mu.Lock()
	fn := m.progress
	m.mu.Unlock()
	if fn != nil {
		fn(p)
	}
}

// BinaryPath returns the managed frpc path.
func (m *Manager) BinaryPath() string {
	if runtime.GOOS == "windows" {
		return filepath.Join(m.dir, "frpc.exe")
	}
	return filepath.Join(m.dir, "frpc")
}

// EnsureInstalled returns the frpc path, installing latest when missing.
func (m *Manager) EnsureInstalled(ctx context.Context) (string, error) {
	path := m.BinaryPath()
	if info, err := m.CurrentInfo(ctx); err == nil && info.Installed {
		return path, nil
	}
	if err := m.InstallLatest(ctx); err != nil {
		return "", err
	}
	return path, nil
}

// CurrentInfo reports installed and latest versions.
func (m *Manager) CurrentInfo(ctx context.Context) (core.RuntimeInfo, error) {
	info := core.RuntimeInfo{Path: m.BinaryPath()}
	installed := false
	if data, err := os.ReadFile(m.BinaryPath()); err == nil && len(data) > 0 {
		installed = true
	}
	if installed {
		if version, err := m.runVersion(ctx); err == nil {
			info.Installed = true
			info.Version = version
		} else {
			info.Installed = true
		}
	}

	latest, err := m.fetchLatestVersion(ctx)
	if err == nil {
		info.LatestVersion = latest
		m.mu.Lock()
		m.latest = latest
		m.mu.Unlock()
	} else {
		m.mu.Lock()
		info.LatestVersion = m.latest
		m.mu.Unlock()
	}
	if info.Version != "" && info.LatestVersion != "" {
		info.UpdateAvailable = compareSemver(info.LatestVersion, info.Version) > 0
	}
	return info, nil
}

// Check is CurrentInfo without side effects beyond caching latest.
func (m *Manager) Check(ctx context.Context) (core.RuntimeInfo, error) {
	return m.CurrentInfo(ctx)
}

// InstallLatest downloads, verifies and replaces frpc.
func (m *Manager) InstallLatest(ctx context.Context) error {
	m.emitProgress(core.DownloadProgress{Active: true, Stage: "downloading", Percent: 0})

	release, err := fetchRelease(ctx)
	if err != nil {
		m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
		return err
	}
	version := trimV(release.TagName)
	asset := chooseAsset(release, version)
	if asset == nil {
		err := fmt.Errorf("未找到适合 %s/%s 的 frpc 发行包", runtime.GOOS, runtime.GOARCH)
		m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
		return err
	}

	tmp, err := os.MkdirTemp("", "yuanyuanfrp-update-*")
	if err != nil {
		m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
		return err
	}
	defer os.RemoveAll(tmp)

	archivePath := filepath.Join(tmp, asset.Name)
	if err := m.downloadWithFallback(ctx, asset.BrowserDownloadURL, archivePath); err != nil {
		m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
		return fmt.Errorf("下载 frpc 失败: %w", err)
	}

	m.emitProgress(core.DownloadProgress{Active: true, Stage: "verifying", Percent: 100})
	if checksumAsset := findAsset(release, "frp_sha256_checksums.txt"); checksumAsset != nil {
		if err := m.verifyChecksum(ctx, checksumAsset.BrowserDownloadURL, asset.Name, archivePath); err != nil {
			m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
			return err
		}
	}

	m.emitProgress(core.DownloadProgress{Active: true, Stage: "extracting", Percent: 100})
	extracted := filepath.Join(tmp, "frpc-bin")
	if err := extractFrpc(archivePath, asset.Name, extracted); err != nil {
		m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
		return fmt.Errorf("解压 frpc 失败: %w", err)
	}

	if err := os.MkdirAll(m.dir, 0o700); err != nil {
		m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
		return err
	}
	dest := m.BinaryPath()
	if _, err := os.Stat(dest); err == nil {
		if err := os.Remove(dest); err != nil {
			m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
			return fmt.Errorf("替换旧 frpc 失败，请先停止运行: %w", err)
		}
	}
	if err := os.Rename(extracted, dest); err != nil {
		m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
		return err
	}
	if runtime.GOOS != "windows" {
		if err := os.Chmod(dest, 0o755); err != nil {
			m.emitProgress(core.DownloadProgress{Active: false, Stage: "error", Error: err.Error()})
			return err
		}
	}
	m.emitProgress(core.DownloadProgress{Active: false, Stage: "done", Percent: 100})
	return nil
}

// mirrorURL rewrites a GitHub asset URL when the ghproxy mirror is active.
func (m *Manager) mirrorURL(url string) string {
	if m.Source() != core.FrpcSourceGhproxy {
		return url
	}
	// ghfast.top is the preferred mirror; gh-proxy.com is the fallback.
	if strings.HasPrefix(url, "https://github.com/") || strings.HasPrefix(url, "https://objects.githubusercontent.com/") {
		return ghproxyPrefixes[0] + url
	}
	return url
}

// downloadWithFallback tries the configured mirror list in order. When the
// ghproxy source is selected it attempts each prefix; otherwise it downloads
// from GitHub directly.
func (m *Manager) downloadWithFallback(ctx context.Context, originalURL, dest string) error {
	if m.Source() != core.FrpcSourceGhproxy {
		return m.download(ctx, originalURL, dest)
	}
	if !(strings.HasPrefix(originalURL, "https://github.com/") || strings.HasPrefix(originalURL, "https://objects.githubusercontent.com/")) {
		return m.download(ctx, originalURL, dest)
	}
	for _, prefix := range ghproxyPrefixes {
		url := prefix + originalURL
		if err := m.download(ctx, url, dest); err == nil {
			return nil
		}
		_ = os.Remove(dest)
	}
	// All mirrors failed; fall back to GitHub direct as a last resort.
	return m.download(ctx, originalURL, dest)
}

func (m *Manager) runVersion(ctx context.Context) (string, error) {
	cmd := execVersion(ctx, m.BinaryPath())
	out, err := cmd.Output()
	if err != nil {
		return "", err
	}
	return parseVersion(string(out)), nil
}

type ghAsset struct {
	Name               string `json:"name"`
	BrowserDownloadURL string `json:"browser_download_url"`
	Size               int    `json:"size"`
}

type ghRelease struct {
	TagName string    `json:"tag_name"`
	Assets  []ghAsset `json:"assets"`
}

func fetchRelease(ctx context.Context) (ghRelease, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, repoAPI, nil)
	if err != nil {
		return ghRelease{}, err
	}
	req.Header.Set("Accept", "application/vnd.github+json")
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return ghRelease{}, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		body, _ := io.ReadAll(io.LimitReader(resp.Body, 512))
		return ghRelease{}, fmt.Errorf("github api %d: %s", resp.StatusCode, strings.TrimSpace(string(body)))
	}
	var release ghRelease
	if err := json.NewDecoder(resp.Body).Decode(&release); err != nil {
		return ghRelease{}, err
	}
	if release.TagName == "" {
		return ghRelease{}, errors.New("未解析到发布版本")
	}
	return release, nil
}

func (m *Manager) fetchLatestVersion(ctx context.Context) (string, error) {
	release, err := fetchRelease(ctx)
	if err != nil {
		return "", err
	}
	return trimV(release.TagName), nil
}

func chooseAsset(release ghRelease, version string) *ghAsset {
	want := fmt.Sprintf("frp_%s_%s_%s", version, runtime.GOOS, runtime.GOARCH)
	suffix := ".zip"
	if runtime.GOOS != "windows" {
		suffix = ".tar.gz"
	}
	for i := range release.Assets {
		if release.Assets[i].Name == want+suffix {
			return &release.Assets[i]
		}
	}
	return nil
}

func findAsset(release ghRelease, name string) *ghAsset {
	for i := range release.Assets {
		if release.Assets[i].Name == name {
			return &release.Assets[i]
		}
	}
	return nil
}

func (m *Manager) download(ctx context.Context, url, dest string) error {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return err
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("下载返回 %d", resp.StatusCode)
	}
	f, err := os.Create(dest)
	if err != nil {
		return err
	}
	defer f.Close()

	total := resp.ContentLength
	var written int64
	buf := make([]byte, 64*1024)
	lastPct := -1
	for {
		n, readErr := resp.Body.Read(buf)
		if n > 0 {
			if _, err := f.Write(buf[:n]); err != nil {
				return err
			}
			written += int64(n)
			if total > 0 {
				pct := int(written * 100 / total)
				if pct != lastPct {
					lastPct = pct
					m.emitProgress(core.DownloadProgress{
						Active:     true,
						Stage:      "downloading",
						Percent:    pct,
						Downloaded: written,
						Total:      total,
					})
				}
			}
		}
		if readErr == io.EOF {
			break
		}
		if readErr != nil {
			return readErr
		}
	}
	return nil
}

func (m *Manager) verifyChecksum(ctx context.Context, checksumURL, assetName, archivePath string) error {
	url := m.mirrorURL(checksumURL)
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return err
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil // checksum unavailable; do not block install
	}
	data, err := io.ReadAll(resp.Body)
	if err != nil {
		return err
	}
	expected := ""
	for _, line := range strings.Split(string(data), "\n") {
		fields := strings.Fields(line)
		if len(fields) >= 2 && strings.HasSuffix(fields[1], assetName) {
			expected = fields[0]
			break
		}
	}
	if expected == "" {
		return nil
	}
	f, err := os.Open(archivePath)
	if err != nil {
		return err
	}
	defer f.Close()
	h := sha256.New()
	if _, err := io.Copy(h, f); err != nil {
		return err
	}
	actual := hex.EncodeToString(h.Sum(nil))
	if !strings.EqualFold(actual, expected) {
		return fmt.Errorf("校验和不匹配: 期望 %s 实际 %s", expected, actual)
	}
	return nil
}

func extractFrpc(archivePath, archiveName, dest string) error {
	if strings.HasSuffix(archiveName, ".zip") {
		zr, err := zip.OpenReader(archivePath)
		if err != nil {
			return err
		}
		defer zr.Close()
		for _, f := range zr.File {
			if filepath.Base(f.Name) == "frpc.exe" || filepath.Base(f.Name) == "frpc" {
				return copyZipFile(f, dest)
			}
		}
		return errors.New("zip 内未找到 frpc")
	}

	f, err := os.Open(archivePath)
	if err != nil {
		return err
	}
	defer f.Close()
	gz, err := gzip.NewReader(f)
	if err != nil {
		return err
	}
	defer gz.Close()
	tr := tar.NewReader(gz)
	for {
		hdr, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return err
		}
		if filepath.Base(hdr.Name) == "frpc" {
			return copyReader(tr, dest, 0o755)
		}
	}
	return errors.New("tar.gz 内未找到 frpc")
}

func copyZipFile(f *zip.File, dest string) error {
	rc, err := f.Open()
	if err != nil {
		return err
	}
	defer rc.Close()
	return copyReader(rc, dest, 0o755)
}

func copyReader(r io.Reader, dest string, mode os.FileMode) error {
	out, err := os.OpenFile(dest, os.O_WRONLY|os.O_CREATE|os.O_TRUNC, mode)
	if err != nil {
		return err
	}
	defer out.Close()
	_, err = io.Copy(out, r)
	return err
}

func trimV(s string) string {
	return strings.TrimPrefix(strings.TrimSpace(s), "v")
}

var versionRe = regexp.MustCompile(`(\d+)\.(\d+)\.(\d+)`)

func parseVersion(out string) string {
	if m := versionRe.FindString(out); m != "" {
		return m
	}
	return strings.TrimSpace(out)
}

func compareSemver(a, b string) int {
	av := versionParts(a)
	bv := versionParts(b)
	for i := 0; i < 3; i++ {
		if av[i] != bv[i] {
			if av[i] < bv[i] {
				return -1
			}
			return 1
		}
	}
	return 0
}

func versionParts(s string) [3]int {
	var parts [3]int
	m := versionRe.FindStringSubmatch(s)
	if m == nil {
		return parts
	}
	for i := 0; i < 3; i++ {
		parts[i], _ = strconv.Atoi(m[i+1])
	}
	return parts
}

func execVersion(ctx context.Context, path string) *exec.Cmd {
	return exec.CommandContext(ctx, path, "-v")
}
