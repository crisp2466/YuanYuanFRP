package core

import (
	"strings"
	"testing"
)

func validProfile() Profile {
	return Profile{
		ID:         "p1",
		Name:       "Home",
		ServerAddr: "frp.example.com",
		ServerPort: 7000,
		Token:      "secret",
		Proxies: []ProxyConfig{
			{
				ID:         "x1",
				Name:       "web",
				Type:       ProxyTypeTCP,
				LocalIP:    "127.0.0.1",
				LocalPort:  8080,
				RemotePort: 6000,
			},
		},
	}
}

func TestValidateProfile_Valid(t *testing.T) {
	if issues := ValidateProfile(validProfile(), nil, "p1"); len(issues) != 0 {
		t.Fatalf("expected no issues, got %+v", issues)
	}
}

func TestValidateProfile_Invalid(t *testing.T) {
	p := validProfile()
	p.ServerAddr = "bad host"
	p.ServerPort = 0
	p.Proxies[0].Name = ""
	p.Proxies = append(p.Proxies, ProxyConfig{Type: ProxyTypeHTTP, LocalPort: 80})
	issues := ValidateProfile(p, nil, "p1")
	if len(issues) < 4 {
		t.Fatalf("expected at least 4 issues, got %+v", issues)
	}
}

func TestRenderTOML_TCPAndHTTP(t *testing.T) {
	p := validProfile()
	p.Proxies = append(p.Proxies, ProxyConfig{
		ID:            "x2",
		Name:          "site",
		Type:          ProxyTypeHTTP,
		LocalPort:     80,
		CustomDomains: []string{"a.com", "b.com"},
	})
	out := RenderTOML(p)
	if !strings.Contains(out, `serverAddr = "frp.example.com"`) {
		t.Error("missing serverAddr")
	}
	if !strings.Contains(out, "remotePort = 6000") {
		t.Error("missing tcp remotePort")
	}
	if !strings.Contains(out, `customDomains = ["a.com", "b.com"]`) {
		t.Error("missing http customDomains")
	}
}

func TestStore_Roundtrip(t *testing.T) {
	store, err := NewStore(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	saved, err := store.SaveProfile(validProfile())
	if err != nil {
		t.Fatal(err)
	}
	if saved.ID == "" {
		t.Fatal("id not set")
	}
	if store.FindProfile(saved.ID) == nil {
		t.Fatal("profile missing after save")
	}
	if err := store.SetActiveProfile(saved.ID); err != nil {
		t.Fatal(err)
	}
	if store.ActiveProfileID() != saved.ID {
		t.Fatal("active id not persisted")
	}
	clone, err := store.DuplicateProfile(saved.ID)
	if err != nil {
		t.Fatal(err)
	}
	if clone.ID == saved.ID || !strings.Contains(clone.Name, "副本") {
		t.Fatalf("unexpected clone %+v", clone)
	}
	if err := store.DeleteProfile(saved.ID); err == nil {
		t.Fatal("expected error deleting active profile")
	}
	if err := store.SetActiveProfile(""); err != nil {
		t.Fatal(err)
	}
	if err := store.DeleteProfile(saved.ID); err != nil {
		t.Fatalf("delete after clearing active: %v", err)
	}
}
