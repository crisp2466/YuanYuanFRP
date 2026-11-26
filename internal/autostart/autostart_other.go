//go:build !windows && !linux

package autostart

import "errors"

// Enable is unsupported on this platform.
func Enable(exePath string, minimized bool) error {
	return errors.New("当前平台暂不支持开机自启")
}

// Disable is unsupported on this platform.
func Disable() error {
	return errors.New("当前平台暂不支持开机自启")
}

// IsEnabled is unsupported on this platform.
func IsEnabled() (bool, error) {
	return false, errors.New("当前平台暂不支持开机自启")
}
