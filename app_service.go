package main

import (
	"context"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/wailsapp/wails/v3/pkg/application"

	"yuanyuanfrp/internal/autostart"
	"yuanyuanfrp/internal/core"
	"yuanyuanfrp/internal/runner"
	"yuanyuanfrp/internal/update"
)

// AppService is the single Wails-bound service exposing the FRP client API.
type AppService struct {
	app     *application.App
	window  *application.WebviewWindow
	store   *core.Store
	runner  *runner.Runner
	logs    *runner.LogHub
	updater *update.Manager

	mu      sync.Mutex
	runtime core.RuntimeInfo
	ctx     context.Context
	installing bool
}

// NewAppService prepares dependencies. Call Bind before app.Run.
func NewAppService() (*AppService, error) {
	configDir, err := os.UserConfigDir()
	if err != nil {
		return nil, err
	}
	storeDir := configDir + string(os.PathSeparator) + "YuanYuanFRP"
	store, err := core.NewStore(storeDir)
	if err != nil {
		return nil, err
	}
	exe, err := os.Executable()
	if err != nil {
		return nil, err
	}
	// Keep the managed frpc binary next to the installed application,
	// not in the user config directory.
	updater := update.NewManager(filepath.Dir(exe))
	logs := runner.NewLogHub(nil, 1000)
	r := runner.NewRunner(nil, store, logs, updater)
	svc := &AppService{
		store:   store,
		runner:  r,
		logs:    logs,
		updater: updater,
	}
	r.SetOnChange(svc.emitState)
	return svc, nil
}

// Bind attaches the live application and window.
func (s *AppService) Bind(app *application.App, window *application.WebviewWindow) {
	s.app = app
	s.window = window
	s.runner.SetApp(app)
	s.logs.SetApp(app)
	// Wire frpc download progress and mirror selection.
	s.updater.SetSource(s.store.Settings().FrpcSource)
	s.updater.SetProgressCallback(func(p core.DownloadProgress) {
		if s.app != nil {
			s.app.Event.Emit("update:progress", p)
		}
	})
}

// SetApp is used by LogHub/Runner indirectly; kept for completeness.
func (s *AppService) SetApp(app *application.App) {
	s.app = app
}

// ServiceStartup satisfies application.ServiceStartup.
func (s *AppService) ServiceStartup(ctx context.Context, options application.ServiceOptions) error {
	s.ctx = ctx
	s.logs.Start()
	go s.refreshRuntime()
	settings := s.store.Settings()
	if settings.AutoUpdate {
		go s.maybeAutoInstall()
	}
	if settings.AutoConnect {
		go func() {
			time.Sleep(500 * time.Millisecond)
			if active := s.store.ActiveProfile(); active != nil {
				_ = s.runner.Start(ctx, *active)
			}
		}()
	}
	return nil
}

// ServiceShutdown satisfies application.ServiceShutdown.
func (s *AppService) ServiceShutdown() error {
	_ = s.runner.Stop(context.Background())
	s.logs.Stop()
	return nil
}

// GetState returns the current application snapshot.
func (s *AppService) GetState() core.AppState {
	state := core.AppState{
		Profiles:        s.store.Profiles(),
		ActiveProfileID: s.store.ActiveProfileID(),
		Settings:        s.store.Settings(),
	}
	status := s.runner.Status()
	state.Status = status
	state.Running = status == core.StatusRunning
	s.mu.Lock()
	state.Runtime = s.runtime
	s.mu.Unlock()
	return state
}

// SaveProfile validates and persists a profile.
func (s *AppService) SaveProfile(profile core.Profile) (core.Profile, error) {
	if issues := core.ValidateProfile(profile, s.store.Profiles(), profile.ID); len(issues) > 0 {
		return profile, fmt.Errorf("%s", issues[0].Message)
	}
	if s.runner.ActiveProfileID() == profile.ID && s.runner.Status() == core.StatusRunning {
		return profile, errors.New("请先停止运行中的配置再修改")
	}
	saved, err := s.store.SaveProfile(profile)
	if err != nil {
		return profile, err
	}
	s.emitState()
	return saved, nil
}

// DeleteProfile removes a profile unless it is active and running.
func (s *AppService) DeleteProfile(id string) error {
	if s.runner.ActiveProfileID() == id && s.runner.Status() == core.StatusRunning {
		return errors.New("请先停止运行中的配置再删除")
	}
	if err := s.store.DeleteProfile(id); err != nil {
		return err
	}
	s.emitState()
	return nil
}

// DuplicateProfile clones a profile.
func (s *AppService) DuplicateProfile(id string) (core.Profile, error) {
	clone, err := s.store.DuplicateProfile(id)
	if err != nil {
		return core.Profile{}, err
	}
	s.emitState()
	return clone, nil
}

// ActivateProfile switches the active profile. When running it restarts frpc.
func (s *AppService) ActivateProfile(id string) error {
	profile := s.store.FindProfile(id)
	if profile == nil {
		return errors.New("配置不存在")
	}
	if err := s.store.SetActiveProfile(id); err != nil {
		return err
	}
	if s.runner.Status() == core.StatusRunning {
		if err := s.runner.Restart(context.Background(), *profile); err != nil {
			return err
		}
	}
	s.emitState()
	return nil
}

// Start launches frpc for the active profile.
func (s *AppService) Start() error {
	profile := s.store.ActiveProfile()
	if profile == nil {
		return errors.New("请先选择一个配置")
	}
	if issues := core.ValidateProfile(*profile, s.store.Profiles(), profile.ID); len(issues) > 0 {
		return fmt.Errorf("%s", issues[0].Message)
	}
	return s.runner.Start(context.Background(), *profile)
}

// Stop terminates frpc.
func (s *AppService) Stop() error {
	return s.runner.Stop(context.Background())
}

// Restart restarts frpc for the active profile.
func (s *AppService) Restart() error {
	profile := s.store.ActiveProfile()
	if profile == nil {
		return errors.New("请先选择一个配置")
	}
	return s.runner.Restart(context.Background(), *profile)
}

// GetLogs returns recent buffered log entries.
func (s *AppService) GetLogs() []core.LogEntry {
	return s.logs.History()
}

// ClearLogs empties the log buffer.
func (s *AppService) ClearLogs() {
	s.logs.Clear()
}

// ValidateProfile returns issues without modifying storage.
func (s *AppService) ValidateProfile(profile core.Profile) []core.ValidationIssue {
	return core.ValidateProfile(profile, s.store.Profiles(), profile.ID)
}

// UpdateSettings persists settings and applies autostart.
func (s *AppService) UpdateSettings(settings core.Settings) error {
	if err := s.store.UpdateSettings(settings); err != nil {
		return err
	}
	s.updater.SetSource(settings.FrpcSource)
	if err := s.applyAutoStart(settings); err != nil {
		return err
	}
	s.emitState()
	return nil
}

// CheckForUpdate refreshes runtime info from GitHub.
func (s *AppService) CheckForUpdate() (core.RuntimeInfo, error) {
	info, err := s.updater.Check(context.Background())
	if err != nil {
		return s.runtime, err
	}
	s.mu.Lock()
	s.runtime = info
	s.mu.Unlock()
	s.emitState()
	return info, nil
}

// InstallUpdate replaces frpc with the latest release. The download runs in
// the background; progress is streamed via the update:progress event and the
// final state is pushed through state:changed.
func (s *AppService) InstallUpdate() error {
	if s.runner.Status() == core.StatusRunning {
		return errors.New("请先停止 frpc 再更新")
	}
	s.mu.Lock()
	if s.installing {
		s.mu.Unlock()
		return nil
	}
	s.installing = true
	s.mu.Unlock()

	go func() {
		defer func() {
			s.mu.Lock()
			s.installing = false
			s.mu.Unlock()
		}()
		if err := s.updater.InstallLatest(context.Background()); err != nil {
			// Progress event already carries the error; also surface via state.
			_ = err
		}
		_ = s.refreshRuntime()
	}()
	return nil
}

// HideWindow hides the main window.
func (s *AppService) HideWindow() {
	if s.window != nil {
		s.window.Hide()
	}
	s.logs.SetVisible(false)
}

// ShowWindow shows and focuses the main window.
func (s *AppService) ShowWindow() {
	if s.window != nil {
		s.window.Show()
		s.window.Focus()
	}
	s.logs.SetVisible(true)
}

// Quit exits the application.
func (s *AppService) Quit() {
	if s.app != nil {
		s.app.Quit()
	}
}

func (s *AppService) emitState() {
	if s.app == nil {
		return
	}
	s.app.Event.Emit("state:changed", s.GetState())
}

func (s *AppService) refreshRuntime() error {
	info, err := s.updater.CurrentInfo(context.Background())
	if err != nil {
		return err
	}
	info.PID = s.runner.PID()
	info.StartedAt = s.runner.StartedAt()
	s.mu.Lock()
	s.runtime = info
	s.mu.Unlock()
	s.emitState()
	return nil
}

func (s *AppService) maybeAutoInstall() {
	info, err := s.updater.CurrentInfo(context.Background())
	if err != nil {
		return
	}
	s.mu.Lock()
	s.runtime = info
	s.mu.Unlock()
	s.emitState()
	if (!info.Installed || info.UpdateAvailable) && s.runner.Status() != core.StatusRunning {
		_ = s.updater.InstallLatest(context.Background())
		_ = s.refreshRuntime()
	}
}

func (s *AppService) applyAutoStart(settings core.Settings) error {
	exe, err := os.Executable()
	if err != nil {
		return err
	}
	if settings.AutoStart {
		return autostart.Enable(exe, settings.StartMinimized)
	}
	return autostart.Disable()
}
