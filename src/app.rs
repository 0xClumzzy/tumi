//! Ties everything together: parse a request, pick a plan, confirm, run.

use std::path::Path;

use crate::chat::{self, FollowUp};
use crate::cli::Options;
use crate::config::Config;
use crate::engine::{self, Env};
use crate::exec;
use crate::history::{format_time, History};
use crate::i18n::{detect, t, Lang, Msg};
use crate::safety::{self, Guard, Risk};
use crate::shellcfg::{self, ShellConfig};
use crate::ui::{Style, Tone, Ui};

struct Plan {
    rule: String,
    command: String,
    explanation: String,
    risk: Risk,
    confidence: f32,
}

pub struct App {
    pub ui: Ui,
    pub config: Config,
    pub env: Env,
    pub lang: Lang,
    pub dry_run: bool,
    pub yes: bool,
    pub force: bool,
    pub json: bool,
    pub history: History,
    /// Aliases and functions read from the user's shell files.
    pub shellcfg: ShellConfig,
    /// True while the interactive REPL is running.
    pub interactive: bool,
}

impl App {
    pub fn new(opts: &Options) -> App {
        let ui = Ui::new(opts.no_color, opts.quiet);
        let config = Config::load();
        if let Some(code) = &opts.lang {
            if Lang::from_code(code).is_none() {
                ui.warn(&format!("unknown language “{code}”, using English"));
            }
        }
        let lang = opts
            .lang
            .as_deref()
            .and_then(Lang::from_code)
            .or(config.lang)
            .unwrap_or(Lang::En);
        let mut env = Env::detect();
        env.lang = lang;
        env.trash = config.trash;
        env.words = config.words.clone();
        let shellcfg = shellcfg::load(&config.include, &env.home);
        App {
            ui,
            config,
            env,
            lang,
            dry_run: opts.dry_run,
            yes: opts.yes,
            force: opts.force,
            json: opts.json,
            history: History::load(),
            shellcfg,
            interactive: false,
        }
    }

    /// Handle one request. Returns the process exit code.
    pub fn handle(&mut self, request: &str) -> i32 {
        let request = request.trim();
        if request.is_empty() {
            return 1;
        }
        let detected = detect(request);
        if detected != Lang::En {
            self.lang = detected;
            self.env.lang = detected;
        }

        if let Some(follow) = chat::follow_up(request) {
            return self.run_follow_up(follow);
        }
        if !self.json {
            if let Some(reply) = chat::reply(request) {
                self.ui.say(reply);
                return 0;
            }
        }

        if let Some(command) = explain_request(request) {
            return self.run_explain(&command);
        }

        let plan = if let Some(plan) = self.custom_match(request) {
            plan
        } else if let Some(m) = engine::resolve(request, &self.env) {
            Plan {
                rule: m.rule.to_string(),
                command: m.command,
                explanation: m.explanation,
                risk: m.risk,
                confidence: m.confidence,
            }
        } else if let Some(plan) = self.shell_match(request) {
            plan
        } else if let Some(plan) = self.hook_match(request) {
            plan
        } else {
            self.no_match(request);
            return 4;
        };
        self.execute_plan(plan, request)
    }

    fn custom_match(&self, request: &str) -> Option<Plan> {
        for rule in &self.config.rules {
            let Some(captures) = engine::match_custom(&rule.match_phrase, request, &self.env)
            else {
                continue;
            };
            // Skip rules whose template asks for something the match never captures.
            if !placeholders_known(&rule.run, &captures) {
                continue;
            }
            let command = fill_template(&rule.run, &captures, true);
            let explanation = match &rule.explain {
                Some(explain) if placeholders_known(explain, &captures) => {
                    fill_template(explain, &captures, false)
                }
                Some(_) => continue,
                None => format!("Runs your custom rule for “{}”.", rule.match_phrase),
            };
            return Some(Plan {
                rule: "custom".into(),
                command,
                explanation,
                risk: rule.risk,
                confidence: 1.0,
            });
        }

        let first = request
            .split_whitespace()
            .next()?
            .trim_matches(|c: char| c == '"' || c == '\'')
            .to_lowercase();
        if let Some((name, command)) = self.config.aliases.iter().find(|(name, _)| name == &first) {
            let rest: Vec<&str> = request.split_whitespace().skip(1).collect();
            let command = if rest.is_empty() {
                command.clone()
            } else {
                format!("{command} {}", rest.join(" "))
            };
            return Some(Plan {
                rule: "alias".into(),
                command: command.clone(),
                explanation: format!("Runs your alias “{name}”."),
                risk: risk_for(&command, &self.env.home),
                confidence: 1.0,
            });
        }
        None
    }

    /// Aliases and functions from the user's shell files, matched by the
    /// first word so `gcom fix things` calls `gcom` with arguments.
    fn shell_match(&self, request: &str) -> Option<Plan> {
        // Shell aliases are literal words, so do not run them through the
        // slang normalizer (`r` is an alias, not the word "are").
        let first = request
            .split_whitespace()
            .next()?
            .trim_matches(|c: char| c == '"' || c == '\'')
            .to_lowercase();
        let rest: Vec<&str> = request.split_whitespace().skip(1).collect();
        let with_args = |command: &str| {
            if rest.is_empty() {
                command.to_string()
            } else {
                format!("{command} {}", rest.join(" "))
            }
        };

        if let Some((name, _)) = self.shellcfg.functions.iter().find(|(n, _)| n == &first) {
            return Some(Plan {
                rule: "function".into(),
                command: with_args(name),
                explanation: format!("Runs your shell function “{name}”."),
                risk: Risk::Confirm,
                confidence: 1.0,
            });
        }
        if let Some((name, command)) = self.shellcfg.aliases.iter().find(|(n, _)| n == &first) {
            return Some(Plan {
                rule: "shell alias".into(),
                command: with_args(command),
                explanation: format!("Runs your shell alias “{name}”."),
                risk: Risk::Confirm,
                confidence: 1.0,
            });
        }
        None
    }

    /// Ask the user's hook script for a command when nothing else matched.
    fn hook_match(&self, request: &str) -> Option<Plan> {
        let hook = self.config.hook.as_ref()?;
        let script = crate::util::expand_tilde(hook, &self.env.home);
        let output = std::process::Command::new("bash")
            .arg(&script)
            .arg(request)
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let command = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if command.is_empty() {
            return None;
        }
        Some(Plan {
            rule: "hook".into(),
            command,
            explanation: "Runs your hook rule.".into(),
            risk: Risk::Confirm,
            confidence: 1.0,
        })
    }

    fn execute_plan(&mut self, plan: Plan, request: &str) -> i32 {
        let mut risk = plan.risk;

        match safety::guard(&plan.command, &self.env.home) {
            Guard::Refuse(reason) => {
                if self.json {
                    self.print_json(request, &plan, Some(&reason));
                }
                self.ui
                    .error(&format!("{} {reason}", t(self.lang, Msg::Refused)));
                return 5;
            }
            Guard::Warn(reason) => {
                if self.force {
                    self.ui
                        .warn(&format!("{reason} (continuing because of --force)"));
                } else {
                    if risk < Risk::Confirm {
                        risk = Risk::Confirm;
                    }
                    self.ui.warn(&reason);
                }
            }
            Guard::Ok => {}
        }

        if !self.json {
            let show_explanation = self.config.explain && self.config.simplify == 0;
            let explanation = if show_explanation {
                plan.explanation.as_str()
            } else {
                ""
            };
            self.ui.preview(&plan.command, explanation, risk);
        } else {
            self.print_json(request, &plan, None);
        }

        if self.dry_run {
            self.history.record("dry", request, &plan.command, "");
            if !self.json {
                self.ui.dim(t(self.lang, Msg::DryRun));
            }
            return 0;
        }

        if risk != Risk::Safe && !self.yes && self.config.confirm {
            if self.json {
                eprintln!("  {}", t(self.lang, Msg::NeedYes));
                return 3;
            }
            match self.ui.confirm(self.lang) {
                Some(true) => {}
                Some(false) => {
                    self.ui.dim(t(self.lang, Msg::Cancelled));
                    return 130;
                }
                None => {
                    self.ui.warn(t(self.lang, Msg::NeedYes));
                    return 3;
                }
            }
        }

        if !self.json && !self.ui.is_quiet() {
            // Let the command's own output breathe, away from the preview.
            println!();
        }
        let started = std::time::Instant::now();
        let outcome = exec::run(&plan.command, &self.config.rc, &self.env.home, &self.ui);
        let took = human_duration(started.elapsed());
        let status = if outcome.code == 0 { "ok" } else { "fail" };
        self.history
            .record(status, request, &plan.command, &outcome.stderr);
        if !self.json {
            if outcome.code != 0 {
                self.ui.failed(outcome.code, &took);
            } else if self.interactive && !self.ui.is_quiet() {
                self.ui.done(&took);
            }
        }
        outcome.code
    }

    /// `tumi fix`: read the last failure and suggest a corrective command.
    pub fn run_fix(&mut self) -> i32 {
        let Some(last) = self
            .history
            .entries()
            .iter()
            .rev()
            .find(|entry| entry.status == "fail")
            .cloned()
        else {
            self.ui.dim("nothing failed recently");
            return 0;
        };
        let Some(fix) = crate::fixer::analyze(&last.command, &last.error, &self.env) else {
            self.ui.dim(&format!("no fix for “{}” yet", last.command));
            return 1;
        };
        self.ui.info(&format!(
            "last failure: {}",
            self.ui.highlight(&last.command)
        ));
        self.ui.warn(&fix.why);
        let plan = Plan {
            rule: "fix".into(),
            command: fix.command,
            explanation: fix.why,
            risk: Risk::Confirm,
            confidence: 1.0,
        };
        self.execute_plan(plan, &last.request)
    }

    fn no_match(&self, request: &str) {
        if self.json {
            println!(
                "{{\"input\":{},\"matched\":false,\"lang\":\"{}\"}}",
                json_escape(request),
                self.lang.code()
            );
            return;
        }
        self.ui.error(t(self.lang, Msg::NoMatch));
        let suggestions = engine::suggest(request, &self.env, 3);
        if !suggestions.is_empty() {
            self.ui.dim("maybe you mean:");
            for s in suggestions {
                self.ui.info(&format!("  tumi {s}"));
            }
        }
        self.ui.dim("run `tumi rules` to see everything I know");
    }

    fn print_json(&self, request: &str, plan: &Plan, refused: Option<&str>) {
        let risk = match plan.risk {
            Risk::Safe => "safe",
            Risk::Confirm => "confirm",
            Risk::Dangerous => "dangerous",
        };
        let mut out = format!(
            "{{\"input\":{},\"rule\":{},\"command\":{},\"explanation\":{},\"risk\":\"{}\",\"lang\":\"{}\",\"confidence\":{:.2},\"dry_run\":{},\"matched\":true",
            json_escape(request),
            json_escape(&plan.rule),
            json_escape(&plan.command),
            json_escape(&plan.explanation),
            risk,
            self.lang.code(),
            plan.confidence,
            self.dry_run
        );
        if let Some(reason) = refused {
            out.push_str(&format!(",\"refused\":{}", json_escape(reason)));
        }
        out.push('}');
        println!("{out}");
    }

    pub fn run_explain(&self, command: &str) -> i32 {
        if command.trim().is_empty() {
            self.ui
                .error("explain needs a command, e.g. `tumi explain tar -xzf backup.tar.gz`");
            return 2;
        }
        let explained = engine::explain::explain(command);
        println!("  {}", self.ui.highlight(command));
        println!(
            "    {} {}",
            self.ui.paint(Style::Bold, &explained.program),
            self.ui.paint(Style::Dim, &format!("- {}", explained.summary))
        );
        for (part, meaning) in explained.details {
            let tone = if part.starts_with('-') {
                Tone::Flag
            } else {
                Tone::Subcommand
            };
            println!(
                "    {:<18} {}",
                self.ui.tone(tone, &part),
                self.ui.paint(Style::Dim, &meaning)
            );
        }
        0
    }

    pub fn run_history(&mut self, limit: Option<usize>, clear: bool) -> i32 {
        if clear {
            return match self.history.clear() {
                Ok(()) => {
                    self.ui.info("history cleared");
                    0
                }
                Err(err) => {
                    self.ui.error(&format!("could not clear history: {err}"));
                    1
                }
            };
        }
        if self.history.entries().is_empty() {
            self.ui.dim("no history yet");
            return 0;
        }
        let n = limit.unwrap_or(20);
        let entries: Vec<_> = self
            .history
            .entries()
            .iter()
            .rev()
            .take(n)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        for entry in entries {
            println!(
                "  {}  {}",
                self.ui.paint(Style::Dim, &format_time(entry.timestamp)),
                entry.request
            );
            println!("       {}", self.ui.highlight(&entry.command));
        }
        0
    }

    pub fn run_again(&mut self) -> i32 {
        let Some(last) = self.history.last().cloned() else {
            self.ui.dim("nothing to repeat yet");
            return 0;
        };
        let plan = Plan {
            rule: "again".into(),
            command: last.command.clone(),
            explanation: format!("Re-runs: {}", last.request),
            risk: Risk::Confirm,
            confidence: 1.0,
        };
        self.execute_plan(plan, &last.request)
    }

    /// Chat follow-ups: "again", "do that in downloads", "what did you do".
    fn run_follow_up(&mut self, follow: FollowUp) -> i32 {
        match follow {
            FollowUp::Again => self.run_again(),
            FollowUp::ShowLast => self.show_last(),
            FollowUp::InDir(dir) => self.run_last_in_dir(&dir),
        }
    }

    fn show_last(&mut self) -> i32 {
        let Some(last) = self.history.last().cloned() else {
            self.ui.dim("nothing yet - ask me something first");
            return 0;
        };
        self.ui.info(&format!(
            "last was: {}",
            self.ui.highlight(&last.command)
        ));
        self.ui.dim(&format!("for: {}", last.request));
        0
    }

    /// Re-run the last command inside another folder.
    fn run_last_in_dir(&mut self, dir: &str) -> i32 {
        let Some(last) = self.history.last().cloned() else {
            self.ui.dim("nothing to repeat yet - ask me something first");
            return 0;
        };
        let path = crate::util::expand_tilde(dir, &self.env.home);
        if !Path::new(&path).is_dir() {
            self.ui.warn(&format!("no folder at {path}"));
            return 1;
        }
        let plan = Plan {
            rule: "same, elsewhere".into(),
            command: format!("cd {} && {}", crate::util::shq(&path), last.command),
            explanation: format!("Re-runs “{}” in {}.", last.request, path),
            risk: Risk::Confirm,
            confidence: 1.0,
        };
        self.execute_plan(plan, &format!("{} in {dir}", last.request))
    }
}

fn human_duration(took: std::time::Duration) -> String {
    let secs = took.as_secs_f64();
    if secs < 1.0 {
        format!("{}ms", took.as_millis())
    } else if secs < 60.0 {
        format!("{secs:.1}s")
    } else {
        format!("{}m {:02}s", took.as_secs() / 60, took.as_secs() % 60)
    }
}

fn explain_request(request: &str) -> Option<String> {
    let lower = request.trim().to_lowercase();
    let rest = lower.strip_prefix("what does ")?;
    let command = rest.strip_suffix(" do")?;
    let command = command.trim();
    if command.is_empty() {
        None
    } else {
        Some(command.to_string())
    }
}

/// True when every `{placeholder}` in `template` was captured by the match.
fn placeholders_known(template: &str, captures: &[(String, String)]) -> bool {
    crate::util::placeholders(template)
        .iter()
        .all(|name| captures.iter().any(|(captured, _)| captured == name))
}

/// Replace `{name}` with captured values. Shell commands get quoted values;
/// explanations get them as-is.
fn fill_template(template: &str, captures: &[(String, String)], quote: bool) -> String {
    let mut out = template.to_string();
    for (name, value) in captures {
        let replacement = if quote {
            crate::util::shq(value)
        } else {
            value.clone()
        };
        out = out.replace(&format!("{{{name}}}"), &replacement);
    }
    out
}

/// `tumi env`: show what tumi sees about this machine.
pub fn env_report(json: bool) -> i32 {
    let env = Env::detect();
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "-".into());
    let browser = std::env::var("BROWSER").unwrap_or_else(|_| "-".into());
    let audio = crate::sysinfo::audio_tool().unwrap_or("-");
    let clipboard = crate::sysinfo::clipboard_tool(env.session).unwrap_or("-");
    let screenshot = crate::sysinfo::screenshot_tool(env.session, &env.desktop).unwrap_or("-");
    let trash = if crate::sysinfo::trash_available() {
        "yes"
    } else {
        "no"
    };
    let project_kind = env.project.as_ref().map(|p| p.kind.name()).unwrap_or("-");
    let project_root = env
        .project
        .as_ref()
        .map(|p| p.root.display().to_string())
        .unwrap_or_else(|| "-".into());
    let branch = env.git_branch.clone().unwrap_or_else(|| "-".into());
    let compose = env
        .compose
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "-".into());

    if json {
        println!(
            "{{\"version\":{},\"distro\":{},\"package_manager\":{},\"shell\":{},\"session\":{},\"desktop\":{},\"editor\":{},\"browser\":{},\"trash\":{},\"screenshot\":{},\"audio\":{},\"clipboard\":{},\"project\":{{\"kind\":{},\"root\":{},\"git_branch\":{},\"compose\":{}}}}}",
            json_escape(env!("CARGO_PKG_VERSION")),
            json_escape(&crate::sysinfo::os_name()),
            json_escape(env.distro.name()),
            json_escape(&env.shell),
            json_escape(env.session.name()),
            json_escape(&env.desktop),
            json_escape(&editor),
            json_escape(&browser),
            json_escape(trash),
            json_escape(screenshot),
            json_escape(audio),
            json_escape(clipboard),
            json_escape(project_kind),
            json_escape(&project_root),
            json_escape(&branch),
            json_escape(&compose),
        );
        return 0;
    }

    let session = if env.desktop.is_empty() {
        env.session.name().to_string()
    } else {
        format!("{} ({})", env.session.name(), env.desktop)
    };
    println!("  tumi {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("  system");
    println!("    {:<12} {}", "distro", crate::sysinfo::os_name());
    println!("    {:<12} {}", "packages", env.distro.name());
    println!("    {:<12} {}", "shell", env.shell);
    println!("    {:<12} {session}", "session");
    println!();
    println!("  project");
    println!("    {:<12} {project_kind}", "kind");
    println!("    {:<12} {project_root}", "root");
    println!("    {:<12} {branch}", "git branch");
    println!("    {:<12} {compose}", "compose");
    println!();
    println!("  tools");
    println!("    {:<12} {editor}", "editor");
    println!("    {:<12} {browser}", "browser");
    println!("    {:<12} {trash}", "trash");
    println!("    {:<12} {screenshot}", "screenshot");
    println!("    {:<12} {audio}", "audio");
    println!("    {:<12} {clipboard}", "clipboard");
    0
}

fn risk_for(command: &str, home: &Path) -> Risk {
    match safety::guard(command, home) {
        Guard::Ok => Risk::Safe,
        Guard::Warn(_) => Risk::Confirm,
        Guard::Refuse(_) => Risk::Dangerous,
    }
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_specials() {
        assert_eq!(json_escape("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
        assert_eq!(json_escape("plain"), "\"plain\"");
    }

    #[test]
    fn explain_requests_are_recognized() {
        assert_eq!(
            explain_request("what does tar -xzf x.tar.gz do"),
            Some("tar -xzf x.tar.gz".into())
        );
        assert_eq!(explain_request("what does this do?"), None);
    }

    #[test]
    fn templates_fill_and_quote() {
        let captures = [
            ("app".to_string(), "my app".to_string()),
            ("path".to_string(), "/tmp/x".to_string()),
        ];
        assert_eq!(
            fill_template("deploy {app} from {path}", &captures, true),
            "deploy 'my app' from /tmp/x"
        );
        assert_eq!(
            fill_template("Deploys {app}.", &captures, false),
            "Deploys my app."
        );
        assert!(placeholders_known("{app}", &captures));
        assert!(!placeholders_known("{missing}", &captures));
    }
}
