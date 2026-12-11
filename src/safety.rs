//! Risk classification and a last-line-of-defence guard for destructive
//! commands. Every generated command is checked before it is shown or run.

use std::path::Path;

/// How careful we should be with a command.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Risk {
    /// Read-only or harmless.
    Safe,
    /// Changes the system or deletes things; ask first.
    Confirm,
    /// Irreversible; ask with a louder warning.
    Dangerous,
}

impl Risk {
    pub fn from_name(name: &str) -> Option<Risk> {
        match name.trim().to_lowercase().as_str() {
            "safe" => Some(Risk::Safe),
            "confirm" | "changes" => Some(Risk::Confirm),
            "dangerous" | "destructive" => Some(Risk::Dangerous),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Risk::Safe => "safe",
            Risk::Confirm => "confirm",
            Risk::Dangerous => "dangerous",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Risk::Safe => "safe",
            Risk::Confirm => "changes things",
            Risk::Dangerous => "destructive",
        }
    }
}

/// Result of inspecting a command.
#[derive(Debug, PartialEq, Eq)]
pub enum Guard {
    Ok,
    Warn(String),
    Refuse(String),
}

/// Check a shell command for patterns that are almost certainly a mistake.
/// `--force` can override warnings, but never refusals.
pub fn guard(command: &str, home: &Path) -> Guard {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let home = home.display().to_string();

    if command.contains(":(){") {
        return Guard::Refuse("that looks like a fork bomb".into());
    }
    if tokens
        .iter()
        .any(|t| *t == "mkfs" || t.starts_with("mkfs."))
    {
        return Guard::Refuse("formatting a filesystem destroys everything on it".into());
    }
    if tokens.iter().any(|t| t.starts_with("of=/dev/")) {
        return Guard::Refuse("writing straight to a device can destroy the disk".into());
    }
    if command.contains("> /dev/sd") || command.contains("> /dev/nvme") {
        return Guard::Refuse("writing straight to a device can destroy the disk".into());
    }

    // rm/mv/trash with a catastrophic target. Each command in a chain is
    // checked on its own so `rm x && df /` is not misread.
    for segment in command.split([';', '|', '&']) {
        if let Some(result) = check_delete_segment(segment, &home) {
            return result;
        }
    }

    if command.contains("chmod") && command.contains("777") {
        if let Some(target) = tokens.iter().rev().find(|t| t.starts_with('/')) {
            if target.trim_end_matches('/').matches('/').count() <= 1 {
                return Guard::Warn(
                    "making a whole top-level directory world-writable is risky".into(),
                );
            }
        }
    }

    if command.contains("rm -rf") || command.contains("rm -fr") || command.contains("rm -r -f") {
        return Guard::Warn("this recursively deletes files".into());
    }

    Guard::Ok
}

fn check_delete_segment(segment: &str, home: &str) -> Option<Guard> {
    let tokens: Vec<&str> = segment.split_whitespace().collect();
    let deletion = tokens
        .iter()
        .any(|t| matches!(*t, "rm" | "mv" | "trash-put" | "shred"))
        || (tokens.first() == Some(&"gio") && tokens.get(1) == Some(&"trash"));
    if !deletion {
        return None;
    }
    let wants_recursive = tokens
        .iter()
        .any(|t| t.starts_with('-') && (t.contains('r') || t.contains('R')));
    for tok in tokens {
        if tok.starts_with('-')
            || matches!(
                tok,
                "rm" | "mv" | "trash-put" | "gio" | "trash" | "shred" | "sudo"
            )
        {
            continue;
        }
        let target = tok.trim_end_matches('/');
        let target = if target.is_empty() { "/" } else { target };
        let expanded = if target == "~" { home } else { target };
        if is_catastrophic(expanded, home) {
            return Some(Guard::Refuse(format!(
                "`{target}` is a system-critical location; I won't touch it"
            )));
        }
        if wants_recursive && target.starts_with('/') && target.matches('/').count() <= 1 {
            return Some(Guard::Warn(format!(
                "`{target}` is a top-level directory - double check this one"
            )));
        }
    }
    None
}

fn is_catastrophic(target: &str, home: &str) -> bool {
    if target == "/" || target == "/*" || target == "*" {
        return true;
    }
    if target == home {
        return true;
    }
    // An ancestor of the home directory, like /home.
    if !home.is_empty() && home.starts_with(&format!("{target}/")) {
        return true;
    }
    const CRITICAL: &[&str] = &[
        "/etc", "/usr", "/var", "/boot", "/bin", "/sbin", "/lib", "/lib64", "/dev", "/proc",
        "/sys", "/root", "/opt",
    ];
    CRITICAL.contains(&target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn home() -> PathBuf {
        PathBuf::from("/home/sam")
    }

    #[test]
    fn safe_commands_pass() {
        assert_eq!(guard("ls -la", &home()), Guard::Ok);
        assert_eq!(guard("rm notes.txt", &home()), Guard::Ok);
        assert_eq!(
            guard("rm -rf ./build", &home()),
            Guard::Warn("this recursively deletes files".into())
        );
    }

    #[test]
    fn refuses_root_and_home() {
        assert!(matches!(guard("rm -rf /", &home()), Guard::Refuse(_)));
        assert!(matches!(guard("rm -rf /*", &home()), Guard::Refuse(_)));
        assert!(matches!(guard("rm -rf ~", &home()), Guard::Refuse(_)));
        assert!(matches!(
            guard("rm -rf /home/sam", &home()),
            Guard::Refuse(_)
        ));
        assert!(matches!(guard("rm -rf /etc", &home()), Guard::Refuse(_)));
        assert!(matches!(guard("gio trash -- /", &home()), Guard::Refuse(_)));
        assert!(matches!(
            guard("trash-put -- /home/sam", &home()),
            Guard::Refuse(_)
        ));
    }

    #[test]
    fn chained_commands_are_checked_separately() {
        assert_eq!(
            guard("rm -rf ./build && df -h /", &home()),
            Guard::Warn("this recursively deletes files".into())
        );
    }

    #[test]
    fn refuses_real_disk_damage() {
        assert!(matches!(
            guard("mkfs.ext4 /dev/sda1", &home()),
            Guard::Refuse(_)
        ));
        assert!(matches!(
            guard("dd if=/dev/zero of=/dev/sda", &home()),
            Guard::Refuse(_)
        ));
        assert!(matches!(guard(":(){ :|:& };:", &home()), Guard::Refuse(_)));
    }

    #[test]
    fn warns_on_top_level_dirs() {
        assert!(matches!(
            guard("rm -rf /opt", &home()),
            Guard::Refuse(_) | Guard::Warn(_)
        ));
        assert!(matches!(guard("rm -rf /mnt", &home()), Guard::Warn(_)));
    }

    #[test]
    fn risk_ordering() {
        assert!(Risk::Safe < Risk::Confirm);
        assert!(Risk::Confirm < Risk::Dangerous);
    }
}
