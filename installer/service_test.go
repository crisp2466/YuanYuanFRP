//go:build windows

package main

import (
	"bytes"
	"compress/gzip"
	"path/filepath"
	"testing"
)

func TestValidateInstallDirRejectsUnsafeTargets(t *testing.T) {
	t.Setenv("USERPROFILE", `C:\Users\tester`)
	t.Setenv("SystemRoot", `C:\Windows`)

	cases := []string{
		"",
		`relative\YuanYuanFRP`,
		`C:\`,
		`C:\Windows\YuanYuanFRP`,
		`C:\Windows`,
		`C:\Users\tester`,
		`C:\Users\tester\Desktop\YuanYuanFRP`,
		`C:\Users\tester\Downloads\YuanYuanFRP`,
	}
	for _, input := range cases {
		if _, err := validateInstallDir(input); err == nil {
			t.Errorf("validateInstallDir(%q) accepted an unsafe path", input)
		}
	}
}

func TestValidateInstallDirAcceptsUserPaths(t *testing.T) {
	t.Setenv("USERPROFILE", `C:\Users\tester`)
	t.Setenv("SystemRoot", `C:\Windows`)

	cases := map[string]string{
		`D:\Apps\YuanYuanFRP`:                                `D:\Apps\YuanYuanFRP`,
		`C:\Users\tester\AppData\Local\Programs\YuanYuanFRP`: `C:\Users\tester\AppData\Local\Programs\YuanYuanFRP`,
		`D:\Apps\YuanYuanFRP\`:                               `D:\Apps\YuanYuanFRP`,
		`  D:\Apps\YuanYuanFRP  `:                            `D:\Apps\YuanYuanFRP`,
	}
	for input, want := range cases {
		got, err := validateInstallDir(input)
		if err != nil {
			t.Fatalf("validateInstallDir(%q) returned error: %v", input, err)
		}
		if got != want {
			t.Errorf("validateInstallDir(%q) = %q, want %q", input, got, want)
		}
	}
}

func TestQueryBool(t *testing.T) {
	cases := map[string]bool{
		"":      false,
		"0":     false,
		"1":     true,
		"true":  true,
		"false": false,
		"on":    true,
		"yes":   true,
	}
	for input, want := range cases {
		if got := queryBool(input); got != want {
			t.Errorf("queryBool(%q) = %v, want %v", input, got, want)
		}
	}
}

func TestExistingDirFallsBackToExistingAncestor(t *testing.T) {
	root := t.TempDir()
	missing := filepath.Join(root, "not", "created", "yet")

	if got := existingDir(missing); got != root {
		t.Errorf("existingDir(%q) = %q, want %q", missing, got, root)
	}
	if got := existingDir(root); got != root {
		t.Errorf("existingDir(%q) = %q, want %q", root, got, root)
	}
	if got := existingDir(""); got == "" {
		t.Error("existingDir(\"\") returned an empty start directory")
	}
	if got := existingDir("  "); got == "" {
		t.Error("existingDir(blank) returned an empty start directory")
	}
}

func TestGzipISizeReadsTrailer(t *testing.T) {
	var buffer bytes.Buffer
	writer := gzip.NewWriter(&buffer)
	payload := bytes.Repeat([]byte("frp"), 1000)
	if _, err := writer.Write(payload); err != nil {
		t.Fatal(err)
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}

	if got := gzipISize(buffer.Bytes()); got != int64(len(payload)) {
		t.Errorf("gzipISize() = %d, want %d", got, len(payload))
	}
	if got := gzipISize([]byte{1, 2}); got != 0 {
		t.Errorf("gzipISize(short input) = %d, want 0", got)
	}
}
