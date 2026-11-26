package core

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

// Store persists profiles and settings under the user config directory.
type Store struct {
	mu              sync.RWMutex
	dir             string
	profiles        []Profile
	settings        Settings
	activeProfileID string
}

// NewStore loads data from dir, creating it when missing.
func NewStore(dir string) (*Store, error) {
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return nil, fmt.Errorf("create config dir: %w", err)
	}
	s := &Store{
		dir:      dir,
		settings: DefaultSettings(),
	}
	if err := s.load(); err != nil {
		return nil, err
	}
	return s, nil
}

func (s *Store) load() error {
	profilesPath := filepath.Join(s.dir, "profiles.json")
	if data, err := os.ReadFile(profilesPath); err == nil && len(data) > 0 {
		if err := json.Unmarshal(data, &s.profiles); err != nil {
			return fmt.Errorf("parse profiles.json: %w", err)
		}
	} else if err != nil && !os.IsNotExist(err) {
		return fmt.Errorf("read profiles.json: %w", err)
	}

	settingsPath := filepath.Join(s.dir, "settings.json")
	if data, err := os.ReadFile(settingsPath); err == nil && len(data) > 0 {
		if err := json.Unmarshal(data, &s.settings); err != nil {
			return fmt.Errorf("parse settings.json: %w", err)
		}
	} else if err != nil && !os.IsNotExist(err) {
		return fmt.Errorf("read settings.json: %w", err)
	}
	if s.settings.Language == "" {
		s.settings.Language = DefaultSettings().Language
	}
	if s.settings.Theme == "" {
		s.settings.Theme = DefaultSettings().Theme
	}

	activePath := filepath.Join(s.dir, "active.json")
	if data, err := os.ReadFile(activePath); err == nil && len(data) > 0 {
		var active struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(data, &active); err == nil {
			s.activeProfileID = active.ID
		}
	}
	if s.activeProfileID != "" && s.FindProfile(s.activeProfileID) == nil {
		s.activeProfileID = ""
	}
	return nil
}

// Dir returns the configured config directory.
func (s *Store) Dir() string { return s.dir }

// Profiles returns a defensive copy.
func (s *Store) Profiles() []Profile {
	s.mu.RLock()
	defer s.mu.RUnlock()
	out := make([]Profile, len(s.profiles))
	copy(out, s.profiles)
	return out
}

// Settings returns the current settings.
func (s *Store) Settings() Settings {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.settings
}

// ActiveProfileID returns the selected profile id.
func (s *Store) ActiveProfileID() string {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.activeProfileID
}

// FindProfile returns a profile by id or nil.
func (s *Store) FindProfile(id string) *Profile {
	s.mu.RLock()
	defer s.mu.RUnlock()
	for i := range s.profiles {
		if s.profiles[i].ID == id {
			p := s.profiles[i]
			return &p
		}
	}
	return nil
}

// ActiveProfile returns the active profile, or nil.
func (s *Store) ActiveProfile() *Profile {
	return s.FindProfile(s.ActiveProfileID())
}

// SaveProfile creates or updates p. Empty ID means create.
func (s *Store) SaveProfile(p Profile) (Profile, error) {
	if err := validateProfileNameBasic(p.Name); err != nil {
		return p, err
	}
	now := time.Now().UTC().Format(time.RFC3339)
	p.UpdatedAt = now
	p.Name = strings.TrimSpace(p.Name)
	p.ServerAddr = strings.TrimSpace(p.ServerAddr)
	for i := range p.Proxies {
		if p.Proxies[i].ID == "" {
			p.Proxies[i].ID = NewID()
		}
		if p.Proxies[i].LocalIP == "" {
			p.Proxies[i].LocalIP = "127.0.0.1"
		}
	}

	s.mu.Lock()
	defer s.mu.Unlock()
	if p.ID == "" {
		p.ID = NewID()
		p.CreatedAt = now
		s.profiles = append(s.profiles, p)
	} else {
		found := false
		for i := range s.profiles {
			if s.profiles[i].ID == p.ID {
				p.CreatedAt = s.profiles[i].CreatedAt
				if p.CreatedAt == "" {
					p.CreatedAt = now
				}
				s.profiles[i] = p
				found = true
				break
			}
		}
		if !found {
			p.CreatedAt = now
			s.profiles = append(s.profiles, p)
		}
	}
	if err := s.persistProfiles(); err != nil {
		return p, err
	}
	return p, nil
}

// DeleteProfile removes a profile. It refuses to remove the active profile.
func (s *Store) DeleteProfile(id string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if id == s.activeProfileID {
		return errors.New("无法删除正在使用的配置，请先切换或停止运行")
	}
	found := false
	out := s.profiles[:0]
	for _, p := range s.profiles {
		if p.ID == id {
			found = true
			continue
		}
		out = append(out, p)
	}
	if !found {
		return errors.New("配置不存在")
	}
	s.profiles = out
	return s.persistProfiles()
}

// DuplicateProfile copies an existing profile with a new id and proxy ids.
func (s *Store) DuplicateProfile(id string) (Profile, error) {
	src := s.FindProfile(id)
	if src == nil {
		return Profile{}, errors.New("配置不存在")
	}
	clone := *src
	clone.ID = NewID()
	clone.Name = uniqueCopyName(s.Profiles(), clone.Name)
	clone.CreatedAt = time.Now().UTC().Format(time.RFC3339)
	clone.UpdatedAt = clone.CreatedAt
	clone.Proxies = make([]ProxyConfig, len(src.Proxies))
	for i, pr := range src.Proxies {
		pr.ID = NewID()
		clone.Proxies[i] = pr
	}
	return s.SaveProfile(clone)
}

// SetActiveProfile changes the active profile id and persists it.
func (s *Store) SetActiveProfile(id string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if id != "" {
		found := false
		for _, p := range s.profiles {
			if p.ID == id {
				found = true
				break
			}
		}
		if !found {
			return errors.New("配置不存在")
		}
	}
	s.activeProfileID = id
	path := filepath.Join(s.dir, "active.json")
	data, err := json.MarshalIndent(struct {
		ID string `json:"id"`
	}{ID: id}, "", "  ")
	if err != nil {
		return err
	}
	return atomicWrite(path, data, 0o600)
}

// UpdateSettings persists settings.
func (s *Store) UpdateSettings(settings Settings) error {
	if settings.Language == "" {
		settings.Language = DefaultSettings().Language
	}
	if settings.Theme == "" {
		settings.Theme = DefaultSettings().Theme
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.settings = settings
	path := filepath.Join(s.dir, "settings.json")
	data, err := json.MarshalIndent(settings, "", "  ")
	if err != nil {
		return err
	}
	return atomicWrite(path, data, 0o600)
}

func (s *Store) persistProfiles() error {
	path := filepath.Join(s.dir, "profiles.json")
	data, err := json.MarshalIndent(s.profiles, "", "  ")
	if err != nil {
		return err
	}
	return atomicWrite(path, data, 0o600)
}

func atomicWrite(path string, data []byte, mode os.FileMode) error {
	dir := filepath.Dir(path)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return err
	}
	tmp, err := os.CreateTemp(dir, ".tmp-*")
	if err != nil {
		return err
	}
	tmpName := tmp.Name()
	if _, err := tmp.Write(data); err != nil {
		tmp.Close()
		os.Remove(tmpName)
		return err
	}
	if err := tmp.Sync(); err != nil {
		tmp.Close()
		os.Remove(tmpName)
		return err
	}
	if err := tmp.Close(); err != nil {
		os.Remove(tmpName)
		return err
	}
	if err := os.Chmod(tmpName, mode); err != nil {
		os.Remove(tmpName)
		return err
	}
	return os.Rename(tmpName, path)
}

func validateProfileNameBasic(name string) error {
	if strings.TrimSpace(name) == "" {
		return errors.New("配置名称不能为空")
	}
	return nil
}

func uniqueCopyName(profiles []Profile, base string) string {
	name := base + " 副本"
	for i := 1; ; i++ {
		conflict := false
		for _, p := range profiles {
			if p.Name == name {
				conflict = true
				break
			}
		}
		if !conflict {
			return name
		}
		name = fmt.Sprintf("%s 副本 %d", base, i)
	}
}
