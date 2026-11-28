//! Profile validation for both the editor and the frpc process.

use std::collections::HashSet;
use std::net::IpAddr;

use crate::types::{
    valid_proxy_types, Profile, ValidationIssue, PROXY_TYPE_HTTP, PROXY_TYPE_HTTPS, PROXY_TYPE_TCP,
    PROXY_TYPE_UDP,
};

/// Returns every issue found in `profile`. `exclude_id` lets the duplicate-name
/// check ignore the profile currently being edited.
pub fn validate_profile(
    profile: &Profile,
    existing: &[Profile],
    exclude_id: &str,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    if !profile.id.is_empty() && !valid_profile_id(&profile.id) {
        issues.push(ValidationIssue {
            field: "id".into(),
            message: "配置标识无效".into(),
        });
    }

    let name = profile.name.trim();
    if name.is_empty() {
        issues.push(ValidationIssue {
            field: "name".into(),
            message: "配置名称不能为空".into(),
        });
    } else if existing.iter().any(|other| {
        (exclude_id.is_empty() || other.id != exclude_id)
            && other.name.trim().eq_ignore_ascii_case(name)
    }) {
        issues.push(ValidationIssue {
            field: "name".into(),
            message: "配置名称已存在".into(),
        });
    }

    let addr = profile.server_addr.trim();
    if addr.is_empty() {
        issues.push(ValidationIssue {
            field: "serverAddr".into(),
            message: "服务器地址不能为空".into(),
        });
    } else if !valid_host(addr) {
        issues.push(ValidationIssue {
            field: "serverAddr".into(),
            message: "服务器地址应为域名或 IP".into(),
        });
    }

    if profile.server_port < 1 {
        issues.push(ValidationIssue {
            field: "serverPort".into(),
            message: "端口范围 1-65535".into(),
        });
    }
    let public_host = profile.public_host.trim();
    if !public_host.is_empty() && !valid_host(public_host) {
        issues.push(ValidationIssue {
            field: "publicHost".into(),
            message: "访问地址应为域名或 IP，且无需填写端口。".into(),
        });
    }

    // An empty proxy list is allowed: users create the profile first and add
    // tunnels afterwards. Requiring one here would deadlock the UI, because
    // tunnels can only be added to an already-saved profile.

    let mut names = HashSet::new();
    let mut remote_ports = HashSet::new();
    let mut domains = HashSet::new();
    for (i, proxy) in profile.proxies.iter().enumerate() {
        // Disabled tunnels are not part of the generated config, so their
        // fields (and names) do not need to be valid.
        if proxy.disabled {
            continue;
        }
        let prefix = format!("proxies[{}]", i);

        let proxy_name = proxy.name.trim();
        if proxy_name.is_empty() {
            issues.push(ValidationIssue {
                field: format!("{}.name", prefix),
                message: "隧道名称不能为空".into(),
            });
        } else if !names.insert(proxy_name.to_lowercase()) {
            issues.push(ValidationIssue {
                field: format!("{}.name", prefix),
                message: "隧道名称重复".into(),
            });
        }

        if !valid_proxy_types().contains(&proxy.proxy_type.as_str()) {
            issues.push(ValidationIssue {
                field: format!("{}.type", prefix),
                message: "隧道类型无效".into(),
            });
        }

        if proxy.local_port < 1 {
            issues.push(ValidationIssue {
                field: format!("{}.localPort", prefix),
                message: "本地端口范围 1-65535".into(),
            });
        }

        let local_ip = proxy.local_ip.trim();
        if !local_ip.is_empty() && local_ip.parse::<IpAddr>().is_err() {
            issues.push(ValidationIssue {
                field: format!("{}.localIP", prefix),
                message: "本地 IP 格式无效".into(),
            });
        }

        match proxy.proxy_type.as_str() {
            PROXY_TYPE_TCP | PROXY_TYPE_UDP => {
                if proxy.remote_port < 1 {
                    issues.push(ValidationIssue {
                        field: format!("{}.remotePort", prefix),
                        message: "远程端口范围 1-65535".into(),
                    });
                } else if !remote_ports.insert((proxy.proxy_type.as_str(), proxy.remote_port)) {
                    issues.push(ValidationIssue {
                        field: format!("{}.remotePort", prefix),
                        message: "同类型隧道的远程端口不能重复".into(),
                    });
                }
            }
            PROXY_TYPE_HTTP | PROXY_TYPE_HTTPS => {
                if proxy.custom_domains.is_empty() {
                    issues.push(ValidationIssue {
                        field: format!("{}.customDomains", prefix),
                        message: "HTTP/HTTPS 隧道需要至少一个域名".into(),
                    });
                } else {
                    let mut invalid = false;
                    let mut duplicate = false;
                    for domain in &proxy.custom_domains {
                        let domain = domain.trim();
                        if !valid_custom_domain(domain) {
                            invalid = true;
                        } else if !domains
                            .insert((proxy.proxy_type.as_str(), domain.to_ascii_lowercase()))
                        {
                            duplicate = true;
                        }
                    }
                    if invalid || duplicate {
                        issues.push(ValidationIssue {
                            field: format!("{}.customDomains", prefix),
                            message: if invalid {
                                "自定义域名格式无效".into()
                            } else {
                                "同类型隧道的自定义域名不能重复".into()
                            },
                        });
                    }
                }
            }
            _ => {}
        }
    }

    issues
}

fn valid_host(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok() || valid_dns_name(host)
}

fn valid_dns_name(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn valid_custom_domain(domain: &str) -> bool {
    match domain.strip_prefix("*.") {
        Some(suffix) => valid_dns_name(suffix),
        None => domain == "*" || valid_host(domain),
    }
}

/// Profile identifiers also serve as file names on Windows and Unix.
pub(crate) fn valid_profile_id(id: &str) -> bool {
    if id.is_empty()
        || id.len() > 120
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return false;
    }

    let id = id.to_ascii_uppercase();
    !matches!(id.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !id
            .strip_prefix("COM")
            .or_else(|| id.strip_prefix("LPT"))
            .is_some_and(|suffix| matches!(suffix.as_bytes(), [b'1'..=b'9']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProxyConfig;

    fn base_profile() -> Profile {
        Profile {
            id: "p1".into(),
            name: "家庭".into(),
            server_addr: "frp.example.com".into(),
            server_port: 7000,
            public_host: String::new(),
            token: "t".into(),
            proxies: vec![ProxyConfig {
                id: "x".into(),
                name: "ssh".into(),
                proxy_type: "tcp".into(),
                local_ip: "127.0.0.1".into(),
                local_port: 22,
                remote_port: 6022,
                custom_domains: vec![],
                disabled: false,
            }],
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn accepts_valid_profile() {
        let p = base_profile();
        assert!(validate_profile(&p, &[], "").is_empty());
    }

    #[test]
    fn rejects_duplicate_names() {
        let p = base_profile();
        let issues = validate_profile(&p, std::slice::from_ref(&p), "p1");
        assert!(issues.is_empty(), "self should be excluded");

        let mut other2 = base_profile();
        other2.id = "p3".into();
        let issues = validate_profile(&p, &[other2], "");
        assert!(issues.iter().any(|i| i.field == "name"));
    }

    #[test]
    fn rejects_bad_address() {
        let mut p = base_profile();
        p.server_addr = "bad host".into();
        let issues = validate_profile(&p, &[], "");
        assert!(issues.iter().any(|i| i.field == "serverAddr"));
    }

    #[test]
    fn validates_the_optional_access_host_separately_from_the_server() {
        let mut profile = base_profile();
        for host in ["", " public.example.com ", "203.0.113.7", "2001:db8::7"] {
            profile.public_host = host.into();
            assert!(validate_profile(&profile, &[], "").is_empty(), "{host}");
        }
        profile.public_host = "https://public.example.com:8443".into();
        let issues = validate_profile(&profile, &[], "");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].field, "publicHost");
    }

    #[test]
    fn http_requires_domain() {
        let mut p = base_profile();
        p.proxies[0].proxy_type = "http".into();
        let issues = validate_profile(&p, &[], "");
        assert!(issues.iter().any(|i| i.field.ends_with("customDomains")));
    }

    #[test]
    fn validates_hostnames_and_ipv6_without_accepting_ports_or_urls() {
        for host in ["frp.example.com.", "localhost", "127.0.0.1", "::1"] {
            assert!(valid_host(host), "{host}");
        }
        for host in [
            "-example.test",
            "example.test:7000",
            "example..test",
            "example.test\tname",
            "https://example.test",
        ] {
            assert!(!valid_host(host), "{host}");
        }
    }

    #[test]
    fn validates_domains_and_finds_route_conflicts_by_protocol() {
        let mut profile = base_profile();
        let first = &mut profile.proxies[0];
        first.proxy_type = PROXY_TYPE_HTTP.into();
        first.custom_domains = vec!["  *.Example.TEST  ".into()];
        let mut other = first.clone();
        other.name = "site".into();
        other.custom_domains = vec!["*.example.test".into()];
        other.proxy_type = PROXY_TYPE_HTTPS.into();
        profile.proxies.push(other);

        assert!(validate_profile(&profile, &[], "").is_empty());

        profile.proxies[1].proxy_type = PROXY_TYPE_HTTP.into();
        let issues = validate_profile(&profile, &[], "");
        assert!(issues
            .iter()
            .any(|issue| issue.field == "proxies[1].customDomains"));

        profile.proxies[1].custom_domains = vec!["".into(), "https://example.test".into()];
        let issues = validate_profile(&profile, &[], "");
        assert!(issues
            .iter()
            .any(|issue| issue.field == "proxies[1].customDomains"));

        profile.proxies[1].disabled = true;
        assert!(validate_profile(&profile, &[], "").is_empty());
    }

    #[test]
    fn finds_duplicate_remote_ports_only_within_the_same_protocol() {
        let mut profile = base_profile();
        let mut other = profile.proxies[0].clone();
        other.name = "alternative".into();
        other.proxy_type = PROXY_TYPE_UDP.into();
        profile.proxies.push(other);
        assert!(validate_profile(&profile, &[], "").is_empty());

        profile.proxies[1].proxy_type = PROXY_TYPE_TCP.into();
        let issues = validate_profile(&profile, &[], "");
        assert!(issues
            .iter()
            .any(|issue| issue.field == "proxies[1].remotePort"));
    }
}
