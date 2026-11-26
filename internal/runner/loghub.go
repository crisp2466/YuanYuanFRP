package runner

import (
	"strings"
	"sync"
	"time"

	"github.com/wailsapp/wails/v3/pkg/application"

	"yuanyuanfrp/internal/core"
)

// LogHub buffers frpc output in a bounded ring and flushes it to the UI in
// batches to avoid per-line DOM updates.
type LogHub struct {
	app     *application.App
	cap     int
	mu      sync.Mutex
	entries []core.LogEntry
	nextID  int64
	pending []core.LogEntry
	visible bool
	done    chan struct{}
}

// NewLogHub creates a hub holding the last `cap` log entries.
func NewLogHub(app *application.App, cap int) *LogHub {
	return &LogHub{app: app, cap: cap, visible: true, done: make(chan struct{})}
}

// Start launches the flush goroutine.
func (h *LogHub) Start() {
	go h.loop()
}

// Stop closes the flush goroutine.
func (h *LogHub) Stop() {
	close(h.done)
}

// SetVisible reduces flush frequency when the window is hidden.
func (h *LogHub) SetVisible(visible bool) {
	h.mu.Lock()
	h.visible = visible
	h.mu.Unlock()
}

// SetApp attaches the live application used for emitting events.
func (h *LogHub) SetApp(app *application.App) {
	h.mu.Lock()
	h.app = app
	h.mu.Unlock()
}

// Add appends one output line.
func (h *LogHub) Add(line string) {
	line = strings.TrimRight(line, "\r\n")
	if line == "" {
		return
	}
	h.mu.Lock()
	h.nextID++
	entry := core.LogEntry{
		ID:      h.nextID,
		Time:    time.Now().Format(time.RFC3339),
		Level:   detectLevel(line),
		Message: line,
	}
	h.entries = append(h.entries, entry)
	if len(h.entries) > h.cap {
		h.entries = h.entries[len(h.entries)-h.cap:]
	}
	if len(h.pending) < 200 {
		h.pending = append(h.pending, entry)
	}
	h.mu.Unlock()
}

// History returns a copy of the current ring.
func (h *LogHub) History() []core.LogEntry {
	h.mu.Lock()
	defer h.mu.Unlock()
	out := make([]core.LogEntry, len(h.entries))
	copy(out, h.entries)
	return out
}

// Clear empties history and pending entries.
func (h *LogHub) Clear() {
	h.mu.Lock()
	h.entries = nil
	h.pending = nil
	h.mu.Unlock()
}

func (h *LogHub) loop() {
	ticker := time.NewTicker(200 * time.Millisecond)
	defer ticker.Stop()
	for {
		select {
		case <-h.done:
			h.flush()
			return
		case <-ticker.C:
			h.flush()
		}
	}
}

func (h *LogHub) flush() {
	h.mu.Lock()
	if len(h.pending) == 0 {
		h.mu.Unlock()
		return
	}
	batch := make([]core.LogEntry, len(h.pending))
	copy(batch, h.pending)
	h.pending = nil
	hidden := !h.visible
	h.mu.Unlock()
	if hidden {
		return
	}
	if h.app != nil {
		h.app.Event.Emit("logs:batch", batch)
	}
}

func detectLevel(line string) string {
	switch {
	case strings.Contains(line, "[E]"), strings.Contains(strings.ToLower(line), "error"):
		return "error"
	case strings.Contains(line, "[W]"), strings.Contains(strings.ToLower(line), "warn"):
		return "warning"
	case strings.Contains(line, "[D]"):
		return "debug"
	case strings.Contains(line, "[I]"):
		return "info"
	default:
		return "info"
	}
}
