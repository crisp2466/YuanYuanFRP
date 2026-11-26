// Package core defines the data models shared between the Go backend
// and the Wails-generated TypeScript bindings.
package core

// ProxyType enumerates the frpc proxy kinds this client can configure.
type ProxyType string

const (
	ProxyTypeTCP   ProxyType = "tcp"
	ProxyTypeUDP   ProxyType = "udp"
	ProxyTypeHTTP  ProxyType = "http"
	ProxyTypeHTTPS ProxyType = "https"
)

// ValidProxyTypes returns the proxy types accepted by the UI.
func ValidProxyTypes() []ProxyType {
	return []ProxyType{ProxyTypeTCP, ProxyTypeUDP, ProxyTypeHTTP, ProxyTypeHTTPS}
}

// ProxyConfig describes a single frpc [[proxies]] entry.
type ProxyConfig struct {
	ID            string    `json:"id"`
	Name          string    `json:"name"`
	Type          ProxyType `json:"type"`
	LocalIP       string    `json:"localIP"`
	LocalPort     int       `json:"localPort"`
	RemotePort    int       `json:"remotePort"`
	CustomDomains []string  `json:"customDomains"`
}

// Profile groups a server endpoint, credentials and proxy list.
type Profile struct {
	ID         string        `json:"id"`
	Name       string        `json:"name"`
	ServerAddr string        `json:"serverAddr"`
	ServerPort int           `json:"serverPort"`
	Token      string        `json:"token"`
	Proxies    []ProxyConfig `json:"proxies"`
	CreatedAt  string        `json:"createdAt"`
	UpdatedAt  string        `json:"updatedAt"`
}

// Settings are application preferences persisted between launches.
type Settings struct {
	Language       string `json:"language"`
	Theme          string `json:"theme"`
	CloseToTray    bool   `json:"closeToTray"`
	AutoStart      bool   `json:"autoStart"`
	AutoConnect    bool   `json:"autoConnect"`
	AutoUpdate     bool   `json:"autoUpdate"`
	StartMinimized bool   `json:"startMinimized"`
	FrpcSource     string `json:"frpcSource"`
}

// RuntimeInfo reports the managed frpc binary state.
type RuntimeInfo struct {
	Installed       bool   `json:"installed"`
	Version         string `json:"version"`
	LatestVersion   string `json:"latestVersion"`
	Path            string `json:"path"`
	UpdateAvailable bool   `json:"updateAvailable"`
	PID             int    `json:"pid"`
	StartedAt       string `json:"startedAt"`
}

// DownloadProgress reports the live frpc download/install progress.
type DownloadProgress struct {
	Active      bool   `json:"active"`
	Stage       string `json:"stage"` // downloading / verifying / extracting / done / error
	Percent     int    `json:"percent"`
	Downloaded  int64  `json:"downloaded"`
	Total       int64  `json:"total"`
	Error       string `json:"error"`
}

// AppState is the single snapshot the UI renders from.
type AppState struct {
	Profiles        []Profile   `json:"profiles"`
	ActiveProfileID string      `json:"activeProfileId"`
	Running         bool        `json:"running"`
	Status          string      `json:"status"`
	Settings        Settings    `json:"settings"`
	Runtime         RuntimeInfo `json:"runtime"`
}

// LogEntry is one structured frpc output line.
type LogEntry struct {
	ID      int64  `json:"id"`
	Time    string `json:"time"`
	Level   string `json:"level"`
	Message string `json:"message"`
}

// ValidationIssue maps a form field to a human readable problem.
type ValidationIssue struct {
	Field   string `json:"field"`
	Message string `json:"message"`
}

// Status values used across backend and UI.
const (
	StatusStopped    = "stopped"
	StatusStarting   = "starting"
	StatusRunning    = "running"
	StatusStopping   = "stopping"
	StatusError      = "error"
	StatusInstalling = "installing"
)

// FrpcSource values for the frpc download mirror.
const (
	FrpcSourceGithub  = "github"
	FrpcSourceGhproxy = "ghproxy"
)

// DefaultSettings returns sensible first-run preferences.
func DefaultSettings() Settings {
	return Settings{
		Language:       "zh-CN",
		Theme:          "dark",
		CloseToTray:    true,
		AutoStart:      false,
		AutoConnect:    false,
		AutoUpdate:     true,
		StartMinimized: false,
		FrpcSource:     FrpcSourceGhproxy,
	}
}
