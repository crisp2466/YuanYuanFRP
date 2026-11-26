// Package winshell contains the Windows shell integrations used by the
// installer and the uninstaller: shortcuts, Windows Security exclusions and
// native message boxes.
package winshell

import "errors"

// ErrCancelled is returned when the user dismisses an elevation prompt.
var ErrCancelled = errors.New("用户取消了管理员授权")

// ErrUnsupported is returned when the running platform cannot perform the
// requested shell operation.
var ErrUnsupported = errors.New("当前系统不支持该操作")

// MessageBox flags mirror the uType constants of MessageBoxW.
const (
	MessageBoxOK              = 0x00000000
	MessageBoxOKCancel        = 0x00000001
	MessageBoxYesNo           = 0x00000004
	MessageBoxIconWarning     = 0x00000030
	MessageBoxIconInformation = 0x00000040
	MessageBoxIconQuestion    = 0x00000020
	MessageBoxIDYes           = 6
	MessageBoxIDNo            = 7
)

// boolInt converts a boolean into the 0/1 literal used inside scripts.
func boolInt(value bool) int {
	if value {
		return 1
	}
	return 0
}
