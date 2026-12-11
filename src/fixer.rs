//! `tumi fix`: look at the last failure and suggest what to do next.
//!
//! This is small on purpose: it recognizes common error messages and offers a
//! concrete next command. Anything it does not know is reported honestly.

use std::path::Path;

use crate::engine::Env;
use crate::util::shq;

pub struct Fix {
    /// Plain-language reason.
    pub why: String,
    /// Suggested next command.
    pub command: String,
}

pub fn analyze(command: &str, error: &str, env: &Env) -> Option<Fix> {
    let cmd = command.trim();
    if cmd.is_empty() {
        return None;
    }
    let err = error.to_lowercase();
    let sudo = |cmd: &str| {
        if cmd.starts_with("sudo ") {
            cmd.to_string()
        } else {
            format!("sudo {cmd}")
        }
    };

    if err.contains("no space left on device") {
        return Some(Fix {
            why: "the disk is full.".into(),
            command: "df -h; du -h --max-depth=1 ~ 2>/dev/null | sort -rh | head".into(),
        });
    }
    if err.contains("could not get lock")
        || err.contains("unable to acquire the dpkg")
        || err.contains("is another process using it")
    {
        return Some(Fix {
            why: "another package manager is still running.".into(),
            command: "ps aux | grep -E '[a]pt|[d]pkg'".into(),
        });
    }
    if err.contains("unable to lock database") {
        return Some(Fix {
            why: "pacman left a stale lock file.".into(),
            command: "sudo rm /var/lib/pacman/db.lck".into(),
        });
    }
    // Specific auth failures first: they also contain "permission denied".
    if err.contains("permission denied (publickey)")
        || err.contains("authentication failed")
        || err.contains("could not read from remote repository")
    {
        return Some(Fix {
            why: "the remote doesn't accept your key or login.".into(),
            command: "ssh -T git@github.com".into(),
        });
    }
    if err.contains("not a git repository") {
        return Some(Fix {
            why: "this folder is not a git repository.".into(),
            command: "git init".into(),
        });
    }
    if err.contains("merge conflict") || err.contains("conflict (content)") {
        return Some(Fix {
            why: "the merge has conflicts to resolve.".into(),
            command: "git status".into(),
        });
    }
    if err.contains("address already in use") {
        let command = match port_from_error(error).or_else(|| port_from_command(cmd)) {
            Some(port) => format!("ss -tulpn | grep -E ':{port}\\b'"),
            None => "ss -tulpn".into(),
        };
        return Some(Fix {
            why: "something else is already using that port.".into(),
            command,
        });
    }
    if err.contains("could not resolve host")
        || err.contains("name or service not known")
        || err.contains("network is unreachable")
        || err.contains("temporary failure in name resolution")
    {
        return Some(Fix {
            why: "the network seems down or the host is unknown.".into(),
            command: "ping -c 3 1.1.1.1".into(),
        });
    }
    if err.contains("command not found") {
        let missing = missing_command(error)?;
        if missing.contains('/') {
            let parent = Path::new(&missing)
                .parent()
                .map(|p| p.display().to_string())
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| ".".into());
            return Some(Fix {
                why: format!("{missing} does not exist."),
                command: format!("ls -la {}", shq(&parent)),
            });
        }
        return Some(Fix {
            why: format!("`{missing}` is not installed."),
            command: env.distro.install(&[shq(&missing)]),
        });
    }
    if err.contains("permission denied")
        || err.contains("operation not permitted")
        || err.contains("must be root")
        || err.contains("are you root")
        || err.contains("access denied")
    {
        return Some(Fix {
            why: "it needs root permission.".into(),
            command: sudo(cmd),
        });
    }
    if err.contains("no such file or directory") {
        return Some(Fix {
            why: "a file or folder in that command is missing.".into(),
            command: "ls -la".into(),
        });
    }
    if err.contains("killed")
        && (err.trim() == "killed" || err.contains("out of memory") || err.contains("oom"))
    {
        return Some(Fix {
            why: "it was probably killed for using too much memory.".into(),
            command: "free -h; ps aux --sort=-%mem | head".into(),
        });
    }
    if err.contains("segmentation fault") || err.contains("core dumped") {
        return Some(Fix {
            why: "the program crashed.".into(),
            command: "journalctl -n 20 --no-pager".into(),
        });
    }
    if err.contains("read-only file system") {
        return Some(Fix {
            why: "the filesystem is mounted read-only.".into(),
            command: "mount | grep ' ro '".into(),
        });
    }
    if err.contains("too many open files") {
        return Some(Fix {
            why: "the process ran out of file handles.".into(),
            command: "ulimit -n".into(),
        });
    }
    if err.contains("unexpected end of file")
        || err.contains("not a zip archive")
        || err.contains("corrupt")
        || err.contains("invalid archive")
    {
        let target = first_path_like(cmd).unwrap_or_else(|| ".".into());
        return Some(Fix {
            why: "the archive looks broken; maybe download it again.".into(),
            command: format!("file {}", shq(&target)),
        });
    }
    if err.contains("connection refused") {
        return Some(Fix {
            why: "nothing is listening there.".into(),
            command: "ss -tulpn".into(),
        });
    }
    None
}

/// The command bash could not find, from "bash: htop: command not found" or
/// "zsh: command not found: htop".
fn missing_command(error: &str) -> Option<String> {
    const MARKER: &str = "command not found";
    for line in error.lines() {
        let lower = line.to_lowercase();
        let Some(pos) = lower.find(MARKER) else {
            continue;
        };
        let after =
            line[pos + MARKER.len()..].trim_matches(|c: char| c == ':' || c.is_whitespace());
        if !after.is_empty() {
            return after.split_whitespace().next().map(|s| s.to_string());
        }
        let before = line[..pos].trim_end_matches(|c: char| c == ':' || c.is_whitespace());
        if let Some(word) = before.split_whitespace().last() {
            return Some(word.to_string());
        }
    }
    None
}

fn port_from_error(error: &str) -> Option<u16> {
    let bytes: Vec<char> = error.chars().collect();
    for (i, ch) in bytes.iter().enumerate() {
        if *ch != ':' {
            continue;
        }
        let digits: String = bytes[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(port) = digits.parse::<u16>() {
            if port > 0 {
                return Some(port);
            }
        }
    }
    None
}

fn port_from_command(command: &str) -> Option<u16> {
    command
        .split_whitespace()
        .filter_map(|token| {
            token
                .trim_matches(|c: char| !c.is_ascii_digit())
                .parse::<u16>()
                .ok()
        })
        .find(|port| *port > 0)
}

fn first_path_like(command: &str) -> Option<String> {
    command
        .split_whitespace()
        .skip(1)
        .find(|token| {
            token.contains('/')
                || token.starts_with('.')
                || token.starts_with('~')
                || Path::new(token).extension().is_some()
        })
        .map(|token| {
            token
                .trim_matches(|c: char| c == '\'' || c == '"')
                .to_string()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Env;

    fn env() -> Env {
        Env::fake()
    }

    #[test]
    fn permission_denied_gets_sudo() {
        let fix = analyze(
            "cat /etc/shadow",
            "cat: /etc/shadow: Permission denied",
            &env(),
        )
        .unwrap();
        assert_eq!(fix.command, "sudo cat /etc/shadow");
    }

    #[test]
    fn already_sudo_is_not_doubled() {
        let fix = analyze("sudo cat /etc/shadow", "Permission denied", &env()).unwrap();
        assert_eq!(fix.command, "sudo cat /etc/shadow");
    }

    #[test]
    fn missing_command_suggests_install() {
        let fix = analyze("htop", "bash: htop: command not found", &env()).unwrap();
        assert!(fix.command.contains("htop"), "{}", fix.command);
        assert!(fix.command.contains("install"), "{}", fix.command);
    }

    #[test]
    fn zsh_style_missing_command() {
        let fix = analyze("btop", "zsh: command not found: btop", &env()).unwrap();
        assert!(fix.command.contains("btop"), "{}", fix.command);
    }

    #[test]
    fn port_in_use_points_at_ss() {
        let fix = analyze(
            "python -m http.server 8000",
            "OSError: [Errno 98] Address already in use",
            &env(),
        )
        .unwrap();
        assert!(fix.command.contains(":8000"), "{}", fix.command);
    }

    #[test]
    fn ssh_auth_is_not_generic_permission() {
        let fix = analyze(
            "git push",
            "git@github.com: Permission denied (publickey).",
            &env(),
        )
        .unwrap();
        assert!(fix.command.contains("ssh -T"), "{}", fix.command);
    }

    #[test]
    fn unknown_error_has_no_fix() {
        assert!(analyze("ls", "something weird happened", &env()).is_none());
    }
}
