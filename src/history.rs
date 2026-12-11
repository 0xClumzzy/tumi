//! Command history, stored as tab-separated lines in
//! `~/.local/share/tumi/history`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::sysinfo;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub timestamp: u64,
    pub status: String,
    pub request: String,
    pub command: String,
    /// Captured stderr when the command failed (empty otherwise).
    pub error: String,
}

pub struct History {
    path: PathBuf,
    entries: Vec<Entry>,
}

impl History {
    pub fn load() -> History {
        let path = sysinfo::data_dir().join("history");
        let entries = fs::read_to_string(&path)
            .map(|text| parse(&text))
            .unwrap_or_default();
        History { path, entries }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn last(&self) -> Option<&Entry> {
        self.entries.last()
    }

    pub fn record(&mut self, status: &str, request: &str, command: &str, error: &str) {
        let entry = Entry {
            timestamp: now(),
            status: status.to_string(),
            request: clean(request),
            command: clean(command),
            error: clean_tail(error, 2000),
        };
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(
                file,
                "{}\t{}\t{}\t{}\t{}",
                entry.timestamp, entry.status, entry.request, entry.command, entry.error
            );
        }
        self.entries.push(entry);
    }

    pub fn clear(&mut self) -> std::io::Result<()> {
        self.entries.clear();
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n'], " ")
}

fn clean_tail(s: &str, max_chars: usize) -> String {
    let cleaned = clean(s);
    if cleaned.chars().count() <= max_chars {
        return cleaned;
    }
    cleaned
        .chars()
        .skip(cleaned.chars().count() - max_chars)
        .collect()
}

fn parse(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(5, '\t');
            let timestamp = parts.next()?.parse().ok()?;
            let status = parts.next()?.to_string();
            let request = parts.next()?.to_string();
            let command = parts.next()?.to_string();
            let error = parts.next().unwrap_or("").to_string();
            Some(Entry {
                timestamp,
                status,
                request,
                command,
                error,
            })
        })
        .collect()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// "2026-12-10 14:03" (UTC), without pulling in a date crate.
pub fn format_time(timestamp: u64) -> String {
    let days = (timestamp / 86400) as i64;
    let secs = timestamp % 86400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_formats() {
        assert_eq!(format_time(0), "1970-01-01 00:00");
        assert_eq!(format_time(1_700_000_000), "2023-11-14 22:13");
    }

    #[test]
    fn parses_entries() {
        let text = "1700000000\trun\tinstall vlc\tsudo apt-get install -y vlc\n";
        let entries = parse(text);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].request, "install vlc");
        assert_eq!(entries[0].status, "run");
        assert_eq!(entries[0].error, "");
    }

    #[test]
    fn parses_the_error_field() {
        let text =
            "1700000000\tfail\tinstall vlc\tsudo apt-get install -y vlc\tE: Could not get lock\n";
        let entries = parse(text);
        assert_eq!(entries[0].error, "E: Could not get lock");
    }

    #[test]
    fn bad_lines_are_skipped() {
        let entries = parse("nonsense\n1700000000\tdry\ta\tb\n");
        assert_eq!(entries.len(), 1);
    }
}
