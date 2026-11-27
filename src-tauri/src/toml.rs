//! frpc configuration rendering.

use std::fmt::Write as _;

use crate::types::{Profile, PROXY_TYPE_HTTP, PROXY_TYPE_HTTPS, PROXY_TYPE_TCP, PROXY_TYPE_UDP};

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
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Produces frpc-compatible TOML for a profile.
pub fn render_toml(profile: &Profile) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "serverAddr = {}", tq(&profile.server_addr));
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
        let _ = writeln!(out, "name = {}", tq(&proxy.name));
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
                    let parts: Vec<String> = proxy
                        .custom_domains
                        .iter()
                        .map(|d| tq(d.trim()))
                        .collect();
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
pub fn write_toml(profile: &Profile, dir: &std::path::Path) -> std::io::Result<String> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.toml", profile.id));
    std::fs::write(&path, render_toml(profile))?;
    Ok(path.to_string_lossy().to_string())
}
