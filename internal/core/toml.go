package core

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// RenderTOML produces frpc-compatible TOML for a profile.
func RenderTOML(p Profile) string {
	var b strings.Builder
	fmt.Fprintf(&b, "serverAddr = %q\n", p.ServerAddr)
	fmt.Fprintf(&b, "serverPort = %d\n", p.ServerPort)
	fmt.Fprintf(&b, "auth.method = \"token\"\n")
	fmt.Fprintf(&b, "auth.token = %q\n", p.Token)
	b.WriteString("log.level = \"info\"\n\n")
	for _, proxy := range p.Proxies {
		b.WriteString("[[proxies]]\n")
		fmt.Fprintf(&b, "name = %q\n", proxy.Name)
		fmt.Fprintf(&b, "type = %q\n", string(proxy.Type))
		localIP := strings.TrimSpace(proxy.LocalIP)
		if localIP == "" {
			localIP = "127.0.0.1"
		}
		fmt.Fprintf(&b, "localIP = %q\n", localIP)
		fmt.Fprintf(&b, "localPort = %d\n", proxy.LocalPort)
		switch proxy.Type {
		case ProxyTypeTCP, ProxyTypeUDP:
			fmt.Fprintf(&b, "remotePort = %d\n", proxy.RemotePort)
		case ProxyTypeHTTP, ProxyTypeHTTPS:
			if len(proxy.CustomDomains) > 0 {
				parts := make([]string, len(proxy.CustomDomains))
				for i, d := range proxy.CustomDomains {
					parts[i] = fmt.Sprintf("%q", strings.TrimSpace(d))
				}
				fmt.Fprintf(&b, "customDomains = [%s]\n", strings.Join(parts, ", "))
			}
		}
		b.WriteByte('\n')
	}
	return b.String()
}

// WriteTOML writes the rendered config for p into dir and returns its path.
func WriteTOML(p Profile, dir string) (string, error) {
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return "", err
	}
	path := filepath.Join(dir, p.ID+".toml")
	data := []byte(RenderTOML(p))
	if err := atomicWrite(path, data, 0o600); err != nil {
		return "", err
	}
	return path, nil
}
