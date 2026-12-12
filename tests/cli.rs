//! End-to-end tests: run the real binary with an isolated HOME and config.

use std::path::PathBuf;
use std::process::{Command, Output};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Sandbox {
        let root = std::env::temp_dir().join(format!("tumi-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::create_dir_all(root.join("data")).unwrap();
        Sandbox { root }
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_in(&self.root.clone(), args)
    }

    fn run_in(&self, dir: &std::path::Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tumi"))
            .args(args)
            .current_dir(dir)
            .env("HOME", self.root.join("home"))
            .env("XDG_CONFIG_HOME", self.root.join("config"))
            .env("XDG_DATA_HOME", self.root.join("data"))
            .env("NO_COLOR", "1")
            .env("TERM", "dumb")
            .output()
            .expect("could not run tumi")
    }

    fn write_config(&self, text: &str) {
        let dir = self.root.join("config/tumi");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config"), text).unwrap();
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, text).unwrap();
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

#[test]
fn completions_print_a_script() {
    let sb = Sandbox::new("completions");

    let out = sb.run(&["completions", "bash"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("complete -F _tumi tumi"));

    let out = sb.run(&["completions", "zsh"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("#compdef tumi"));

    let out = sb.run(&["completions", "fish"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("complete -c tumi"));

    let out = sb.run(&["completions", "powershell"]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("bash, zsh or fish"));
}

#[test]
fn rules_show_details() {
    let sb = Sandbox::new("rules-show");

    let out = sb.run(&["rules", "install"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("install"), "{text}");
    assert!(text.contains("{apps}"), "{text}");
    assert!(text.contains("slots"), "{text}");

    let out = sb.run(&["rules", "show", "install"]);
    assert_eq!(code(&out), 0);

    let out = sb.run(&["rules", "no-such-rule"]);
    assert_eq!(code(&out), 1);
    assert!(stderr(&out).contains("no rule named"), "{}", stderr(&out));
}

#[test]
fn version_and_help() {
    let sb = Sandbox::new("version");
    let out = sb.run(&["--version"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("tumi"));

    let out = sb.run(&["--help"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("USAGE"));
    assert!(text.contains("tumi install vlc and gimp"));
}

#[test]
fn dry_run_install() {
    let sb = Sandbox::new("install");
    let out = sb.run(&["-n", "install", "vlc", "and", "gimp"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out).to_lowercase();
    assert!(text.contains("install"), "{text}");
    assert!(text.contains("vlc") && text.contains("gimp"), "{text}");
    assert!(text.contains("dry run"), "{text}");
}

#[test]
fn slang_understood() {
    let sb = Sandbox::new("slang");
    let out = sb.run(&["-n", "whats", "eating", "my", "ram"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("ps aux"));
}

#[test]
fn find_by_extension_size_and_folder() {
    let sb = Sandbox::new("find");
    let out = sb.run(&["-n", "find pdfs bigger than 5mb in downloads"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("find"), "{text}");
    assert!(text.contains("Downloads"), "{text}");
    assert!(text.contains("*.pdf"), "{text}");
    assert!(text.contains("-size +5M"), "{text}");
}

#[test]
fn delete_paths_and_refuse_catastrophes() {
    let sb = Sandbox::new("delete");
    let out = sb.run(&["-n", "delete", "notes.txt"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("notes.txt"));

    let out = sb.run(&["-n", "delete", "/"]);
    assert_eq!(code(&out), 5);
    assert!(stderr(&out).contains("system-critical"), "{}", stderr(&out));
}

#[test]
fn unknown_requests_exit_4() {
    let sb = Sandbox::new("nomatch");
    let out = sb.run(&["-n", "flibbertigibbet"]);
    assert_eq!(code(&out), 4);
    assert!(
        stderr(&out).contains("don't understand"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn json_output_is_machine_readable() {
    let sb = Sandbox::new("json");
    let out = sb.run(&["-n", "--json", "install", "vlc"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.trim_start().starts_with('{'), "{text}");
    assert!(text.contains("\"command\""), "{text}");
    assert!(text.contains("\"matched\":true"), "{text}");
}

#[test]
fn explain_mode() {
    let sb = Sandbox::new("explain");
    let out = sb.run(&["explain", "tar", "-xzf", "backup.tar.gz"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("archive"), "{text}");
    assert!(text.contains("extract"), "{text}");
}

#[test]
fn history_is_recorded_and_listed() {
    let sb = Sandbox::new("history");
    let out = sb.run(&["-n", "battery"]);
    assert_eq!(code(&out), 0);
    let out = sb.run(&["history"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("battery"));
}

#[test]
fn custom_rules_and_aliases_from_config() {
    let sb = Sandbox::new("config");
    sb.write_config(
        "[alias]\nll = ls -la\n\n[rule]\nmatch = deploy the site\nrun = ./deploy.sh\nexplain = Deploys it.\nrisk = safe\n",
    );
    let out = sb.run(&["-n", "deploy", "the", "site"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("./deploy.sh"), "{}", stdout(&out));

    let out = sb.run(&["-n", "ll"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("ls -la"), "{}", stdout(&out));
}

#[test]
fn quiet_prints_only_the_command() {
    let sb = Sandbox::new("quiet");
    let out = sb.run(&["-n", "-q", "battery"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.contains("upower"), "{text}");
    assert!(!text.contains("battery level"), "{text}");
}

#[test]
fn typos_are_tolerated() {
    let sb = Sandbox::new("typo");
    let out = sb.run(&["-n", "instal", "vlc"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("vlc"));
}

#[test]
fn risky_commands_need_confirmation_without_a_tty() {
    let sb = Sandbox::new("confirm");
    let out = sb.run(&["install", "vlc"]);
    assert_eq!(code(&out), 3);
    assert!(stderr(&out).contains("confirmation"), "{}", stderr(&out));
}

#[test]
fn imports_an_older_config() {
    let sb = Sandbox::new("import");
    sb.write(
        "config/legacy/config",
        "lang=auto\nconfirm_delete=no\ntrash=no\nexplain=no\nsimplify=1\n",
    );
    let source = sb.path("config/legacy/config");
    let out = sb.run(&["config", "--import", source.to_str().unwrap()]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("imported"), "{}", stdout(&out));

    let written = std::fs::read_to_string(sb.path("config/tumi/config")).unwrap();
    assert!(written.contains("trash = no"), "{written}");
    assert!(written.contains("explain = no"), "{written}");

    // trash=no means deletes use rm instead of the trash.
    let out = sb.run(&["-n", "delete", "notes.txt"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("rm -rf"), "{}", stdout(&out));
}

#[test]
fn hook_script_can_provide_commands() {
    let sb = Sandbox::new("hook");
    sb.write(
        "config/tumi/hooks.sh",
        "#!/usr/bin/env bash\n[[ \"$1\" == *deploy* ]] && { echo 'echo deploying'; exit 0; }\nexit 1\n",
    );
    let hooks = sb.path("config/tumi/hooks.sh");
    sb.write_config(&format!("hook = {}\n", hooks.display()));

    let out = sb.run(&["-n", "deploy the app"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("echo deploying"), "{}", stdout(&out));
}

#[test]
fn short_forms_still_work() {
    let sb = Sandbox::new("shortforms");
    for (request, expected) in [
        ("mem", "free -h"),
        ("cpu", "lscpu"),
        ("disk", "df -h"),
        ("logs", "journalctl"),
        ("ports", "ss -tulpn"),
        ("battery", "upower"),
        ("who", "who"),
        ("processes", "ps aux"),
    ] {
        let out = sb.run(&["-n", request]);
        assert_eq!(code(&out), 0, "request: {request}");
        assert!(
            stdout(&out).contains(expected),
            "{request}: {}",
            stdout(&out)
        );
    }
}

#[test]
fn included_shell_files_are_used_live() {
    let sb = Sandbox::new("include");
    let aliases = sb.path("shell/aliases.sh");
    sb.write(
        "shell/aliases.sh",
        "alias ll='ls -la'\ngcom() {\n  git add -A\n}\n",
    );
    sb.write_config(&format!(
        "include = {}\nrc = {}\n",
        aliases.display(),
        aliases.display()
    ));

    let out = sb.run(&["-n", "ll"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("ls -la"), "{}", stdout(&out));

    let out = sb.run(&["-n", "gcom hello"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("gcom hello"), "{}", stdout(&out));
}

#[test]
fn rc_files_are_sourced_before_running() {
    let sb = Sandbox::new("rc");
    let functions = sb.path("shell/functions.sh");
    sb.write(
        "shell/functions.sh",
        "greet() { echo hello-from-function; }\n",
    );
    sb.write_config(&format!(
        "include = {}\nrc = {}\n",
        functions.display(),
        functions.display()
    ));

    let out = sb.run(&["-y", "greet"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stdout(&out).contains("hello-from-function"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn import_shell_writes_include_and_rc() {
    let sb = Sandbox::new("import-shell");
    sb.write(
        "shell/aliases.sh",
        "alias zz='echo zed'\nmyfn() {\n  echo fn\n}\n",
    );
    let file = sb.path("shell/aliases.sh");
    let out = sb.run(&["config", "--import-shell", file.to_str().unwrap()]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stdout(&out).contains("1 aliases and 1 functions"),
        "{}",
        stdout(&out)
    );

    let written = std::fs::read_to_string(sb.path("config/tumi/config")).unwrap();
    assert!(written.contains("include = "), "{written}");
    assert!(written.contains("rc = "), "{written}");
}

#[test]
fn config_can_be_linked_into_dotfiles() {
    let sb = Sandbox::new("link");
    let target = sb.path("Dotfiles/.config/tumi");
    sb.write_config("confirm = true\n");

    let out = sb.run(&["config", "--link", target.to_str().unwrap()]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let source = sb.path("config/tumi");
    let meta = std::fs::symlink_metadata(&source).unwrap();
    assert!(meta.file_type().is_symlink());
    assert_eq!(std::fs::read_link(&source).unwrap(), target);
    assert!(
        target.join("config").exists(),
        "old config should move into the target"
    );
}

#[test]
fn custom_rules_support_placeholders() {
    let sb = Sandbox::new("placeholders");
    sb.write_config(
        "[rule]\nmatch = deploy {app}\nrun = ./deploy.sh {app}\nexplain = Deploys {app}.\nrisk = safe\n",
    );
    let out = sb.run(&["-n", "deploy", "myapp"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stdout(&out).contains("./deploy.sh myapp"),
        "{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("Deploys myapp"), "{}", stdout(&out));
}

#[test]
fn rules_and_aliases_can_be_added_from_the_terminal() {
    let sb = Sandbox::new("addrule");
    let out = sb.run(&[
        "rules",
        "add",
        "say hi {name}",
        "echo hi {name}",
        "--explain",
        "Says hi to {name}.",
        "--risk",
        "safe",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let out = sb.run(&["-n", "say", "hi", "sam"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("echo hi sam"), "{}", stdout(&out));

    let out = sb.run(&["alias", "add", "gs", "git status"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let out = sb.run(&["-n", "gs"]);
    assert!(stdout(&out).contains("git status"), "{}", stdout(&out));

    let out = sb.run(&["rules", "remove", "say hi {name}"]);
    assert_eq!(code(&out), 0);
    let out = sb.run(&["-n", "say", "hi", "sam"]);
    assert_eq!(code(&out), 4);
}

#[test]
fn custom_dictionary_words() {
    let sb = Sandbox::new("words");
    let out = sb.run(&["words", "add", "rizz", "show"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let out = sb.run(&["-n", "rizz", "downloads"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("ls -lah"), "{}", stdout(&out));

    let out = sb.run(&["words", "remove", "rizz"]);
    assert_eq!(code(&out), 0);
    let out = sb.run(&["-n", "rizz", "downloads"]);
    assert_eq!(code(&out), 4);
}

#[test]
fn config_check_reports_problems() {
    let sb = Sandbox::new("check");
    sb.write_config("[rule]\nmatch = deploy {app}\nrun = ./deploy.sh {missing}\n");
    let out = sb.run(&["config", "--check"]);
    assert_eq!(code(&out), 1);
    assert!(stdout(&out).contains("missing"), "{}", stdout(&out));

    sb.write_config("[rule]\nmatch = deploy {app}\nrun = ./deploy.sh {app}\n");
    let out = sb.run(&["config", "--check"]);
    assert_eq!(code(&out), 0, "{}", stdout(&out));
}

#[test]
fn env_reports_machine_facts() {
    let sb = Sandbox::new("env");
    let out = sb.run(&["env"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("system"), "{text}");
    assert!(text.contains("tools"), "{text}");

    let out = sb.run(&["--json", "env"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("\"shell\""), "{}", stdout(&out));
}

#[test]
fn project_aware_rules() {
    let sb = Sandbox::new("project");
    sb.write("project/Cargo.toml", "[package]\nname = \"demo\"\n");
    let out = sb.run_in(&sb.path("project"), &["-n", "run the tests"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("cargo test"), "{}", stdout(&out));

    let out = sb.run_in(&sb.path("project"), &["-n", "install dependencies"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("cargo fetch"), "{}", stdout(&out));
}

#[test]
fn fix_suggests_after_a_failure() {
    let sb = Sandbox::new("fix");
    let out = sb.run(&["cat", "/nonexistent/xyz"]);
    assert_ne!(code(&out), 0);
    let out = sb.run(&["-n", "fix"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("ls -la"), "{}", stdout(&out));
}

#[test]
fn chat_small_talk_replies() {
    let sb = Sandbox::new("chat");
    let out = sb.run(&["hi"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("tumi"), "{}", stdout(&out));

    let out = sb.run(&["are", "you", "an", "ai"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("tumi"), "{}", stdout(&out));

    // Real requests still go to the rule engine, not the chat table.
    let out = sb.run(&["-n", "thanks", "now", "install", "vlc"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("vlc"), "{}", stdout(&out));
}

#[test]
fn follow_ups_reuse_the_last_command() {
    let sb = Sandbox::new("followup");
    std::fs::create_dir_all(sb.path("downloads")).unwrap();

    let out = sb.run(&["-n", "battery"]);
    assert_eq!(code(&out), 0);

    let out = sb.run(&["-n", "in", "downloads"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stdout(&out).contains("cd downloads &&"),
        "{}",
        stdout(&out)
    );

    let out = sb.run(&["what", "did", "you", "do"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("last was"), "{}", stdout(&out));

    let out = sb.run(&["-n", "in", "no-such-folder"]);
    assert_eq!(code(&out), 1);
    assert!(stderr(&out).contains("no folder"), "{}", stderr(&out));
}

#[test]
fn rules_and_config_path() {
    let sb = Sandbox::new("rules");
    let out = sb.run(&["rules"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("everything tumi understands"));

    let out = sb.run(&["config", "--path"]);
    assert_eq!(code(&out), 0);
    assert!(
        stdout(&out).trim().ends_with("tumi/config"),
        "{}",
        stdout(&out)
    );
}
