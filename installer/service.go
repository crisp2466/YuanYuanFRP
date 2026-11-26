//go:build windows

package main

import (
	"bytes"
	"compress/gzip"
	"encoding/binary"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/wailsapp/wails/v3/pkg/application"
	"golang.org/x/sys/windows/registry"

	"yuanyuanfrp/internal/winshell"
)

const (
	appName     = "YuanYuanFRP"
	appExeName  = "yuanyuanfrp.exe"
	uninstallID = `Software\Microsoft\Windows\CurrentVersion\Uninstall\` + appName
	publisher   = "YuanYuanFRP"
)

// step status values shared with the frontend.
const (
	statusPending = "pending"
	statusRunning = "running"
	statusDone    = "done"
	statusWarn    = "warn"
	statusSkipped = "skip"
	statusError   = "error"
)

// SetupInfo describes the environment shown on the welcome screen.
type SetupInfo struct {
	AppName          string `json:"appName"`
	Version          string `json:"version"`
	DefaultDir       string `json:"defaultDir"`
	Installed        bool   `json:"installed"`
	InstalledVersion string `json:"installedVersion"`
	InstallLocation  string `json:"installLocation"`
	DataDir          string `json:"dataDir"`
	PayloadBytes     int64  `json:"payloadBytes"`
	CompressedBytes  int64  `json:"compressedBytes"`
}

// InstallOptions is the payload sent by the frontend.
type InstallOptions struct {
	Dir               string `json:"dir"`
	DesktopShortcut   bool   `json:"desktopShortcut"`
	StartMenu         bool   `json:"startMenu"`
	DefenderExclusion bool   `json:"defenderExclusion"`
	LaunchAfter       bool   `json:"launchAfter"`
}

// Step is one row in the progress list.
type Step struct {
	Key    string `json:"key"`
	Label  string `json:"label"`
	Status string `json:"status"`
	Detail string `json:"detail"`
}

// Progress is polled by the frontend while installing.
type Progress struct {
	Percent   int      `json:"percent"`
	Steps     []Step   `json:"steps"`
	Done      bool     `json:"done"`
	Failed    bool     `json:"failed"`
	Message   string   `json:"message"`
	Warnings  []string `json:"warnings"`
	InstallTo string   `json:"installTo"`
	ExePath   string   `json:"exePath"`
}

// Setup owns the installation state.
type Setup struct {
	app    *application.App
	window *application.WebviewWindow

	payload     []byte
	version     string
	payloadSize int64

	mu         sync.Mutex
	opts       InstallOptions
	progress   Progress
	installing bool

	browsing   bool
	browseDone bool
	browseDir  string
	browseErr  string
}

// NewSetup prepares the installer state.
func NewSetup(payload []byte, version string) *Setup {
	return &Setup{
		payload:     payload,
		version:     version,
		payloadSize: gzipISize(payload),
		progress: Progress{
			Steps: []Step{},
		},
	}
}

// Bind attaches the running application and window.
func (s *Setup) Bind(app *application.App, window *application.WebviewWindow) {
	s.app = app
	s.window = window
}

// Info returns the current environment for the welcome screen.
func (s *Setup) Info() SetupInfo {
	defaultDir := defaultInstallDir()
	installed, version, location := readInstalled()
	if location != "" {
		defaultDir = location
	}
	return SetupInfo{
		AppName:          appName,
		Version:          s.version,
		DefaultDir:       defaultDir,
		Installed:        installed,
		InstalledVersion: version,
		InstallLocation:  location,
		DataDir:          dataDir(),
		PayloadBytes:     s.payloadSize,
		CompressedBytes:  int64(len(s.payload)),
	}
}

// Start validates the request and begins installing in the background.
func (s *Setup) Start(opts InstallOptions) error {
	dir, err := validateInstallDir(opts.Dir)
	if err != nil {
		return err
	}
	opts.Dir = dir

	s.mu.Lock()
	if s.installing {
		s.mu.Unlock()
		return errors.New("安装正在进行中")
	}
	s.installing = true
	s.opts = opts
	s.progress = initialProgress(dir)
	s.mu.Unlock()

	go s.run()
	return nil
}

// Progress returns a copy of the current progress.
func (s *Setup) Progress() Progress {
	s.mu.Lock()
	defer s.mu.Unlock()
	result := s.progress
	result.Steps = append([]Step(nil), s.progress.Steps...)
	result.Warnings = append([]string(nil), s.progress.Warnings...)
	return result
}

// Installing reports whether an installation is in flight.
func (s *Setup) Installing() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.installing
}

// Browse starts the native folder picker without blocking the request that
// triggered it. The dialog must run after the HTTP response has been written,
// otherwise the WebView's request thread waits on the dialog and the picker
// never appears. Callers poll BrowseState for the result.
func (s *Setup) Browse(current string) error {
	s.mu.Lock()
	if s.browsing {
		s.mu.Unlock()
		return nil
	}
	s.browsing = true
	s.browseDone = false
	s.browseDir = ""
	s.browseErr = ""
	s.mu.Unlock()

	app := s.app
	go func() {
		var dir string
		var err error
		if app != nil {
			dialog := app.Dialog.OpenFile().
				SetTitle("选择安装位置").
				CanChooseFiles(false).
				CanChooseDirectories(true).
				CanCreateDirectories(true)
			if start := existingDir(current); start != "" {
				dialog = dialog.SetDirectory(start)
			}
			dir, err = dialog.PromptForSingleSelection()
		} else {
			err = errors.New("窗口尚未就绪")
		}
		s.mu.Lock()
		s.browsing = false
		s.browseDone = true
		s.browseDir = dir
		if err != nil {
			s.browseErr = err.Error()
		}
		s.mu.Unlock()
	}()
	return nil
}

// BrowseState reports the outcome of the most recent folder picker.
func (s *Setup) BrowseState() (dir string, done bool, browsing bool, errText string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.browseDir, s.browseDone, s.browsing, s.browseErr
}

// existingDir maps a possibly-not-yet-created target path to the closest
// directory that really exists. The native picker validates its start folder
// with GetFileAttributesEx and refuses to open when the folder is missing,
// which is the normal case here: the install target does not exist before the
// installer creates it.
func existingDir(path string) string {
	if path = strings.TrimSpace(path); path != "" {
		if abs, err := filepath.Abs(path); err == nil {
			path = abs
		}
		for candidate := filepath.Clean(path); ; candidate = filepath.Dir(candidate) {
			if info, err := os.Stat(candidate); err == nil && info.IsDir() {
				return candidate
			}
			parent := filepath.Dir(candidate)
			if parent == candidate {
				break
			}
		}
	}
	if home, err := os.UserHomeDir(); err == nil {
		if info, statErr := os.Stat(home); statErr == nil && info.IsDir() {
			return home
		}
	}
	return ""
}

// Launch starts the freshly installed application.
func (s *Setup) Launch() error {
	s.mu.Lock()
	dir := s.opts.Dir
	s.mu.Unlock()
	if dir == "" {
		return errors.New("尚未安装")
	}
	exe := filepath.Join(dir, appExeName)
	if _, err := os.Stat(exe); err != nil {
		return fmt.Errorf("找不到程序文件: %w", err)
	}
	cmd := exec.Command(exe)
	cmd.Dir = dir
	return cmd.Start()
}

// Close quits the installer.
func (s *Setup) Close() {
	if s.app != nil {
		s.app.Quit()
	}
}

func (s *Setup) run() {
	s.mu.Lock()
	opts := s.opts
	s.mu.Unlock()

	s.step(statusRunning, "prepare", "", 4)
	if err := ensureWritable(opts.Dir); err != nil {
		s.fail("prepare", fmt.Errorf("无法写入安装位置: %w", err))
		return
	}
	s.step(statusDone, "prepare", opts.Dir, 12)

	s.step(statusRunning, "files", "", 15)
	winshell.KillProcessByImage(appExeName)
	if err := s.writePayload(opts.Dir); err != nil {
		s.fail("files", err)
		return
	}
	s.step(statusDone, "files", formatBytes(s.payloadSize), 62)

	if opts.DesktopShortcut || opts.StartMenu {
		s.step(statusRunning, "shortcuts", "", 66)
		exe := filepath.Join(opts.Dir, appExeName)
		if err := winshell.CreateShortcuts(appName, exe, opts.Dir, opts.DesktopShortcut, opts.StartMenu); err != nil {
			s.step(statusWarn, "shortcuts", err.Error(), 76)
		} else {
			s.step(statusDone, "shortcuts", shortcutDetail(opts), 76)
		}
	} else {
		s.step(statusSkipped, "shortcuts", "未选择创建快捷方式", 76)
	}

	s.step(statusRunning, "registry", "", 80)
	if err := writeUninstallEntry(opts.Dir, s.payloadSize, s.version); err != nil {
		s.step(statusWarn, "registry", err.Error(), 88)
	} else {
		s.step(statusDone, "registry", "已注册到「应用和功能」", 88)
	}

	if opts.DefenderExclusion {
		s.step(statusRunning, "defender", "等待管理员授权…", 92)
		err := winshell.AddDefenderExclusion(opts.Dir)
		switch {
		case err == nil:
			s.step(statusDone, "defender", opts.Dir, 100)
		case errors.Is(err, winshell.ErrCancelled):
			s.step(statusWarn, "defender", "已跳过：未授予管理员权限", 100)
		default:
			s.step(statusWarn, "defender", err.Error(), 100)
		}
	} else {
		s.step(statusSkipped, "defender", "未选择添加排除项", 100)
	}

	s.mu.Lock()
	s.progress.Done = true
	s.progress.Percent = 100
	if !s.progress.Failed {
		s.progress.Message = "安装完成"
	}
	s.installing = false
	s.progress.ExePath = filepath.Join(opts.Dir, appExeName)
	s.mu.Unlock()
}

// writePayload expands the embedded application into the install directory.
func (s *Setup) writePayload(dir string) error {
	target := filepath.Join(dir, appExeName)
	tmp := target + ".new"
	_ = os.Remove(tmp)

	out, err := os.OpenFile(tmp, os.O_CREATE|os.O_TRUNC|os.O_WRONLY, 0o755)
	if err != nil {
		return fmt.Errorf("无法写入程序文件: %w", err)
	}
	reader, err := gzip.NewReader(bytes.NewReader(s.payload))
	if err != nil {
		out.Close()
		_ = os.Remove(tmp)
		return fmt.Errorf("安装包已损坏: %w", err)
	}
	if _, err := io.Copy(out, reader); err != nil {
		out.Close()
		_ = os.Remove(tmp)
		return fmt.Errorf("解压程序文件失败: %w", err)
	}
	if err := out.Close(); err != nil {
		_ = os.Remove(tmp)
		return fmt.Errorf("写入程序文件失败: %w", err)
	}

	if err := os.Remove(target); err != nil && !os.IsNotExist(err) {
		_ = os.Remove(tmp)
		return errors.New("程序正在运行或文件被占用，请先退出 YuanYuanFRP 再重试")
	}
	if err := os.Rename(tmp, target); err != nil {
		_ = os.Remove(tmp)
		return fmt.Errorf("替换程序文件失败: %w", err)
	}
	return nil
}

// RunSilent performs an unattended install and returns a process exit code.
func (s *Setup) RunSilent(opts InstallOptions) int {
	if err := s.Start(opts); err != nil {
		writeLog("安装失败: " + err.Error())
		return 2
	}
	for i := 0; i < 900; i++ {
		progress := s.Progress()
		if progress.Done {
			if progress.Failed {
				writeLog("安装失败: " + progress.Message)
				return 1
			}
			for _, warning := range progress.Warnings {
				writeLog("警告: " + warning)
			}
			writeLog("安装完成: " + progress.ExePath)
			if opts.LaunchAfter {
				_ = s.Launch()
			}
			return 0
		}
		time.Sleep(100 * time.Millisecond)
	}
	writeLog("安装超时")
	return 3
}

// writeLog appends a line to the setup log next to the installer binary. It is
// used by unattended installs, which have no console attached.
func writeLog(line string) {
	exe, err := os.Executable()
	if err != nil {
		return
	}
	path := filepath.Join(filepath.Dir(exe), "setup.log")
	file, err := os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o644)
	if err != nil {
		return
	}
	defer file.Close()
	_, _ = file.WriteString(time.Now().Format("2006-01-02 15:04:05") + "  " + line + "\r\n")
}

// step updates one row of the progress list and advances the percentage.
func (s *Setup) step(status, key, detail string, percent int) {
	s.mu.Lock()
	defer s.mu.Unlock()
	for i := range s.progress.Steps {
		if s.progress.Steps[i].Key != key {
			continue
		}
		s.progress.Steps[i].Status = status
		if detail != "" {
			s.progress.Steps[i].Detail = detail
		}
		if status == statusWarn && detail != "" {
			s.progress.Warnings = append(s.progress.Warnings, detail)
		}
	}
	if percent > s.progress.Percent {
		s.progress.Percent = percent
	}
}

func (s *Setup) fail(key string, err error) {
	s.mu.Lock()
	for i := range s.progress.Steps {
		if s.progress.Steps[i].Key == key {
			s.progress.Steps[i].Status = statusError
			s.progress.Steps[i].Detail = err.Error()
		}
	}
	s.progress.Failed = true
	s.progress.Done = true
	s.progress.Message = err.Error()
	s.installing = false
	s.mu.Unlock()
}

func initialProgress(dir string) Progress {
	steps := []Step{
		{Key: "prepare", Label: "准备安装位置", Status: statusPending},
		{Key: "files", Label: "写入程序文件", Status: statusPending},
		{Key: "shortcuts", Label: "创建快捷方式", Status: statusPending},
		{Key: "registry", Label: "注册卸载信息", Status: statusPending},
		{Key: "defender", Label: "添加安全中心排除项", Status: statusPending},
	}
	return Progress{Steps: steps, InstallTo: dir}
}

func shortcutDetail(opts InstallOptions) string {
	switch {
	case opts.DesktopShortcut && opts.StartMenu:
		return "桌面 + 开始菜单"
	case opts.DesktopShortcut:
		return "桌面"
	case opts.StartMenu:
		return "开始菜单"
	}
	return ""
}

// defaultInstallDir returns the per-user install location, which stays
// writable so the bundled frpc binary can be downloaded beside the app.
func defaultInstallDir() string {
	if local := os.Getenv("LOCALAPPDATA"); local != "" {
		return filepath.Join(local, "Programs", appName)
	}
	if home, err := os.UserHomeDir(); err == nil {
		return filepath.Join(home, appName)
	}
	return `C:\` + appName
}

func dataDir() string {
	configDir, err := os.UserConfigDir()
	if err != nil {
		return ""
	}
	return filepath.Join(configDir, appName)
}

// validateInstallDir rejects obviously unsafe targets before touching disk.
func validateInstallDir(raw string) (string, error) {
	dir := strings.TrimSpace(raw)
	if dir == "" {
		return "", errors.New("请填写安装位置")
	}
	if strings.ContainsAny(dir, `<>"|?*`) {
		return "", errors.New("路径中包含非法字符")
	}
	if !filepath.IsAbs(dir) {
		return "", errors.New("请填写完整的安装路径")
	}
	dir = filepath.Clean(dir)
	if len(dir) > 180 {
		return "", errors.New("路径过长，请选择更短的位置")
	}
	volume := filepath.VolumeName(dir)
	if strings.EqualFold(dir, volume+`\`) {
		return "", errors.New("不能直接安装到磁盘根目录")
	}
	for _, blocked := range systemDirs() {
		if blocked == "" {
			continue
		}
		blocked = filepath.Clean(blocked)
		if strings.EqualFold(dir, blocked) || strings.HasPrefix(strings.ToLower(dir), strings.ToLower(blocked)+`\`) {
			return "", fmt.Errorf("不能安装到系统目录：%s", blocked)
		}
	}
	if home, err := os.UserHomeDir(); err == nil && strings.EqualFold(dir, home) {
		return "", errors.New("请选择用户目录下的子文件夹")
	}
	return dir, nil
}

func systemDirs() []string {
	return []string{
		os.Getenv("SystemRoot"),
		os.Getenv("ProgramData"),
		os.Getenv("USERPROFILE") + `\Desktop`,
		os.Getenv("USERPROFILE") + `\Documents`,
		os.Getenv("USERPROFILE") + `\Downloads`,
	}
}

func ensureWritable(dir string) error {
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return err
	}
	probe := filepath.Join(dir, ".yuanyuanfrp-write-test")
	file, err := os.Create(probe)
	if err != nil {
		return err
	}
	_ = file.Close()
	return os.Remove(probe)
}

func writeUninstallEntry(dir string, size int64, version string) error {
	key, _, err := registry.CreateKey(registry.CURRENT_USER, uninstallID, registry.SET_VALUE|registry.CREATE_SUB_KEY)
	if err != nil {
		return err
	}
	defer key.Close()

	exe := filepath.Join(dir, appExeName)
	values := map[string]string{
		"DisplayName":          appName,
		"DisplayVersion":       version,
		"Publisher":            publisher,
		"DisplayIcon":          exe + ",0",
		"InstallLocation":      dir,
		"UninstallString":      `"` + exe + `" --uninstall`,
		"QuietUninstallString": `"` + exe + `" --uninstall --yes`,
		"InstallDate":          time.Now().Format("20060102"),
	}
	for name, value := range values {
		if err := key.SetStringValue(name, value); err != nil {
			return err
		}
	}
	if err := key.SetDWordValue("NoModify", 1); err != nil {
		return err
	}
	if err := key.SetDWordValue("NoRepair", 1); err != nil {
		return err
	}
	estimated := size / 1024
	if estimated < 1 {
		estimated = 1
	}
	return key.SetDWordValue("EstimatedSize", uint32(estimated))
}

// readInstalled reads the uninstall entry written by a previous install.
func readInstalled() (bool, string, string) {
	key, err := registry.OpenKey(registry.CURRENT_USER, uninstallID, registry.QUERY_VALUE)
	if err != nil {
		return false, "", ""
	}
	defer key.Close()
	version, _, _ := key.GetStringValue("DisplayVersion")
	location, _, _ := key.GetStringValue("InstallLocation")
	if location == "" {
		if exe, _, err := key.GetStringValue("DisplayIcon"); err == nil {
			location = filepath.Dir(strings.TrimSuffix(exe, ",0"))
		}
	}
	return true, version, location
}

// gzipISize reads the uncompressed size stored in the gzip trailer.
func gzipISize(data []byte) int64 {
	if len(data) < 4 {
		return 0
	}
	return int64(binary.LittleEndian.Uint32(data[len(data)-4:]))
}

func formatBytes(size int64) string {
	const mb = 1024 * 1024
	if size >= mb {
		return fmt.Sprintf("%.1f MB", float64(size)/mb)
	}
	return fmt.Sprintf("%.0f KB", float64(size)/1024)
}
