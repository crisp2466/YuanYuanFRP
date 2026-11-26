package runner

import (
	"bufio"
	"context"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"sync"
	"time"

	"github.com/wailsapp/wails/v3/pkg/application"

	"yuanyuanfrp/internal/core"
	"yuanyuanfrp/internal/update"
)

// Runner owns the frpc process lifecycle for the active profile.
type Runner struct {
	app      *application.App
	store    *core.Store
	logs     *LogHub
	updater  *update.Manager
	onChange func()

	mu         sync.Mutex
	cmd        *exec.Cmd
	done       chan struct{}
	profileID  string
	configPath string
	status     string
	startedAt  string
	pid        int
	stopped    bool
}

// NewRunner wires dependencies. Call SetOnChange before use.
func NewRunner(app *application.App, store *core.Store, logs *LogHub, updater *update.Manager) *Runner {
	return &Runner{app: app, store: store, logs: logs, updater: updater, status: core.StatusStopped}
}

// SetOnChange registers a callback invoked whenever runtime status changes.
func (r *Runner) SetOnChange(fn func()) {
	r.onChange = fn
}

// SetApp attaches the live application. Currently informational; state events
// are emitted through the onChange callback.
func (r *Runner) SetApp(app *application.App) {
	r.app = app
}

// Status returns the current frpc status string.
func (r *Runner) Status() string {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.status
}

// PID returns the current frpc pid, or 0.
func (r *Runner) PID() int {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.pid
}

// StartedAt returns the RFC3339 start time, or empty.
func (r *Runner) StartedAt() string {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.startedAt
}

// ActiveProfileID returns the profile currently bound to the process.
func (r *Runner) ActiveProfileID() string {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.profileID
}

// Start ensures frpc is installed, writes config and launches the process.
func (r *Runner) Start(ctx context.Context, profile core.Profile) error {
	if err := r.stopIfRunning(ctx); err != nil {
		return err
	}

	configPath, err := core.WriteTOML(profile, filepath.Join(r.store.Dir(), "toml"))
	if err != nil {
		r.setStatus(core.StatusError, "")
		return fmt.Errorf("写入配置失败: %w", err)
	}

	frpcPath, err := r.updater.EnsureInstalled(ctx)
	if err != nil {
		r.setStatus(core.StatusError, "")
		return fmt.Errorf("frpc 未就绪: %w", err)
	}

	cmd := exec.CommandContext(ctx, frpcPath, "-c", configPath)
	pr, pw, err := os.Pipe()
	if err != nil {
		r.setStatus(core.StatusError, "")
		return err
	}
	cmd.Stdout = pw
	cmd.Stderr = pw
	if err := cmd.Start(); err != nil {
		pr.Close()
		pw.Close()
		r.setStatus(core.StatusError, "")
		return fmt.Errorf("启动 frpc 失败: %w", err)
	}
	pw.Close()

	r.mu.Lock()
	r.cmd = cmd
	r.done = make(chan struct{})
	r.profileID = profile.ID
	r.configPath = configPath
	r.status = core.StatusRunning
	r.startedAt = time.Now().UTC().Format(time.RFC3339)
	r.pid = cmd.Process.Pid
	r.stopped = false
	r.mu.Unlock()
	r.emitChange()

	go r.readOutput(pr)
	go r.wait()
	return nil
}

func (r *Runner) readOutput(reader io.Reader) {
	scanner := bufio.NewScanner(reader)
	scanner.Buffer(make([]byte, 0, 64*1024), 1024*1024)
	for scanner.Scan() {
		r.logs.Add(scanner.Text())
	}
}

func (r *Runner) wait() {
	cmd := r.cmd
	var err error
	if cmd != nil {
		err = cmd.Wait()
	}
	r.mu.Lock()
	wasStopped := r.stopped
	r.cmd = nil
	r.pid = 0
	if wasStopped {
		r.status = core.StatusStopped
	} else if err != nil {
		r.status = core.StatusError
	} else {
		r.status = core.StatusStopped
	}
	done := r.done
	r.mu.Unlock()
	if done != nil {
		close(done)
	}
	if err != nil && !wasStopped {
		r.logs.Add(fmt.Sprintf("frpc 退出: %v", err))
	}
	r.emitChange()
}

// Stop terminates frpc and waits for up to 5 seconds.
func (r *Runner) Stop(ctx context.Context) error {
	r.mu.Lock()
	cmd := r.cmd
	done := r.done
	if cmd == nil {
		r.status = core.StatusStopped
		r.mu.Unlock()
		r.emitChange()
		return nil
	}
	r.status = core.StatusStopping
	r.stopped = true
	r.mu.Unlock()
	r.emitChange()

	if cmd.Process != nil {
		_ = cmd.Process.Kill()
	}
	if done != nil {
		select {
		case <-done:
		case <-time.After(5 * time.Second):
			return errors.New("frpc 未在 5 秒内退出")
		case <-ctx.Done():
			return ctx.Err()
		}
	}
	return nil
}

// Restart stops and starts with the active or supplied profile.
func (r *Runner) Restart(ctx context.Context, profile core.Profile) error {
	if err := r.Stop(ctx); err != nil {
		return err
	}
	return r.Start(ctx, profile)
}

func (r *Runner) stopIfRunning(ctx context.Context) error {
	r.mu.Lock()
	running := r.cmd != nil
	r.mu.Unlock()
	if running {
		return r.Stop(ctx)
	}
	return nil
}

func (r *Runner) setStatus(status, startedAt string) {
	r.mu.Lock()
	r.status = status
	if startedAt != "" {
		r.startedAt = startedAt
	}
	r.mu.Unlock()
	r.emitChange()
}

func (r *Runner) emitChange() {
	if r.onChange != nil {
		r.onChange()
	}
}

// ConfigPath exposes the generated config path for diagnostics.
func (r *Runner) ConfigPath() string {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.configPath
}

// ensure unused import safety for io in future expansions.
var _ = io.EOF
