//go:build windows

// Package uninstall removes an installed copy of the application. It is
// invoked by the UninstallString registered by the setup program:
//
//	yuanyuanfrp.exe --uninstall          (interactive)
//	yuanyuanfrp.exe --uninstall --yes    (silent, used by package managers)
package uninstall

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"syscall"
	"time"

	"golang.org/x/sys/windows/registry"

	"yuanyuanfrp/internal/winshell"
)

const (
	appName = "YuanYuanFRP"
	runKey  = `Software\Microsoft\Windows\CurrentVersion\Run`
	runName = "YuanYuanFRP"
	// uninstallKey matches the entry written by the setup program.
	uninstallKey = `Software\Microsoft\Windows\CurrentVersion\Uninstall\YuanYuanFRP`
)

const createNoWindow = 0x08000000

// Run performs the uninstall and returns a process exit code.
func Run(quiet bool) int {
	exe, err := os.Executable()
	if err != nil {
		return report(quiet, "无法定位程序文件", err.Error())
	}
	dir := filepath.Dir(exe)
	dataDir := configDir()

	if !quiet {
		message := fmt.Sprintf(
			"确定要卸载 %s 吗？\n\n程序目录：\n%s\n\n配置、配置组与日志会保留在：\n%s\n\n如不再需要，可在卸载后手动删除该目录。",
			appName, dir, dataDir)
		if winshell.MessageBox(appName+" 卸载", message,
			winshell.MessageBoxYesNo|winshell.MessageBoxIconQuestion) != winshell.MessageBoxIDYes {
			return 0
		}
	}

	// Close other running instances and the managed frpc process so the
	// binaries are no longer locked.
	stopProcesses(exe)

	_ = winshell.RemoveShortcuts(appName)
	_ = removeRunEntry()
	// Removing the exclusion needs elevation. Silent uninstalls skip it so
	// package managers never trigger a UAC prompt; the leftover entry is
	// harmless because the directory no longer exists.
	if !quiet {
		if err := winshell.RemoveDefenderExclusion(dir); err != nil && !errors.Is(err, winshell.ErrCancelled) {
			showWarning(fmt.Sprintf("未能移除安全中心排除项：%v\n如需清理，可在「Windows 安全中心 → 病毒和威胁防护 → 排除项」中手动删除。", err))
		}
	}
	_ = registry.DeleteKey(registry.CURRENT_USER, uninstallKey)

	if !quiet {
		winshell.MessageBox(appName+" 卸载", "程序文件已删除。\n\n配置目录仍然保留，可在需要时手动清理。",
			winshell.MessageBoxOK|winshell.MessageBoxIconInformation)
	}

	removeInstallDir(dir)
	return 0
}

// stopProcesses terminates all instances except the current process, plus any
// frpc process started from this installation directory.
func stopProcesses(exe string) {
	script := fmt.Sprintf(`
$ErrorActionPreference = 'SilentlyContinue'
$self = %d
Get-Process -Name 'yuanyuanfrp' | Where-Object { $_.Id -ne $self } | Stop-Process -Force
$frpc = %s
Get-Process -Name 'frpc' | Where-Object { $_.Path -eq $frpc } | Stop-Process -Force
exit 0
`, os.Getpid(), psQuote(filepath.Join(filepath.Dir(exe), "frpc", "frpc.exe")))

	cmd := exec.Command("powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script)
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: createNoWindow}
	_ = cmd.Run()
	// Give the terminated processes a moment to release file handles.
	time.Sleep(400 * time.Millisecond)
}

func removeRunEntry() error {
	key, err := registry.OpenKey(registry.CURRENT_USER, runKey, registry.SET_VALUE)
	if err != nil {
		return nil
	}
	defer key.Close()
	if err := key.DeleteValue(runName); err != nil && err != registry.ErrNotExist {
		return err
	}
	return nil
}

// removeInstallDir deletes what it can immediately, then schedules removal of
// the directory itself: a running executable cannot delete its own file.
func removeInstallDir(dir string) {
	if !isRemovable(dir) {
		return
	}

	self, _ := os.Executable()
	if entries, err := os.ReadDir(dir); err == nil {
		for _, entry := range entries {
			path := filepath.Join(dir, entry.Name())
			if self != "" && strings.EqualFold(path, self) {
				continue
			}
			_ = os.RemoveAll(path)
		}
	}

	_ = winshell.ScheduleDirRemoval(dir)
}

// isRemovable guards against catastrophic paths before deleting a tree.
func isRemovable(dir string) bool {
	clean := filepath.Clean(dir)
	if len(clean) <= 3 {
		return false
	}
	volume := filepath.VolumeName(clean)
	if clean == volume+`\` {
		return false
	}
	if home, err := os.UserHomeDir(); err == nil && (clean == home || clean == filepath.Dir(home)) {
		return false
	}
	if root := os.Getenv("SystemRoot"); root != "" && len(clean) < len(root) {
		return false
	}
	return true
}

func configDir() string {
	base, err := os.UserConfigDir()
	if err != nil {
		return ""
	}
	return filepath.Join(base, appName)
}

func psQuote(value string) string {
	quoted := "'"
	for _, r := range value {
		if r == '\'' {
			quoted += "''"
			continue
		}
		quoted += string(r)
	}
	return quoted + "'"
}

func showWarning(text string) {
	winshell.MessageBox(appName+" 卸载", text, winshell.MessageBoxOK|winshell.MessageBoxIconWarning)
}

func report(quiet bool, title, detail string) int {
	if !quiet {
		winshell.MessageBox(appName+" 卸载", title+"\n\n"+detail, winshell.MessageBoxOK|winshell.MessageBoxIconWarning)
	}
	return 1
}
