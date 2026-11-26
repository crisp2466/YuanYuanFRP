//go:build linux

package autostart

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
)

const serviceName = "yuanyuanfrp"

func servicePath() (string, error) {
	home, err := os.UserHomeDir()
	if err != nil {
		return "", err
	}
	return filepath.Join(home, ".config", "systemd", "user", serviceName+".service"), nil
}

// Enable installs and enables a systemd --user service.
func Enable(exePath string, minimized bool) error {
	path, err := servicePath()
	if err != nil {
		return err
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return err
	}
	execLine := `"` + exePath + `"`
	if minimized {
		execLine += " --minimized"
	}
	content := fmt.Sprintf(`[Unit]
Description=YuanYuanFRP
After=graphical-session.target
PartOf=graphical-session.target

[Service]
Type=simple
ExecStart=%s
Restart=no

[Install]
WantedBy=graphical-session.target
`, execLine)
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		return err
	}
	if err := runSystemctl("daemon-reload"); err != nil {
		return err
	}
	return runSystemctl("enable", serviceName+".service")
}

// Disable stops and removes the service.
func Disable() error {
	_ = runSystemctl("disable", serviceName+".service")
	path, err := servicePath()
	if err != nil {
		return err
	}
	if err := os.Remove(path); err != nil && !os.IsNotExist(err) {
		return err
	}
	return runSystemctl("daemon-reload")
}

// IsEnabled checks systemctl --user is-enabled.
func IsEnabled() (bool, error) {
	cmd := exec.Command("systemctl", "--user", "is-enabled", serviceName+".service")
	if err := cmd.Run(); err != nil {
		var exitErr *exec.ExitError
		if errors.As(err, &exitErr) {
			return false, nil
		}
		return false, err
	}
	return true, nil
}

func runSystemctl(args ...string) error {
	full := append([]string{"--user"}, args...)
	cmd := exec.Command("systemctl", full...)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("systemctl %s: %s", args, string(out))
	}
	return nil
}
