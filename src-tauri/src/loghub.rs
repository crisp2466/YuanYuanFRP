//! A bounded log history with batched delivery to the UI.

use std::collections::VecDeque;
use std::iter::Peekable;
use std::str::Chars;
use std::sync::{Arc, Mutex};

use crate::store::now_rfc3339;
use crate::types::{LogEntry, Profile};

const MAX_MESSAGE_BYTES: usize = 16 * 1024;

/// Origin of a log line, so the UI can filter by profile and by tunnel.
#[derive(Clone, Default)]
pub struct LogSource {
    pub profile_id: Arc<str>,
    pub profile_name: Arc<str>,
    tunnels: Arc<[String]>,
}

impl LogSource {
    pub fn for_profile(profile: &Profile) -> Self {
        Self {
            profile_id: Arc::from(profile.id.as_str()),
            profile_name: Arc::from(profile.name.as_str()),
            tunnels: profile
                .proxies
                .iter()
                .filter(|proxy| !proxy.disabled && !proxy.name.trim().is_empty())
                .map(|proxy| proxy.name.trim().to_string())
                .collect(),
        }
    }
}

pub struct LogHub {
    cap: usize,
    inner: Mutex<Inner>,
}

struct Inner {
    entries: VecDeque<LogEntry>,
    last_id: i64,
    delivered_through: i64,
}

impl LogHub {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            inner: Mutex::new(Inner {
                entries: VecDeque::with_capacity(cap.min(1024)),
                last_id: 0,
                delivered_through: 0,
            }),
        }
    }

    pub fn add_with_level(&self, level: &str, line: &str) {
        self.append(normalize_level(level), sanitize(line), "", "", "app");
    }

    /// An application message about one profile, prefixed like frpc output.
    pub fn add_profile_line(&self, level: &str, line: &str, source: &LogSource) {
        let message = prefixed(sanitize(line), &source.profile_name);
        self.append(
            normalize_level(level),
            message,
            &source.profile_id,
            "",
            "app",
        );
    }

    pub fn add_frpc_line(&self, line: &str, token: &str, is_stderr: bool, source: &LogSource) {
        let line = sanitize(line);
        if line.trim().is_empty() {
            return;
        }
        let level = frpc_level(&line, is_stderr);
        let tunnel = match_tunnel(&line, &source.tunnels);
        let mut line = prefixed(line, &source.profile_name);
        if !token.is_empty() {
            // Match the token in the same display form as the incoming line.
            let display_token = sanitize(token);
            if !display_token.is_empty() {
                line = redact(&line, &display_token);
            }
        }
        self.append(level, line, &source.profile_id, tunnel, "frpc");
    }

    fn append(
        &self,
        level: &str,
        mut message: String,
        profile_id: &str,
        tunnel: &str,
        source: &str,
    ) {
        if message.trim().is_empty() {
            return;
        }
        if message.len() > MAX_MESSAGE_BYTES {
            let mut end = MAX_MESSAGE_BYTES - '…'.len_utf8();
            while !message.is_char_boundary(end) {
                end -= 1;
            }
            message.truncate(end);
            message.push('…');
            message.shrink_to_fit();
        }
        if let Ok(mut inner) = self.inner.lock() {
            inner.last_id += 1;
            let id = inner.last_id;
            inner.entries.push_back(LogEntry {
                id,
                time: now_rfc3339(),
                level: level.to_string(),
                message,
                profile_id: profile_id.to_string(),
                tunnel: tunnel.to_string(),
                source: source.to_string(),
            });
            if inner.entries.len() > self.cap {
                inner.entries.pop_front();
            }
        }
    }

    /// The newest entry ID, so a caller can mark where a process started.
    pub fn last_id(&self) -> i64 {
        self.inner.lock().map(|inner| inner.last_id).unwrap_or(0)
    }

    /// The most recent frpc output line for a profile, without its display
    /// prefix. `after_id` limits the result to the current process run.
    pub fn last_frpc_line(
        &self,
        profile_id: &str,
        profile_name: &str,
        after_id: i64,
    ) -> Option<String> {
        let inner = self.inner.lock().ok()?;
        let prefix = if profile_name.is_empty() {
            String::new()
        } else {
            format!("[{}] ", sanitize(profile_name))
        };
        inner
            .entries
            .iter()
            .rev()
            .find(|entry| {
                entry.id > after_id && entry.profile_id == profile_id && entry.source == "frpc"
            })
            .map(|entry| {
                entry
                    .message
                    .strip_prefix(&prefix)
                    .unwrap_or(&entry.message)
                    .to_string()
            })
    }

    pub fn history(&self) -> Vec<LogEntry> {
        self.inner
            .lock()
            .map(|inner| inner.entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Returns the last cleared ID so the UI can ignore in-flight old batches.
    pub fn clear(&self) -> i64 {
        let Ok(mut inner) = self.inner.lock() else {
            return 0;
        };
        inner.entries.clear();
        inner.delivered_through = inner.last_id;
        inner.last_id
    }

    /// Delivers the range still in the history ring since the previous batch.
    pub fn take_batch(&self) -> Vec<LogEntry> {
        let Ok(mut inner) = self.inner.lock() else {
            return Vec::new();
        };
        if inner.delivered_through == inner.last_id {
            return Vec::new();
        }
        let batch = inner
            .entries
            .iter()
            .filter(|entry| entry.id > inner.delivered_through)
            .cloned()
            .collect();
        inner.delivered_through = inner.last_id;
        batch
    }
}

/// Produces one printable line and removes styling, OSC hyperlinks, and other
/// terminal controls before the message reaches the application or an export.
fn sanitize(input: &str) -> String {
    let input = input.trim_end_matches(['\r', '\n']);
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\u{1b}' => match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    skip_csi(&mut chars);
                }
                Some(']') => {
                    chars.next();
                    skip_control_string(&mut chars);
                }
                Some('P' | 'X' | '^' | '_') => {
                    chars.next();
                    skip_control_string(&mut chars);
                }
                Some('\u{20}'..='\u{2f}' | '\u{40}'..='\u{5f}') => {
                    skip_escape(&mut chars);
                }
                _ => {}
            },
            '\u{9b}' => skip_csi(&mut chars),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => {
                skip_control_string(&mut chars);
            }
            '\r' | '\n' | '\t' | '\u{2028}' | '\u{2029}' => out.push(' '),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {}
            ch if ch.is_control() => {}
            ch => out.push(ch),
        }
    }
    out
}

fn skip_csi(chars: &mut Peekable<Chars<'_>>) {
    while chars
        .next_if(|ch| matches!(ch, '\u{20}'..='\u{3f}'))
        .is_some()
    {}
    chars.next_if(|ch| matches!(ch, '\u{40}'..='\u{7e}'));
}

fn skip_escape(chars: &mut Peekable<Chars<'_>>) {
    while chars
        .next_if(|ch| matches!(ch, '\u{20}'..='\u{2f}'))
        .is_some()
    {}
    chars.next_if(|ch| matches!(ch, '\u{30}'..='\u{7e}'));
}

fn skip_control_string(chars: &mut Peekable<Chars<'_>>) {
    while let Some(ch) = chars.next() {
        if matches!(ch, '\u{7}' | '\u{9c}') || (ch == '\u{1b}' && chars.next_if_eq(&'\\').is_some())
        {
            break;
        }
    }
}

fn normalize_level(level: &str) -> &'static str {
    match level {
        "error" => "error",
        "warning" | "warn" => "warning",
        "debug" | "trace" => "debug",
        _ => "info",
    }
}

/// Replaces standalone token occurrences only. A plain substring replacement
/// mangles words such as `loginFailExit` when the token is one character.
fn redact(line: &str, token: &str) -> String {
    let boundary = |ch: Option<char>| ch.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(index) = rest.find(token) {
        let before = rest[..index].chars().next_back();
        let after = rest[index + token.len()..].chars().next();
        if boundary(before) && boundary(after) {
            out.push_str(&rest[..index]);
            out.push_str("[REDACTED]");
            rest = &rest[index + token.len()..];
        } else {
            let ch = rest[index..].chars().next().unwrap_or_default();
            out.push_str(&rest[..index + ch.len_utf8()]);
            rest = &rest[index + ch.len_utf8()..];
        }
    }
    out.push_str(rest);
    out
}

fn prefixed(line: String, profile_name: &str) -> String {
    let name = sanitize(profile_name);
    if name.is_empty() {
        line
    } else {
        format!("[{name}] {line}")
    }
}

/// frpc writes `date time [level] [caller.go:line] [runID] [tunnel] message`.
fn match_tunnel<'a>(line: &str, tunnels: &'a [String]) -> &'a str {
    let mut fields = line.splitn(5, ' ');
    let (Some(level), Some(caller), Some(context)) = (fields.nth(2), fields.next(), fields.next())
    else {
        return "";
    };
    if !matches!(level, "[E]" | "[W]" | "[I]" | "[D]" | "[T]")
        || !caller.starts_with('[')
        || !caller.ends_with(']')
    {
        return "";
    }

    let Some((run_id, rest)) = context.strip_prefix('[').and_then(|s| s.split_once("] ")) else {
        return "";
    };
    let scoped = if run_id.len() == 16 && run_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        rest
    } else if run_id == "runID" {
        // frpc's logger replaces its runID prefix when a proxy has this name.
        context
    } else {
        return "";
    };
    let Some(scoped) = scoped.strip_prefix('[') else {
        return "";
    };
    tunnels
        .iter()
        .map(String::as_str)
        .filter(|name| {
            scoped
                .strip_prefix(*name)
                .is_some_and(|rest| rest == "]" || rest.starts_with("] "))
        })
        .max_by_key(|name| name.len())
        .unwrap_or_default()
}

fn frpc_level(line: &str, is_stderr: bool) -> &'static str {
    let mut fields = line.split_ascii_whitespace();
    let marker = match (fields.next(), fields.next(), fields.next()) {
        (Some(date), Some(time), Some(marker))
            if matches!(
                date.as_bytes(),
                [_, _, _, _, b'-' | b'/', _, _, b'-' | b'/', _, _]
            ) && matches!(time.as_bytes(), [_, _, b':', _, _, b':', _, _, ..]) =>
        {
            marker
        }
        (Some(marker), _, _) => marker,
        _ => "",
    };
    match marker {
        "[E]" => "error",
        "[W]" => "warning",
        "[T]" | "[D]" => "debug",
        "[I]" => "info",
        _ if is_stderr => "warning",
        _ => "info",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProxyConfig;

    #[test]
    fn delivers_bursts_across_the_retained_history_without_duplicates() {
        let logs = LogHub::new(500);
        for index in 0..550 {
            logs.add_with_level("info", &format!("line {index}"));
        }
        let ids: Vec<_> = logs
            .take_batch()
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        assert_eq!(ids, (51..=550).collect::<Vec<_>>());
        assert!(logs.take_batch().is_empty());
        assert_eq!(logs.history().len(), 500);

        logs.add_with_level("info", "next line");
        let batch = logs.take_batch();
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].id, 551);
    }

    #[test]
    fn clear_discards_undelivered_entries_and_preserves_the_id_boundary() {
        let logs = LogHub::new(10);
        logs.add_with_level("info", "already sent");
        let sent = logs.take_batch();
        logs.add_with_level("info", "still waiting");

        let cleared = logs.clear();
        assert_eq!(cleared, 2);
        assert!(sent[0].id <= cleared);
        assert!(logs.take_batch().is_empty());
        assert!(logs.history().is_empty());

        logs.add_with_level("info", "new line");
        assert_eq!(logs.take_batch()[0].id, cleared + 1);
    }

    #[test]
    fn reads_the_frpc_header_and_uses_the_stream_as_a_fallback() {
        let logs = LogHub::new(10);
        let source = LogSource::default();
        logs.add_frpc_line(
            "2026-11-28 12:34:56.789 \u{1b}[32m[I]\u{1b}[m [service.go:11] error warning [E]",
            "",
            true,
            &source,
        );
        logs.add_frpc_line("2026/11/28 12:34:57 [E] a failure", "", false, &source);
        logs.add_frpc_line("[D] retry", "", false, &source);
        logs.add_frpc_line("frpc could not open the configuration", "", true, &source);
        logs.add_frpc_line("the error counter resets", "", false, &source);
        logs.add_with_level("error", "installation failed");

        let batch = logs.take_batch();
        let levels: Vec<_> = batch.iter().map(|entry| entry.level.as_str()).collect();
        assert_eq!(
            levels,
            ["info", "error", "debug", "warning", "info", "error"]
        );
    }

    #[test]
    fn attributes_lines_to_the_profile_and_the_named_tunnel() {
        let logs = LogHub::new(10);
        let source = LogSource::for_profile(&Profile {
            id: "profile_1".into(),
            name: "Office".into(),
            proxies: [
                " remote desktop ",
                "I",
                "control.go:174",
                "1a2b3c4d5e6f7890",
                "runID",
            ]
            .into_iter()
            .map(|name| ProxyConfig {
                name: name.into(),
                ..ProxyConfig::default()
            })
            .collect(),
            ..Profile::default()
        });
        let scoped = "2026-11-28 12:34:56.789 [I] [control.go:174] [1a2b3c4d5e6f7890] [remote desktop] start proxy success";
        for line in [
            scoped,
            "2026-11-28 12:34:57.001 [I] [service.go:369] try to connect to server",
            "2026-11-28 12:34:57.101 [I] [control.go:174] [1a2b3c4d5e6f7890] message with [remote desktop]",
            "2026-11-28 12:34:57.201 [I] [proxy_wrapper.go:252] [runID] health check success",
        ] {
            logs.add_frpc_line(line, "", false, &source);
        }
        logs.add_profile_line("info", "frpc 进程已启动", &source);
        logs.add_with_level("info", "frpc 安装完成");

        let history = logs.history();
        assert_eq!(history[0].profile_id, "profile_1");
        assert_eq!(history[0].message, format!("[Office] {scoped}"));
        assert_eq!(history[1].profile_id, "profile_1");
        assert_eq!(history[4].profile_id, "profile_1");
        assert_eq!(history[4].message, "[Office] frpc 进程已启动");
        assert_eq!(history[5].profile_id, "");
        assert_eq!(
            history
                .iter()
                .map(|entry| entry.tunnel.as_str())
                .collect::<Vec<_>>(),
            ["remote desktop", "", "", "runID", "", ""]
        );
    }

    #[test]
    fn strips_terminal_controls_and_redacts_tokens_before_storage() {
        let logs = LogHub::new(10);
        let source = LogSource::for_profile(&Profile {
            id: "profile_1".into(),
            name: "Office".into(),
            ..Profile::default()
        });
        logs.add_frpc_line(
            concat!(
                "\u{1b}]8;;https://example.org/private\u{7}link\u{1b}]8;;\u{1b}\\ ",
                "test\u{1b}[31m token\u{1b}[m\u{9b}2~\r\nsecond\u{202e} line\u{0}",
            ),
            "test token",
            false,
            &source,
        );
        logs.add_with_level("info", "\u{1b}[0m\t\r\n");
        let history = logs.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].message, "[Office] link [REDACTED]  second line");
    }

    #[test]
    fn redacts_standalone_tokens_without_mangling_words() {
        let logs = LogHub::new(10);
        logs.add_frpc_line(
            "loginFailExit with token=x and x",
            "x",
            false,
            &LogSource::default(),
        );
        assert_eq!(
            logs.history()[0].message,
            "loginFailExit with token=[REDACTED] and [REDACTED]"
        );
    }

    #[test]
    fn bounds_large_utf8_messages_at_a_character_boundary() {
        let logs = LogHub::new(10);
        logs.add_with_level("info", &"日志".repeat(MAX_MESSAGE_BYTES));
        let batch = logs.take_batch();
        assert!(batch[0].message.len() <= MAX_MESSAGE_BYTES);
        assert!(batch[0].message.ends_with('…'));
    }
}
