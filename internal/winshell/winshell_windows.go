//go:build windows

// Package winshell contains the Windows shell integrations used by the
// installer and the uninstaller: shortcuts, Windows Security exclusions and
// a thin wrapper around PowerShell.
package winshell

import (
	"bytes"
	"encoding/base64"
	"errors"
	"fmt"
	"os/exec"
	"strings"
	"syscall"
	"time"
	"unicode/utf16"
	"unsafe"
)

const createNoWindow = 0x08000000

// quote wraps a value in single quotes for PowerShell and escapes embedded
// single quotes by doubling them.
func quote(value string) string {
	return "'" + strings.ReplaceAll(value, "'", "''") + "'"
}

// encodeCommand converts a script into the base64/UTF-16LE form expected by
// powershell -EncodedCommand, which avoids all cmd-style quoting problems.
func encodeCommand(script string) string {
	units := utf16.Encode([]rune(script))
	buf := make([]byte, len(units)*2)
	for i, unit := range units {
		buf[i*2] = byte(unit)
		buf[i*2+1] = byte(unit >> 8)
	}
	return base64.StdEncoding.EncodeToString(buf)
}

type powershellResult struct {
	code   int
	output string
}

// runPowerShell executes a script in a hidden Windows PowerShell process.
// The script must call `exit` with an explicit code; a non-zero code is
// reported through the returned result rather than as a Go error.
func runPowerShell(script string, timeout time.Duration) (powershellResult, error) {
	cmd := exec.Command("powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", encodeCommand(script))
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: createNoWindow}
	var out bytes.Buffer
	cmd.Stdout = &out
	cmd.Stderr = &out

	if err := cmd.Start(); err != nil {
		return powershellResult{}, fmt.Errorf("无法启动 PowerShell: %w", err)
	}

	done := make(chan error, 1)
	go func() { done <- cmd.Wait() }()

	select {
	case err := <-done:
		code := 0
		var exitErr *exec.ExitError
		if err != nil {
			if !errors.As(err, &exitErr) {
				return powershellResult{}, err
			}
			code = exitErr.ExitCode()
		}
		return powershellResult{code: code, output: out.String()}, nil
	case <-time.After(timeout):
		_ = cmd.Process.Kill()
		return powershellResult{}, errors.New("PowerShell 执行超时")
	}
}

// CreateShortcuts creates the desktop and/or Start Menu shortcuts for the
// installed executable. Missing target directories are created as needed.
func CreateShortcuts(name, exePath, workDir string, desktop, startMenu bool) error {
	if !desktop && !startMenu {
		return nil
	}
	script := fmt.Sprintf(`
$ErrorActionPreference = 'Stop'
$name = %s
$exe = %s
$work = %s
$shell = New-Object -ComObject WScript.Shell
function New-Shortcut([string]$path) {
  $sc = $shell.CreateShortcut($path)
  $sc.TargetPath = $exe
  $sc.WorkingDirectory = $work
  $sc.IconLocation = "$exe,0"
  $sc.Description = $name
  $sc.WindowStyle = 1
  $sc.Save()
}
if (%d -eq 1) {
  $desktopDir = [Environment]::GetFolderPath('Desktop')
  if ($desktopDir) { New-Shortcut (Join-Path $desktopDir ($name + '.lnk')) }
}
if (%d -eq 1) {
  $programs = [Environment]::GetFolderPath('Programs')
  if ($programs) {
    $folder = Join-Path $programs $name
    if (-not (Test-Path -LiteralPath $folder)) { New-Item -ItemType Directory -Path $folder -Force | Out-Null }
    New-Shortcut (Join-Path $folder ($name + '.lnk'))
  }
}
exit 0
`, quote(name), quote(exePath), quote(workDir), boolInt(desktop), boolInt(startMenu))

	result, err := runPowerShell(script, 45*time.Second)
	if err != nil {
		return err
	}
	if result.code != 0 {
		return fmt.Errorf("创建快捷方式失败: %s", firstLine(result.output))
	}
	return nil
}

// RemoveShortcuts deletes the desktop and Start Menu shortcuts, then removes
// the Start Menu folder when it is empty. Missing shortcuts are ignored.
func RemoveShortcuts(name string) error {
	script := fmt.Sprintf(`
$ErrorActionPreference = 'SilentlyContinue'
$name = %s
$desktopDir = [Environment]::GetFolderPath('Desktop')
if ($desktopDir) {
  $p = Join-Path $desktopDir ($name + '.lnk')
  if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force }
}
$programs = [Environment]::GetFolderPath('Programs')
if ($programs) {
  $folder = Join-Path $programs $name
  $p = Join-Path $folder ($name + '.lnk')
  if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force }
  if ((Test-Path -LiteralPath $folder) -and -not (Get-ChildItem -LiteralPath $folder -Force)) {
    Remove-Item -LiteralPath $folder -Force
  }
}
exit 0
`, quote(name))

	result, err := runPowerShell(script, 30*time.Second)
	if err != nil {
		return err
	}
	if result.code != 0 {
		return fmt.Errorf("删除快捷方式失败: %s", firstLine(result.output))
	}
	return nil
}

// AddDefenderExclusion registers a Windows Security (Defender) folder
// exclusion. It requires administrator rights, so it elevates through UAC.
// ErrCancelled is returned when elevation is dismissed.
func AddDefenderExclusion(dir string) error {
	return mutateExclusion("Add-MpPreference", dir)
}

// RemoveDefenderExclusion deletes a previously added exclusion. A missing
// entry is not treated as an error.
func RemoveDefenderExclusion(dir string) error {
	return mutateExclusion("Remove-MpPreference", dir)
}

func mutateExclusion(commandlet, dir string) error {
	inner := fmt.Sprintf(`
$ErrorActionPreference = 'Stop'
try {
  %s -ExclusionPath %s -ErrorAction Stop
  exit 0
} catch {
  exit 1
}
`, commandlet, quote(dir))

	elevated := fmt.Sprintf(`
$ErrorActionPreference = 'Stop'
$inner = %s
try {
  $proc = Start-Process -FilePath "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" `+"`"+`
    -Verb RunAs -PassThru -Wait -WindowStyle Hidden `+"`"+`
    -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand', $inner)
  exit $proc.ExitCode
} catch {
  exit 3
}
`, quote(encodeCommand(inner)))

	result, err := runPowerShell(elevated, 120*time.Second)
	if err != nil {
		return err
	}
	switch result.code {
	case 0:
		return nil
	case 3:
		return ErrCancelled
	default:
		return fmt.Errorf("安全中心排除项操作失败 (代码 %d)", result.code)
	}
}

// ScheduleDirRemoval deletes a directory after the current process exits.
// Windows locks a running executable, so removal has to happen out of process;
// the helper retries for a while in case antivirus software still holds a
// handle on the files.
func ScheduleDirRemoval(dir string) error {
	quoted := quote(dir)
	script := fmt.Sprintf(`
Start-Sleep -Seconds 2
for ($i = 0; $i -lt 15; $i++) {
  if (-not (Test-Path -LiteralPath %s)) { break }
  Remove-Item -LiteralPath %s -Recurse -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 600
}
`, quoted, quoted)

	cmd := exec.Command("powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", encodeCommand(script))

	const createBreakawayFromJob = 0x01000000
	cmd.SysProcAttr = &syscall.SysProcAttr{
		HideWindow:    true,
		CreationFlags: createNoWindow | createBreakawayFromJob,
	}
	if err := cmd.Start(); err != nil {
		cmd = exec.Command("powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-EncodedCommand", encodeCommand(script))
		cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: createNoWindow}
		if err := cmd.Start(); err != nil {
			return err
		}
	}
	return cmd.Process.Release()
}

// IsDefenderAvailable reports whether the Defender PowerShell module is
// present. Third-party antivirus suites often disable Defender entirely.
func IsDefenderAvailable() bool {
	cmd := exec.Command("powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
		"if (Get-Command Get-MpPreference -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }")
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: createNoWindow}
	if err := cmd.Run(); err != nil {
		return false
	}
	return true
}

// MessageBox shows a native message box and returns the pressed button id.
func MessageBox(title, text string, flags uint32) int {
	titlePtr, _ := syscall.UTF16PtrFromString(title)
	textPtr, _ := syscall.UTF16PtrFromString(text)
	user32 := syscall.NewLazyDLL("user32.dll")
	proc := user32.NewProc("MessageBoxW")
	ret, _, _ := proc.Call(0, uintptr(unsafe.Pointer(textPtr)), uintptr(unsafe.Pointer(titlePtr)), uintptr(flags))
	return int(ret)
}

// MessageBox flags are declared in winshell.go.

// KillProcessByImage terminates every process with the given image name.
// Errors are ignored because "not running" is the common case.
func KillProcessByImage(imageName string) {
	cmd := exec.Command("taskkill.exe", "/F", "/T", "/IM", imageName)
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: createNoWindow}
	_ = cmd.Run()
}

func firstLine(text string) string {
	trimmed := strings.TrimSpace(text)
	if idx := strings.IndexAny(trimmed, "\r\n"); idx >= 0 {
		return trimmed[:idx]
	}
	return trimmed
}
