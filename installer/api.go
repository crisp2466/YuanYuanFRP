//go:build windows

package main

import (
	"encoding/json"
	"net/http"
	"strconv"
	"strings"
	"time"
)

// API intercepts the installer's private endpoints before the asset server
// handles the request, so the UI can talk to Go without generated bindings.
//
// Every endpoint uses GET with query parameters: WebView2 forwards those
// reliably through the asset server, whereas request bodies on POST are not
// guaranteed to survive the interception layer.
func (s *Setup) API(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.HasPrefix(r.URL.Path, "/setup/") {
			next.ServeHTTP(w, r)
			return
		}
		s.route(w, r)
	})
}

func (s *Setup) route(w http.ResponseWriter, r *http.Request) {
	query := r.URL.Query()
	switch r.URL.Path {
	case "/setup/info":
		writeJSON(w, http.StatusOK, s.Info())
	case "/setup/progress":
		writeJSON(w, http.StatusOK, s.Progress())
	case "/setup/browse":
		if err := s.Browse(query.Get("dir")); err != nil {
			writeError(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		writeJSON(w, http.StatusOK, map[string]string{"status": "opening"})
	case "/setup/browse-state":
		dir, done, browsing, errText := s.BrowseState()
		writeJSON(w, http.StatusOK, map[string]any{
			"dir":      dir,
			"done":     done,
			"browsing": browsing,
			"error":    errText,
		})
	case "/setup/install":
		opts := InstallOptions{
			Dir:               query.Get("dir"),
			DesktopShortcut:   queryBool(query.Get("desktop")),
			StartMenu:         queryBool(query.Get("startmenu")),
			DefenderExclusion: queryBool(query.Get("defender")),
			LaunchAfter:       queryBool(query.Get("launch")),
		}
		if err := s.Start(opts); err != nil {
			writeError(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		writeJSON(w, http.StatusOK, map[string]string{"status": "started"})
	case "/setup/launch":
		if err := s.Launch(); err != nil {
			writeError(w, http.StatusBadRequest, map[string]string{"error": err.Error()})
			return
		}
		writeJSON(w, http.StatusOK, map[string]string{"status": "launched"})
	case "/setup/close":
		if s.Installing() {
			writeError(w, http.StatusConflict, map[string]string{"error": "安装正在进行，请稍候"})
			return
		}
		writeJSON(w, http.StatusOK, map[string]string{"status": "closing"})
		go func() {
			// Give the response a moment to flush before the window closes.
			time.Sleep(150 * time.Millisecond)
			s.Close()
		}()
	default:
		writeError(w, http.StatusNotFound, map[string]string{"error": "未知接口"})
	}
}

func queryBool(value string) bool {
	if value == "" {
		return false
	}
	parsed, err := strconv.ParseBool(value)
	if err != nil {
		return value == "1" || value == "on" || value == "yes"
	}
	return parsed
}

func writeJSON(w http.ResponseWriter, status int, payload any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(payload)
}

func writeError(w http.ResponseWriter, status int, payload map[string]string) {
	writeJSON(w, status, payload)
}
