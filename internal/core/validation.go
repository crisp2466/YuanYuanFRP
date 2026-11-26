package core

import (
	"errors"
	"fmt"
	"net"
	"strconv"
	"strings"
)

// ValidateProfile returns all issues found in p. An empty slice means valid.
// excludeID allows duplicate-name checks to ignore the profile being edited.
func ValidateProfile(p Profile, existing []Profile, excludeID string) []ValidationIssue {
	var issues []ValidationIssue

	name := strings.TrimSpace(p.Name)
	if name == "" {
		issues = append(issues, ValidationIssue{Field: "name", Message: "配置名称不能为空"})
	} else {
		for _, e := range existing {
			if e.ID == excludeID {
				continue
			}
			if strings.EqualFold(strings.TrimSpace(e.Name), name) {
				issues = append(issues, ValidationIssue{Field: "name", Message: "配置名称已存在"})
				break
			}
		}
	}

	addr := strings.TrimSpace(p.ServerAddr)
	if addr == "" {
		issues = append(issues, ValidationIssue{Field: "serverAddr", Message: "服务器地址不能为空"})
	} else if !validHost(addr) {
		issues = append(issues, ValidationIssue{Field: "serverAddr", Message: "服务器地址应为域名或 IP"})
	}

	if p.ServerPort < 1 || p.ServerPort > 65535 {
		issues = append(issues, ValidationIssue{Field: "serverPort", Message: "端口范围 1-65535"})
	}

	if len(p.Proxies) == 0 {
		issues = append(issues, ValidationIssue{Field: "proxies", Message: "至少添加一个隧道"})
	}

	seenNames := make(map[string]bool)
	for i, proxy := range p.Proxies {
		prefix := fmt.Sprintf("proxies[%d]", i)
		if strings.TrimSpace(proxy.Name) == "" {
			issues = append(issues, ValidationIssue{Field: prefix + ".name", Message: "隧道名称不能为空"})
		} else if seenNames[strings.ToLower(strings.TrimSpace(proxy.Name))] {
			issues = append(issues, ValidationIssue{Field: prefix + ".name", Message: "隧道名称重复"})
		} else {
			seenNames[strings.ToLower(strings.TrimSpace(proxy.Name))] = true
		}

		if !validProxyType(proxy.Type) {
			issues = append(issues, ValidationIssue{Field: prefix + ".type", Message: "隧道类型无效"})
		}

		if proxy.LocalPort < 1 || proxy.LocalPort > 65535 {
			issues = append(issues, ValidationIssue{Field: prefix + ".localPort", Message: "本地端口范围 1-65535"})
		}

		localIP := strings.TrimSpace(proxy.LocalIP)
		if localIP == "" {
			localIP = "127.0.0.1"
		}
		if net.ParseIP(localIP) == nil {
			issues = append(issues, ValidationIssue{Field: prefix + ".localIP", Message: "本地 IP 格式无效"})
		}

		switch proxy.Type {
		case ProxyTypeTCP, ProxyTypeUDP:
			if proxy.RemotePort < 1 || proxy.RemotePort > 65535 {
				issues = append(issues, ValidationIssue{Field: prefix + ".remotePort", Message: "远程端口范围 1-65535"})
			}
		case ProxyTypeHTTP, ProxyTypeHTTPS:
			if len(proxy.CustomDomains) == 0 {
				issues = append(issues, ValidationIssue{Field: prefix + ".customDomains", Message: "HTTP/HTTPS 隧道需要至少一个域名"})
			}
		}
	}

	return issues
}

func validProxyType(t ProxyType) bool {
	for _, v := range ValidProxyTypes() {
		if v == t {
			return true
		}
	}
	return false
}

func validHost(host string) bool {
	if host == "" {
		return false
	}
	if net.ParseIP(host) != nil {
		return true
	}
	if strings.ContainsAny(host, " /") {
		return false
	}
	if len(host) > 253 {
		return false
	}
	labels := strings.Split(host, ".")
	for _, label := range labels {
		if label == "" || len(label) > 63 {
			return false
		}
	}
	return true
}

// ParsePort is a small helper used by tests.
func ParsePort(s string) (int, error) {
	port, err := strconv.Atoi(strings.TrimSpace(s))
	if err != nil {
		return 0, err
	}
	if port < 1 || port > 65535 {
		return 0, errors.New("port out of range")
	}
	return port, nil
}
