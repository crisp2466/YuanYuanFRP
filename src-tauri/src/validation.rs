//! Profile validation, mirroring the Go implementation.

use std::net::IpAddr;
use std::str::FromStr;

use crate::types::{
    valid_proxy_types, Profile, ValidationIssue, PROXY_TYPE_HTTPS, PROXY_TYPE_HTTP,
    PROXY_TYPE_TCP, PROXY_TYPE_UDP,
};

/// Returns every issue found in `profile`. `exclude_id` lets the duplicate-name
/// check ignore the profile currently being edited.
pub fn validate_profile(
    profile: &Profile,
    existing: &[Profile],
    exclude_id: &str,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    let name = profile.name.trim();
    if name.is_empty() {
        issues.push(ValidationIssue {
            field: "name".into(),
            message: "配置名称不能为空".into(),
        });
    } else {
        for other in existing {
            if other.id == exclude_id {
                continue;
            }
            if other.name.trim().eq_ignore_ascii_case(name) {
                issues.push(ValidationIssue {
                    field: "name".into(),
                    message: "配置名称已存在".into(),
                });
                break;
            }
        }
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

    // An empty proxy list is allowed: users create the profile first and add
    // tunnels afterwards. Requiring one here would deadlock the UI, because
    // tunnels can only be added to an already-saved profile.

    let mut seen: Vec<String> = Vec::new();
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
        } else {
            let lower = proxy_name.to_lowercase();
            if seen.contains(&lower) {
                issues.push(ValidationIssue {
                    field: format!("{}.name", prefix),
                    message: "隧道名称重复".into(),
                });
            } else {
                seen.push(lower);
            }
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

        let mut local_ip = proxy.local_ip.trim();
        if local_ip.is_empty() {
            local_ip = "127.0.0.1";
        }
        if IpAddr::from_str(local_ip).is_err() {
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
                }
            }
            PROXY_TYPE_HTTP | PROXY_TYPE_HTTPS => {
                if proxy.custom_domains.is_empty() {
                    issues.push(ValidationIssue {
                        field: format!("{}.customDomains", prefix),
                        message: "HTTP/HTTPS 隧道需要至少一个域名".into(),
                    });
                }
            }
            _ => {}
        }
    }

    issues
}

fn valid_host(host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    if IpAddr::from_str(host).is_ok() {
        return true;
    }
    if host.contains(' ') || host.contains('/') {
        return false;
    }
    if host.len() > 253 {
        return false;
    }
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
    }
    true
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
            token: "t".into(),
            proxies: vec![ProxyConfig {
                id: "x".into(),
                name: "ssh".into(),
                proxy_type: "tcp".into(),
                local_ip: "127.0.0.1".into(),
                local_port: 22,
                remote_port: 6022,
                custom_domains: vec![],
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
        let mut other = base_profile();
        other.id = "p2".into();
        let issues = validate_profile(&p, &[other], "p1");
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
    fn http_requires_domain() {
        let mut p = base_profile();
        p.proxies[0].proxy_type = "http".into();
        let issues = validate_profile(&p, &[], "");
        assert!(issues.iter().any(|i| i.field.ends_with("customDomains")));
    }
}
