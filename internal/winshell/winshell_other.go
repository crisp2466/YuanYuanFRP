//go:build !windows

package winshell

// CreateShortcuts is not available outside Windows.
func CreateShortcuts(name, exePath, workDir string, desktop, startMenu bool) error {
	return ErrUnsupported
}

// RemoveShortcuts is not available outside Windows.
func RemoveShortcuts(name string) error { return ErrUnsupported }

// AddDefenderExclusion is not available outside Windows.
func AddDefenderExclusion(dir string) error { return ErrUnsupported }

// RemoveDefenderExclusion is not available outside Windows.
func RemoveDefenderExclusion(dir string) error { return ErrUnsupported }

// ScheduleDirRemoval is not available outside Windows.
func ScheduleDirRemoval(dir string) error { return ErrUnsupported }

// IsDefenderAvailable always reports false outside Windows.
func IsDefenderAvailable() bool { return false }

// MessageBox is a no-op outside Windows.
func MessageBox(title, text string, flags uint32) int { return 0 }

// KillProcessByImage is a no-op outside Windows.
func KillProcessByImage(imageName string) {}
