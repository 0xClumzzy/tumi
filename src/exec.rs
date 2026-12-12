//! Running the generated command through the user's shell.
//!
//! stderr is captured (and echoed) so a failure can be analyzed later by
//! `tumi fix`; stdout stays attached to the terminal so interactive commands
//! and long-running ones still behave normally.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::sysinfo;
use crate::ui::Ui;
use crate::util::{expand_tilde, shq};

pub struct Outcome {
    pub code: i32,
    pub stderr: String,
}

/// Run `command` in the user's shell, after sourcing the configured rc files
/// so shell functions and aliases are available.
pub fn run(command: &str, rc_files: &[String], home: &Path, ui: &Ui) -> Outcome {
    let shell = sysinfo::shell();
    let script = build_script(command, rc_files, home, &shell);
    let child = Command::new(&shell)
        .arg("-c")
        .arg(script)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(err) => {
            ui.err_line(&format!("could not start {shell}: {err}"));
            return Outcome {
                code: 1,
                stderr: err.to_string(),
            };
        }
    };

    let mut stderr = String::new();
    let mut pending = String::new();
    let mut mid_line = false;
    let mut last_blank = false;
    if let Some(mut pipe) = child.stderr.take() {
        let mut buf = [0u8; 4096];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let chunk = String::from_utf8_lossy(&buf[..n]).to_string();
                    stderr.push_str(&chunk);
                    pending.push_str(&chunk);
                    // Show whole lines as they arrive; a partial line is
                    // shown right away too (prompts must not be held back).
                    while let Some(pos) = pending.find('\n') {
                        let line: String = pending.drain(..=pos).collect();
                        let line = line.trim_end_matches(['\n', '\r']);
                        if mid_line {
                            ui.err_more(line);
                            ui.err_end();
                            mid_line = false;
                            last_blank = line.is_empty();
                        } else if line.trim().is_empty() {
                            if !last_blank {
                                ui.err_line("");
                            }
                            last_blank = true;
                        } else {
                            ui.err_line(line);
                            last_blank = false;
                        }
                    }
                    if !pending.is_empty() {
                        if mid_line {
                            ui.err_more(&pending);
                        } else {
                            ui.err_begin(&pending);
                            mid_line = true;
                        }
                        pending.clear();
                    }
                }
                Err(_) => break,
            }
        }
    }
    if mid_line {
        ui.err_end();
    }

    let code = child
        .wait()
        .map(|status| status.code().unwrap_or(1))
        .unwrap_or(1);
    Outcome { code, stderr }
}

fn build_script(command: &str, rc_files: &[String], home: &Path, shell: &str) -> String {
    let mut script = String::new();
    if shell.rsplit('/').next().unwrap_or("").starts_with("bash") {
        // Aliases from the rc files should work in this non-interactive shell.
        script.push_str("shopt -s expand_aliases\n");
    }
    for rc in rc_files {
        let path = expand_tilde(rc, home);
        if Path::new(&path).is_file() {
            script.push_str(&format!("source {} >/dev/null 2>&1\n", shq(&path)));
        }
    }
    script.push_str(command);
    script
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn home() -> PathBuf {
        PathBuf::from("/home/sam")
    }

    #[test]
    fn sources_existing_rc_files() {
        let dir = std::env::temp_dir().join(format!("tumi-exec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rc = dir.join("rc.sh");
        std::fs::write(&rc, "true\n").unwrap();
        let script = build_script("echo hi", &[rc.display().to_string()], &home(), "/bin/bash");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(script.contains("source "), "{script}");
        assert!(script.contains("echo hi"), "{script}");
        assert!(script.starts_with("shopt -s expand_aliases"), "{script}");
    }

    #[test]
    fn missing_rc_files_are_skipped() {
        let script = build_script("echo hi", &["/nope/missing.sh".into()], &home(), "/bin/zsh");
        assert!(!script.contains("source"), "{script}");
        assert!(!script.contains("shopt"), "{script}");
        assert_eq!(script, "echo hi");
    }

    fn ui() -> Ui {
        Ui::new(true, false)
    }

    #[test]
    fn captures_stderr_and_exit_code() {
        let outcome = run("echo oops >&2; exit 3", &[], &home(), &ui());
        assert_eq!(outcome.code, 3);
        assert!(outcome.stderr.contains("oops"), "{}", outcome.stderr);
    }

    #[test]
    fn captures_stderr_without_a_newline() {
        let outcome = run("printf 'partial' >&2; exit 2", &[], &home(), &ui());
        assert_eq!(outcome.code, 2);
        assert!(outcome.stderr.contains("partial"), "{}", outcome.stderr);
    }
}
