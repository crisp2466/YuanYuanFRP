//go:build !windows

package uninstall

// Run reports that uninstalling is only supported on Windows.
func Run(quiet bool) int { return 1 }
