//! Bounded log ring with batched delivery to the UI, so a chatty frpc process
//! does not trigger one DOM update per line.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::store::now_rfc3339;

use crate::types::LogEntry;

const MAX_PENDING: usize = 200;

pub struct LogHub {
    cap: usize,
    inner: Mutex<Inner>,
}

struct Inner {
    entries: VecDeque<LogEntry>,
    next_id: i64,
    pending: Vec<LogEntry>,
}

impl LogHub {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            inner: Mutex::new(Inner {
                entries: VecDeque::with_capacity(cap.min(1024)),
                next_id: 0,
                pending: Vec::new(),
            }),
        }
    }

    /// Appends one output line, detecting its level.
    pub fn add(&self, line: &str) {
        let line = strip_ansi(line.trim_end_matches(['\r', '\n']));
        if line.is_empty() {
            return;
        }
        let level = detect_level(&line);
        if let Ok(mut inner) = self.inner.lock() {
            inner.next_id += 1;
            let entry = LogEntry {
                id: inner.next_id,
                time: now_rfc3339(),
                level: level.to_string(),
                message: line,
            };
            inner.entries.push_back(entry.clone());
            while inner.entries.len() > self.cap {
                inner.entries.pop_front();
            }
            if inner.pending.len() < MAX_PENDING {
                inner.pending.push(entry);
            }
        }
    }

    pub fn history(&self) -> Vec<LogEntry> {
        self.inner
            .lock()
            .map(|inner| inner.entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.entries.clear();
            inner.pending.clear();
        }
    }

    /// Takes the pending batch for delivery.
    pub fn take_batch(&self) -> Vec<LogEntry> {
        let Ok(mut inner) = self.inner.lock() else {
            return Vec::new();
        };
        std::mem::take(&mut inner.pending)
    }
}

/// Removes ANSI SGR escape sequences (`ESC [ ... m`) so colourised frpc output
/// renders as plain text in the log panel.
fn strip_ansi(input: &str) -> String {
    if !input.contains('\u{1b}') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\u{1b}' {
            out.push(ch);
            continue;
        }
        // CSI sequence: ESC [ params letter
        if chars.peek() == Some(&'[') {
            chars.next();
            while let Some(&next) = chars.peek() {
                chars.next();
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

fn detect_level(line: &str) -> &'static str {
    let lower = line.to_lowercase();
    if line.contains("[E]") || lower.contains("error") {
        "error"
    } else if line.contains("[W]") || lower.contains("warn") {
        "warning"
    } else if line.contains("[D]") {
        "debug"
    } else {
        "info"
    }
}
