//! `tumi explain <command>`: break a shell command into its parts.

pub struct Explained {
    pub program: String,
    pub summary: String,
    /// (part, meaning) pairs in the order they appear.
    pub details: Vec<(String, String)>,
}

struct CmdInfo {
    name: &'static str,
    summary: &'static str,
    flags: &'static [(&'static str, &'static str)],
    subcommands: &'static [(&'static str, &'static str)],
    positionals: &'static [&'static str],
}

const fn cmd(
    name: &'static str,
    summary: &'static str,
    flags: &'static [(&'static str, &'static str)],
    positionals: &'static [&'static str],
) -> CmdInfo {
    CmdInfo {
        name,
        summary,
        flags,
        subcommands: &[],
        positionals,
    }
}

const fn cmd_sub(
    name: &'static str,
    summary: &'static str,
    flags: &'static [(&'static str, &'static str)],
    subcommands: &'static [(&'static str, &'static str)],
    positionals: &'static [&'static str],
) -> CmdInfo {
    CmdInfo {
        name,
        summary,
        flags,
        subcommands,
        positionals,
    }
}

static COMMANDS: &[CmdInfo] = &[
    cmd(
        "ls",
        "list directory contents",
        &[
            ("-l", "long format"),
            ("-a", "include hidden files"),
            ("-h", "human readable sizes"),
            ("-t", "sort by modification time"),
            ("-r", "reverse the order"),
            ("-R", "recurse into folders"),
        ],
        &["file or directory"],
    ),
    cmd("cd", "change directory", &[], &["directory to enter"]),
    cmd("pwd", "print the working directory", &[], &[]),
    cmd(
        "cp",
        "copy files",
        &[
            ("-r", "copy folders recursively"),
            ("-p", "keep permissions and times"),
            ("-i", "ask before overwriting"),
        ],
        &["source", "destination"],
    ),
    cmd(
        "mv",
        "move or rename files",
        &[("-i", "ask before overwriting"), ("-n", "never overwrite")],
        &["source", "destination"],
    ),
    cmd(
        "rm",
        "delete files",
        &[
            ("-r", "delete folders recursively"),
            ("-f", "never ask"),
            ("-i", "ask before each file"),
        ],
        &["file or folder"],
    ),
    cmd(
        "mkdir",
        "create a folder",
        &[("-p", "create parent folders too")],
        &["folder name"],
    ),
    cmd(
        "touch",
        "create an empty file or update its time",
        &[],
        &["file"],
    ),
    cmd(
        "ln",
        "link files",
        &[("-s", "make a symbolic link")],
        &["target", "link name"],
    ),
    cmd(
        "cat",
        "print file contents",
        &[("-n", "number the lines")],
        &["file"],
    ),
    cmd(
        "less",
        "scroll through a file",
        &[("-N", "show line numbers")],
        &["file"],
    ),
    cmd(
        "head",
        "show the start of a file",
        &[("-n", "number of lines")],
        &["file"],
    ),
    cmd(
        "tail",
        "show the end of a file",
        &[
            ("-n", "number of lines"),
            ("-f", "keep following new lines"),
        ],
        &["file"],
    ),
    cmd(
        "grep",
        "search text",
        &[
            ("-r", "search folders recursively"),
            ("-n", "show line numbers"),
            ("-i", "ignore case"),
            ("-E", "extended regex"),
            ("-v", "invert the match"),
            ("-l", "only list matching files"),
            ("--color", "highlight matches"),
        ],
        &["pattern", "file or folder"],
    ),
    cmd(
        "find",
        "search for files in a folder tree",
        &[
            ("-name", "match the file name"),
            ("-iname", "match name, ignoring case"),
            ("-type", "filter by type (f = file, d = folder)"),
            ("-size", "filter by size"),
            ("-mtime", "modified N days ago"),
            ("-maxdepth", "limit how deep to search"),
            ("-not", "negate the next test"),
            ("-delete", "delete every match"),
            ("-exec", "run a command on each match"),
            ("-printf", "print a custom format"),
        ],
        &["start folder", "value for the previous option"],
    ),
    cmd(
        "xargs",
        "build commands from input lines",
        &[
            ("-0", "input is null-separated"),
            ("-n", "max arguments per command"),
        ],
        &["command"],
    ),
    cmd(
        "chmod",
        "change permissions",
        &[("-R", "apply recursively")],
        &["permissions", "file"],
    ),
    cmd(
        "chown",
        "change owner",
        &[("-R", "apply recursively")],
        &["user", "file"],
    ),
    cmd(
        "ps",
        "list processes",
        &[
            ("-e", "every process"),
            ("-f", "full format"),
            ("-u", "processes of a user"),
            ("--sort", "sort by a field, like -%mem"),
        ],
        &["process selection (aux = all processes, BSD style)"],
    ),
    cmd(
        "kill",
        "send a signal to a process",
        &[
            ("-9", "force kill (SIGKILL)"),
            ("-15", "polite stop (SIGTERM)"),
        ],
        &["process id"],
    ),
    cmd(
        "pkill",
        "kill processes by name",
        &[
            ("-x", "match the exact name"),
            ("-f", "match the full command line"),
        ],
        &["name"],
    ),
    cmd("df", "show disk space", &[("-h", "human readable")], &[]),
    cmd(
        "du",
        "show folder sizes",
        &[
            ("-s", "summarize each argument"),
            ("-h", "human readable"),
            ("-a", "include files"),
            ("-d", "depth limit"),
            ("--max-depth", "depth limit"),
        ],
        &["folder"],
    ),
    cmd(
        "free",
        "show memory usage",
        &[("-h", "human readable")],
        &[],
    ),
    cmd(
        "top",
        "watch running processes",
        &[("-o", "sort field")],
        &[],
    ),
    cmd(
        "tar",
        "create or extract archives",
        &[
            ("-x", "extract"),
            ("-c", "create"),
            ("-z", "gzip"),
            ("-j", "bzip2"),
            ("-J", "xz"),
            ("-v", "verbose"),
            ("-f", "archive file"),
            ("-t", "list contents"),
        ],
        &["archive file"],
    ),
    cmd(
        "zip",
        "compress into a zip",
        &[("-r", "include folders recursively")],
        &["archive.zip", "files"],
    ),
    cmd(
        "unzip",
        "extract a zip",
        &[("-o", "overwrite without asking"), ("-l", "list contents")],
        &["archive.zip"],
    ),
    cmd(
        "gzip",
        "compress a file",
        &[("-k", "keep the original")],
        &["file"],
    ),
    cmd(
        "curl",
        "transfer data from a URL",
        &[
            ("-s", "silent"),
            ("-o", "write output to a file"),
            ("-O", "use the remote file name"),
            ("-L", "follow redirects"),
            ("-I", "fetch headers only"),
            ("-w", "print a custom format"),
            ("--max-time", "give up after N seconds"),
        ],
        &["url"],
    ),
    cmd(
        "wget",
        "download a URL",
        &[
            ("-c", "continue a partial download"),
            ("-O", "output file name"),
            ("-q", "quiet"),
        ],
        &["url"],
    ),
    cmd(
        "ssh",
        "log in to another machine",
        &[
            ("-p", "port"),
            ("-i", "identity file"),
            ("-L", "forward a port"),
        ],
        &["user@host"],
    ),
    cmd(
        "scp",
        "copy files over ssh",
        &[("-r", "folders"), ("-P", "port")],
        &["source", "destination"],
    ),
    cmd(
        "rsync",
        "sync files and folders",
        &[
            ("-a", "archive mode (keeps everything)"),
            ("-v", "verbose"),
            ("-z", "compress"),
            ("--delete", "delete files missing at the target"),
            ("-n", "dry run"),
        ],
        &["source", "destination"],
    ),
    cmd_sub(
        "git",
        "version control",
        &[
            ("-C", "run in another folder"),
            ("--oneline", "one line per commit"),
        ],
        &[
            ("status", "show what changed"),
            ("pull", "fetch and merge remote changes"),
            ("push", "upload your commits"),
            ("commit", "record staged changes"),
            ("log", "show commit history"),
            ("diff", "show uncommitted changes"),
            ("branch", "manage branches"),
            ("stash", "park changes temporarily"),
            ("clone", "copy a repository"),
            ("add", "stage changes"),
            ("reset", "move the branch pointer"),
            ("init", "create a repository"),
        ],
        &["repository or file"],
    ),
    cmd_sub(
        "apt",
        "Debian package manager",
        &[("-y", "answer yes")],
        &[
            ("install", "install packages"),
            ("remove", "uninstall packages"),
            ("update", "refresh the package index"),
            ("upgrade", "install available updates"),
            ("search", "search the index"),
            ("show", "show package details"),
        ],
        &["package"],
    ),
    cmd_sub(
        "apt-get",
        "Debian package manager",
        &[("-y", "answer yes")],
        &[
            ("install", "install packages"),
            ("remove", "uninstall packages"),
            ("update", "refresh the package index"),
            ("upgrade", "install available updates"),
            ("autoremove", "remove unused dependencies"),
            ("clean", "clear the package cache"),
        ],
        &["package"],
    ),
    cmd_sub(
        "dnf",
        "Fedora package manager",
        &[("-y", "answer yes")],
        &[
            ("install", "install packages"),
            ("remove", "uninstall packages"),
            ("upgrade", "install available updates"),
            ("search", "search packages"),
            ("info", "show package details"),
        ],
        &["package"],
    ),
    cmd_sub(
        "pacman",
        "Arch package manager",
        &[
            ("-S", "sync/install"),
            ("-R", "remove"),
            ("-Q", "query installed"),
            ("-Ss", "search"),
            ("--noconfirm", "never ask"),
        ],
        &[],
        &["package"],
    ),
    cmd_sub(
        "systemctl",
        "control systemd services",
        &[
            ("--no-pager", "do not open a pager"),
            ("-l", "show full lines"),
        ],
        &[
            ("start", "start a service"),
            ("stop", "stop a service"),
            ("restart", "restart a service"),
            ("status", "show a service's state"),
            ("enable", "start it at boot"),
            ("disable", "do not start it at boot"),
            ("poweroff", "shut the machine down"),
            ("reboot", "restart the machine"),
            ("suspend", "sleep"),
        ],
        &["service"],
    ),
    cmd(
        "journalctl",
        "read the system log",
        &[
            ("-u", "only one service"),
            ("-n", "number of lines"),
            ("-e", "jump to the end"),
            ("-f", "follow new entries"),
            ("--no-pager", "print instead of scrolling"),
        ],
        &[],
    ),
    cmd_sub(
        "docker",
        "manage containers",
        &[("-a", "include stopped containers"), ("-f", "force")],
        &[
            ("ps", "list containers"),
            ("images", "list images"),
            ("logs", "show container output"),
            ("prune", "delete unused data"),
            ("run", "start a container"),
            ("exec", "run inside a container"),
        ],
        &["container or image"],
    ),
    cmd(
        "sed",
        "edit text streams",
        &[
            ("-n", "quiet"),
            ("-e", "add an expression"),
            ("-i", "edit files in place"),
        ],
        &["expression", "file"],
    ),
    cmd(
        "awk",
        "process text by fields",
        &[("-F", "field separator")],
        &["program", "file"],
    ),
    cmd(
        "sort",
        "sort lines",
        &[
            ("-r", "reverse"),
            ("-u", "unique"),
            ("-n", "numeric"),
            ("-h", "human sizes"),
        ],
        &["file"],
    ),
    cmd(
        "uniq",
        "filter repeated lines",
        &[
            ("-c", "count"),
            ("-d", "only duplicates"),
            ("-u", "only unique"),
        ],
        &["file"],
    ),
    cmd(
        "wc",
        "count lines, words and bytes",
        &[("-l", "lines"), ("-w", "words"), ("-c", "bytes")],
        &["file"],
    ),
    cmd(
        "cut",
        "pick columns",
        &[("-d", "delimiter"), ("-f", "fields")],
        &["file"],
    ),
    cmd(
        "tr",
        "translate characters",
        &[("-d", "delete")],
        &["set", "set"],
    ),
    cmd(
        "tee",
        "split output to a file",
        &[("-a", "append")],
        &["file"],
    ),
    cmd("which", "find a command on PATH", &[], &["command"]),
    cmd("env", "show environment variables", &[], &[]),
    cmd(
        "export",
        "set an environment variable",
        &[],
        &["NAME=value"],
    ),
    cmd("source", "run a script in this shell", &[], &["script"]),
    cmd(
        "sudo",
        "run as root",
        &[("-u", "run as another user")],
        &["command"],
    ),
    cmd(
        "nohup",
        "keep a command alive after logout",
        &[],
        &["command"],
    ),
    cmd(
        "crontab",
        "edit scheduled jobs",
        &[("-l", "list"), ("-e", "edit")],
        &[],
    ),
    cmd(
        "ip",
        "network configuration",
        &[("-brief", "one line per interface")],
        &["object (addr, link, route)"],
    ),
    cmd(
        "ping",
        "test reachability",
        &[("-c", "count"), ("-W", "timeout"), ("-i", "interval")],
        &["host"],
    ),
    cmd(
        "ss",
        "show sockets and ports",
        &[
            ("-t", "tcp"),
            ("-u", "udp"),
            ("-l", "listening"),
            ("-p", "show process"),
            ("-n", "numeric"),
        ],
        &[],
    ),
    cmd(
        "netstat",
        "show connections (legacy)",
        &[
            ("-t", "tcp"),
            ("-u", "udp"),
            ("-l", "listening"),
            ("-p", "process"),
            ("-n", "numeric"),
        ],
        &[],
    ),
    cmd(
        "lsof",
        "list open files and sockets",
        &[("-i", "network only"), ("-p", "process id")],
        &[],
    ),
    cmd(
        "mount",
        "mount a filesystem",
        &[],
        &["device", "mount point"],
    ),
    cmd("umount", "unmount a filesystem", &[], &["mount point"]),
    cmd(
        "dd",
        "copy raw data",
        &[
            ("if=", "input"),
            ("of=", "output"),
            ("bs=", "block size"),
            ("status=", "verbosity"),
        ],
        &[],
    ),
    cmd(
        "watch",
        "rerun a command every few seconds",
        &[("-n", "interval")],
        &["command"],
    ),
    cmd("history", "show previous commands", &[], &[]),
    cmd("man", "read a manual page", &[], &["command"]),
    cmd(
        "echo",
        "print text",
        &[("-n", "no trailing newline"), ("-e", "interpret escapes")],
        &["text"],
    ),
    cmd("date", "show or format the date", &[], &["format"]),
    cmd("uptime", "show how long the machine has been on", &[], &[]),
    cmd("whoami", "print your user name", &[], &[]),
    cmd("hostname", "print the machine name", &[], &[]),
    cmd(
        "uname",
        "print kernel information",
        &[("-a", "everything"), ("-r", "kernel release")],
        &[],
    ),
    cmd("lscpu", "show processor details", &[], &[]),
    cmd("lspci", "list PCI devices", &[], &[]),
    cmd("sensors", "show temperatures", &[], &[]),
    cmd(
        "upower",
        "battery and power info",
        &[("-i", "show a device"), ("-e", "enumerate devices")],
        &[],
    ),
    cmd(
        "nmcli",
        "NetworkManager control",
        &[("-t", "terse output"), ("-f", "field list")],
        &["object (radio, device, connection)"],
    ),
    cmd(
        "rfkill",
        "enable or disable radios",
        &[],
        &["block or unblock", "wifi or bluetooth"],
    ),
    cmd(
        "pactl",
        "control PulseAudio",
        &[],
        &["command (set-sink-volume, set-sink-mute)"],
    ),
    cmd(
        "amixer",
        "control ALSA volume",
        &[("-q", "quiet")],
        &["command (sset)"],
    ),
    cmd(
        "brightnessctl",
        "control screen brightness",
        &[],
        &["command (set)"],
    ),
    cmd(
        "shutdown",
        "shut down or restart",
        &[
            ("-h", "halt"),
            ("-r", "restart"),
            ("-c", "cancel"),
            ("-t", "delay"),
        ],
        &["time (+N minutes, now)"],
    ),
    cmd("reboot", "restart the machine", &[], &[]),
    cmd("poweroff", "shut the machine down", &[], &[]),
    cmd(
        "xdg-open",
        "open a file or URL in its default app",
        &[],
        &["file or URL"],
    ),
    cmd(
        "numfmt",
        "reformat numbers",
        &[("--field", "which column"), ("--to", "unit to convert to")],
        &[],
    ),
];

fn split_command(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    cur.push(ch);
                }
            }
            None => match ch {
                '\'' | '"' => quote = Some(ch),
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn operator_meaning(tok: &str) -> Option<&'static str> {
    Some(match tok {
        "|" => "pipe: feed the output into the next command",
        "||" => "or: run the next command only if this one fails",
        "&&" => "and: run the next command only if this one succeeds",
        ";" => "then run the next command",
        "&" => "run in the background",
        ">" => "write output to a file (overwrite)",
        ">>" => "append output to a file",
        "<" => "read input from a file",
        "2>" => "send errors to a file",
        "2>&1" => "send errors where normal output goes",
        "<<" => "read input until a marker line",
        _ => return None,
    })
}

pub fn explain(command: &str) -> Explained {
    let tokens = split_command(command);
    let mut details: Vec<(String, String)> = Vec::new();
    let mut idx = 0;

    while idx < tokens.len() {
        let word = tokens[idx].as_str();
        let meaning = match word {
            "sudo" => Some("run the next command as root"),
            "doas" => Some("run the next command as root"),
            "time" => Some("also report how long it takes"),
            "nohup" => Some("keep it running after you log out"),
            "exec" => Some("replace this shell with the command"),
            _ => None,
        };
        match meaning {
            Some(m) => {
                details.push((word.to_string(), m.to_string()));
                idx += 1;
            }
            None => break,
        }
    }

    let program = tokens.get(idx).cloned().unwrap_or_default();
    if program.is_empty() {
        return Explained {
            program,
            summary: String::new(),
            details,
        };
    }
    let info = COMMANDS.iter().find(|c| c.name == program);
    let summary = info
        .map(|i| i.summary.to_string())
        .unwrap_or_else(|| format!("runs the {program} command"));
    idx += 1;

    let mut positional_index = 0usize;
    let mut saw_subcommand = false;

    while idx < tokens.len() {
        let tok = tokens[idx].clone();
        if let Some(op) = operator_meaning(&tok) {
            details.push((tok, op.to_string()));
            idx += 1;
            continue;
        }
        if let Some(info) = info {
            if !saw_subcommand && !tok.starts_with('-') {
                if let Some((_sub, meaning)) = info.subcommands.iter().find(|(s, _)| *s == tok) {
                    details.push((tok.clone(), meaning.to_string()));
                    saw_subcommand = true;
                    idx += 1;
                    continue;
                }
            }
            if let Some(rest) = tok.strip_prefix("--") {
                let base = format!("--{}", rest.split('=').next().unwrap_or(rest));
                if let Some((_flag, meaning)) = info.flags.iter().find(|(f, _)| *f == base) {
                    details.push((base, meaning.to_string()));
                    idx += 1;
                    continue;
                }
            } else if tok.starts_with('-') && tok.len() > 1 {
                let mut found_any = false;
                for ch in tok.chars().skip(1) {
                    let key = format!("-{ch}");
                    if let Some((flag, meaning)) = info.flags.iter().find(|(f, _)| *f == key) {
                        details.push(((*flag).to_string(), meaning.to_string()));
                        found_any = true;
                    }
                }
                if found_any {
                    idx += 1;
                    continue;
                }
            }
            let desc = info
                .positionals
                .get(positional_index)
                .copied()
                .unwrap_or("argument");
            details.push((tok, desc.to_string()));
            positional_index += 1;
        } else {
            details.push((tok, "argument".to_string()));
        }
        idx += 1;
    }

    Explained {
        program,
        summary,
        details,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quotes() {
        assert_eq!(
            split_command("find . -name '*.rs'"),
            ["find", ".", "-name", "*.rs"]
        );
    }

    #[test]
    fn explains_tar_flags() {
        let e = explain("tar -xzvf backup.tar.gz");
        assert!(e.summary.contains("archive"));
        let flags: Vec<&str> = e.details.iter().map(|(p, _)| p.as_str()).collect();
        assert!(flags.contains(&"-x"));
        assert!(flags.contains(&"-z"));
        assert!(flags.contains(&"-f"));
        assert!(flags.contains(&"backup.tar.gz"));
    }

    #[test]
    fn explains_find_expression() {
        let e = explain("find . -name '*.rs' -mtime -7");
        let flags: Vec<&str> = e.details.iter().map(|(p, _)| p.as_str()).collect();
        assert!(flags.contains(&"-name"));
        assert!(flags.contains(&"-mtime"));
    }

    #[test]
    fn explains_git_subcommands() {
        let e = explain("git status");
        assert!(e
            .details
            .iter()
            .any(|(p, m)| p == "status" && m.contains("changed")));
    }

    #[test]
    fn explains_pipes() {
        let e = explain("ps aux | grep firefox");
        assert!(e.details.iter().any(|(p, _)| p == "|"));
    }

    #[test]
    fn unknown_commands_still_work() {
        let e = explain("frobnicate --loudly");
        assert_eq!(e.program, "frobnicate");
        assert!(!e.details.is_empty());
    }
}
