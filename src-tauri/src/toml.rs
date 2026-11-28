//! frpc configuration rendering.

use std::fmt::Write as _;
use std::io;
use std::path::Path;

use crate::store::atomic_write;
use crate::types::{Profile, PROXY_TYPE_HTTP, PROXY_TYPE_HTTPS, PROXY_TYPE_TCP, PROXY_TYPE_UDP};
use crate::validation::valid_profile_id;

/// Escapes a string for TOML basic strings.
fn tq(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Produces frpc-compatible TOML for a profile.
pub fn render_toml(profile: &Profile) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "serverAddr = {}", tq(profile.server_addr.trim()));
    let _ = writeln!(out, "serverPort = {}", profile.server_port);
    let _ = writeln!(out, "auth.method = \"token\"");
    let _ = writeln!(out, "auth.token = {}", tq(&profile.token));
    // frpc colourises its console output; the log panel renders plain text.
    let _ = writeln!(out, "log.level = \"info\"");
    let _ = writeln!(out, "log.disablePrintColor = true\n");

    for proxy in &profile.proxies {
        // Disabled tunnels stay in the profile but are never published.
        if proxy.disabled {
            continue;
        }
        out.push_str("[[proxies]]\n");
        let _ = writeln!(out, "name = {}", tq(proxy.name.trim()));
        let _ = writeln!(out, "type = {}", tq(&proxy.proxy_type));

        let mut local_ip = proxy.local_ip.trim();
        if local_ip.is_empty() {
            local_ip = "127.0.0.1";
        }
        let _ = writeln!(out, "localIP = {}", tq(local_ip));
        let _ = writeln!(out, "localPort = {}", proxy.local_port);

        match proxy.proxy_type.as_str() {
            PROXY_TYPE_TCP | PROXY_TYPE_UDP => {
                let _ = writeln!(out, "remotePort = {}", proxy.remote_port);
            }
            PROXY_TYPE_HTTP | PROXY_TYPE_HTTPS => {
                if !proxy.custom_domains.is_empty() {
                    let parts: Vec<String> =
                        proxy.custom_domains.iter().map(|d| tq(d.trim())).collect();
                    let _ = writeln!(out, "customDomains = [{}]", parts.join(", "));
                }
            }
            _ => {}
        }
        out.push('\n');
    }
    out
}

/// Writes the rendered config for `profile` into `dir` and returns its path.
pub fn write_toml(profile: &Profile, dir: &Path) -> io::Result<String> {
    if !valid_profile_id(&profile.id) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "配置标识无效"));
    }
    let path = dir.join(format!("{}.toml", profile.id));
    atomic_write(&path, render_toml(profile).as_bytes())?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProxyConfig;

    #[test]
    fn renders_escaped_values_and_only_enabled_proxies() {
        let profile = Profile {
            server_addr: " example.test ".into(),
            public_host: "public.example.test".into(),
            token: "a\"\\\u{0000}\u{007f}\n".into(),
            proxies: vec![
                ProxyConfig {
                    name: " web ".into(),
                    proxy_type: PROXY_TYPE_HTTP.into(),
                    custom_domains: vec![" *.example.test ".into()],
                    ..ProxyConfig::default()
                },
                ProxyConfig {
                    name: "disabled".into(),
                    disabled: true,
                    ..ProxyConfig::default()
                },
            ],
            ..Profile::default()
        };

        let rendered = render_toml(&profile);
        assert!(rendered.contains(r#"serverAddr = "example.test""#));
        assert!(!rendered.contains("public.example.test"));
        assert!(rendered.contains(r#"auth.token = "a\"\\\u0000\u007F\n""#));
        assert!(rendered.contains(r#"name = "web""#));
        assert!(rendered.contains(r#"localIP = "127.0.0.1""#));
        assert!(rendered.contains(r#"customDomains = ["*.example.test"]"#));
        assert_eq!(rendered.matches("[[proxies]]").count(), 1);
    }

    #[test]
    fn invalid_identifier_cannot_be_written_as_a_config_filename() {
        let profile = Profile {
            id: "NUL".into(),
            ..Profile::default()
        };
        let result = write_toml(&profile, &std::env::temp_dir());
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
}
