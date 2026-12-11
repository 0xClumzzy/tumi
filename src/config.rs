//! User configuration: `~/.config/tumi/config`.
//!
//! tumi accepts its own keys and the keys used by e ultra, so an old
//! `~/.config/e-ultra/config` can be ported with `tumi config --import`.
//!
//! ```text
//! # global settings
//! lang = en
//! confirm = true
//! explain = true
//! simplify = 0
//! trash = true
//! # hook = ~/.config/tumi/hooks.sh
//!
//! [alias]
//! ll = ls -la
//!
//! [rule]
//! match = deploy the site
//! run = ./deploy.sh
//! explain = Deploys the website.
//! risk = confirm
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use crate::i18n::Lang;
use crate::safety::Risk;
use crate::sysinfo;

/// Starter file written by `tumi config --edit`.
pub const TEMPLATE: &str = "\
# tumi configuration
# lang = en
confirm = true
explain = true
simplify = 0
trash = true
# color = auto

# Run this script for requests the built-in rules don't know:
# it gets the request as $1 and prints a command (exit 0 to accept).
# hook = ~/.config/tumi/hooks.sh

# Shell files to read aliases and functions from (re-read every run),
# and to source before running a command:
# include = ~/.zshrc
# include = ~/.config/bash/aliases.sh
# rc = ~/.config/bash/aliases.sh

# Your own shortcuts:
# [alias]
# ll = ls -la

# Your own rules (checked before the built-in ones):
# [rule]
# match = deploy {app}
# run = ./deploy.sh {app}
# explain = Deploys {app}.
# risk = confirm

# Extra rule packs are loaded from ~/.config/tumi/rules.d/*.conf
";

#[derive(Clone, Debug, PartialEq)]
pub struct CustomRule {
    pub match_phrase: String,
    pub run: String,
    pub explain: Option<String>,
    pub risk: Risk,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub lang: Option<Lang>,
    pub confirm: bool,
    pub color: Option<bool>,
    pub explain: bool,
    /// 0 = full, 1 = fewer words, 2 = as terse as possible.
    pub simplify: u8,
    pub trash: bool,
    /// Optional script that gets a request and prints a command.
    pub hook: Option<String>,
    /// Shell files parsed on every run for aliases and functions.
    pub include: Vec<String>,
    /// Shell files sourced before running a command (so functions exist).
    pub rc: Vec<String>,
    pub aliases: Vec<(String, String)>,
    /// Your own words: `word = canonical meaning`, applied while matching.
    pub words: Vec<(String, String)>,
    pub rules: Vec<CustomRule>,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            lang: None,
            confirm: true,
            color: None,
            explain: true,
            simplify: 0,
            trash: true,
            hook: None,
            include: Vec::new(),
            rc: Vec::new(),
            aliases: Vec::new(),
            words: Vec::new(),
            rules: Vec::new(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        sysinfo::config_dir().join("config")
    }

    /// Where e ultra keeps its settings.
    pub fn e_ultra_path() -> PathBuf {
        sysinfo::config_dir()
            .parent()
            .map(|base| base.join("e-ultra/config"))
            .unwrap_or_else(|| PathBuf::from("e-ultra/config"))
    }

    pub fn load() -> Config {
        let path = Config::path();
        let mut config = match fs::read_to_string(&path) {
            Ok(text) => parse(&text),
            Err(_) => Config::default(),
        };
        if let Some(dir) = path.parent().map(|p| p.join("rules.d")) {
            config.merge_rules_dir(&dir);
        }
        config
    }

    /// Load extra rules/aliases from `rules.d/*.conf`, in file-name order.
    fn merge_rules_dir(&mut self, dir: &Path) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().map(|ext| ext == "conf").unwrap_or(false))
            .collect();
        files.sort();
        for file in files {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            let extra = parse(&text);
            for alias in extra.aliases {
                if !self.aliases.iter().any(|(name, _)| name == &alias.0) {
                    self.aliases.push(alias);
                }
            }
            for (word, meaning) in extra.words {
                set_pair(&mut self.words, &word, &meaning);
            }
            self.rules.extend(extra.rules);
        }
    }

    /// Problems worth a look, for `tumi config --check`.
    pub fn check(&self) -> Vec<String> {
        let mut issues = Vec::new();
        for (index, rule) in self.rules.iter().enumerate() {
            let label = format!("rule #{}", index + 1);
            if rule.match_phrase.trim().is_empty() {
                issues.push(format!("{label}: empty match phrase"));
            }
            if rule.run.trim().is_empty() {
                issues.push(format!("{label}: empty run command"));
            }
            let captured = crate::util::placeholders(&rule.match_phrase);
            for name in crate::util::placeholders(&rule.run) {
                if !captured.contains(&name) {
                    issues.push(format!(
                        "{label} ({}): run uses {{{name}}} but the match never captures it",
                        rule.match_phrase
                    ));
                }
            }
            if let Some(explain) = &rule.explain {
                for name in crate::util::placeholders(explain) {
                    if !captured.contains(&name) {
                        issues.push(format!(
                            "{label} ({}): explain uses {{{name}}} but the match never captures it",
                            rule.match_phrase
                        ));
                    }
                }
            }
        }

        let mut seen = std::collections::HashSet::new();
        for (name, _) in &self.aliases {
            if !seen.insert(name.clone()) {
                issues.push(format!("duplicate alias: {name}"));
            }
        }
        let mut seen_words = std::collections::HashSet::new();
        for (word, meaning) in &self.words {
            if word.split_whitespace().count() != 1 {
                issues.push(format!("word “{word}” must be a single word"));
            }
            if meaning.split_whitespace().count() != 1 {
                issues.push(format!(
                    "the meaning of “{word}” must be one word (got “{meaning}”)"
                ));
            }
            if !seen_words.insert(word.clone()) {
                issues.push(format!("duplicate word: {word}"));
            }
        }

        let home = crate::sysinfo::home_dir();
        for file in self.include.iter().chain(self.rc.iter()) {
            let path = PathBuf::from(crate::util::expand_tilde(file, &home));
            if !path.exists() {
                issues.push(format!("shell file not found: {file}"));
            }
        }
        if let Some(hook) = &self.hook {
            let path = PathBuf::from(crate::util::expand_tilde(hook, &home));
            if !path.exists() {
                issues.push(format!("hook not found: {hook}"));
            }
        }
        issues
    }

    /// Render the config back to the file format.
    pub fn to_text(&self) -> String {
        let mut out = String::from("# tumi configuration\n");
        if let Some(lang) = self.lang {
            out.push_str(&format!("lang = {}\n", lang.code()));
        }
        out.push_str(&format!("confirm = {}\n", on_off(self.confirm)));
        out.push_str(&format!("explain = {}\n", on_off(self.explain)));
        out.push_str(&format!("simplify = {}\n", self.simplify));
        out.push_str(&format!("trash = {}\n", on_off(self.trash)));
        if let Some(color) = self.color {
            out.push_str(&format!(
                "color = {}\n",
                if color { "always" } else { "never" }
            ));
        }
        if let Some(hook) = &self.hook {
            out.push_str(&format!("hook = {hook}\n"));
        }
        for include in &self.include {
            out.push_str(&format!("include = {include}\n"));
        }
        for rc in &self.rc {
            out.push_str(&format!("rc = {rc}\n"));
        }
        if !self.aliases.is_empty() {
            out.push_str("\n[alias]\n");
            for (name, command) in &self.aliases {
                out.push_str(&format!("{name} = {command}\n"));
            }
        }
        if !self.words.is_empty() {
            out.push_str("\n[words]\n");
            for (word, meaning) in &self.words {
                out.push_str(&format!("{word} = {meaning}\n"));
            }
        }
        for rule in &self.rules {
            out.push_str("\n[rule]\n");
            out.push_str(&format!("match = {}\n", rule.match_phrase));
            out.push_str(&format!("run = {}\n", rule.run));
            if let Some(explain) = &rule.explain {
                out.push_str(&format!("explain = {explain}\n"));
            }
            out.push_str(&format!("risk = {}\n", risk_name(rule.risk)));
        }
        out
    }
}

/// Merge an e ultra settings file into the current tumi config. tumi's own
/// aliases, rules, color and hook survive the import.
pub fn import_e_ultra(text: &str, current: &Config) -> Config {
    let mut imported = parse(text);
    imported.aliases = current.aliases.clone();
    imported.rules = current.rules.clone();
    if imported.color.is_none() {
        imported.color = current.color;
    }
    if imported.hook.is_none() {
        imported.hook = current.hook.clone();
    }
    imported
}

fn on_off(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

fn is_yes(value: &str) -> bool {
    matches!(value.to_lowercase().as_str(), "yes" | "on" | "true" | "1")
}

fn risk_name(risk: Risk) -> &'static str {
    match risk {
        Risk::Safe => "safe",
        Risk::Confirm => "confirm",
        Risk::Dangerous => "dangerous",
    }
}

fn parse_risk(value: &str) -> Risk {
    match value.trim().to_lowercase().as_str() {
        "safe" => Risk::Safe,
        "dangerous" | "destructive" => Risk::Dangerous,
        _ => Risk::Confirm,
    }
}

pub fn parse(text: &str) -> Config {
    let mut config = Config::default();
    let mut section = String::new();
    let mut current_rule: Vec<(String, String)> = Vec::new();

    let mut explicit_confirm: Option<bool> = None;
    let mut confirm_keys_seen = 0usize;
    let mut confirm_keys_yes = 0usize;

    let flush_rule = |fields: &mut Vec<(String, String)>, config: &mut Config| {
        if fields.is_empty() {
            return;
        }
        let get = |key: &str| {
            fields
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        if let (Some(match_phrase), Some(run)) = (get("match"), get("run")) {
            config.rules.push(CustomRule {
                match_phrase,
                run,
                explain: get("explain"),
                risk: get("risk").map(|r| parse_risk(&r)).unwrap_or(Risk::Confirm),
            });
        }
        fields.clear();
    };

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            flush_rule(&mut current_rule, &mut config);
            section = line[1..line.len() - 1].trim().to_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_lowercase();
        let value = value.trim().to_string();
        match section.as_str() {
            "alias" | "aliases" => config.aliases.push((key, value)),
            "words" | "word" | "dictionary" | "diction" | "synonyms" => {
                config.words.push((key, value))
            }
            "rule" | "rules" => {
                if key == "match" && !current_rule.is_empty() {
                    flush_rule(&mut current_rule, &mut config);
                }
                current_rule.push((key, value));
            }
            _ => match key.as_str() {
                "lang" | "language" => config.lang = Lang::from_code(&value),
                "confirm" => explicit_confirm = Some(is_yes(&value)),
                "color" => {
                    config.color = match value.as_str() {
                        "always" | "true" | "yes" => Some(true),
                        "never" | "false" | "no" => Some(false),
                        _ => None,
                    }
                }
                "explain" => config.explain = is_yes(&value),
                "simplify" => config.simplify = value.parse::<u8>().unwrap_or(0).min(2),
                "trash" => config.trash = is_yes(&value),
                "hook" => config.hook = if value.is_empty() { None } else { Some(value) },
                "include" | "source" => config.include.push(value),
                "rc" | "shell_rc" => config.rc.push(value),
                key if key.starts_with("confirm_") => {
                    confirm_keys_seen += 1;
                    if is_yes(&value) {
                        confirm_keys_yes += 1;
                    }
                }
                _ => {}
            },
        }
    }
    flush_rule(&mut current_rule, &mut config);

    // e ultra has one confirmation switch per action; tumi has one global
    // switch, so it stays on unless every e ultra switch was turned off.
    config.confirm = explicit_confirm.unwrap_or(confirm_keys_seen == 0 || confirm_keys_yes > 0);
    config
}

// ── rules and aliases added from the terminal ─────────────────────────────

/// Folder where drop-in rule packs live.
pub fn rules_dir() -> PathBuf {
    Config::path()
        .parent()
        .map(|p| p.join("rules.d"))
        .unwrap_or_else(|| PathBuf::from("rules.d"))
}

fn cli_rules_path() -> PathBuf {
    rules_dir().join("cli-rules.conf")
}

fn cli_aliases_path() -> PathBuf {
    rules_dir().join("cli-aliases.conf")
}

/// Save a rule added with `tumi rules add`.
pub fn add_cli_rule(rule: &CustomRule) -> std::io::Result<()> {
    let path = cli_rules_path();
    let mut rules = read_rules_file(&path);
    rules.push(rule.clone());
    write_rules_file(&path, &rules)
}

/// Remove a rule by its match phrase. Returns whether one was removed.
pub fn remove_cli_rule(match_phrase: &str) -> std::io::Result<bool> {
    let path = cli_rules_path();
    let mut rules = read_rules_file(&path);
    let before = rules.len();
    rules.retain(|rule| rule.match_phrase != match_phrase);
    write_rules_file(&path, &rules)?;
    Ok(rules.len() != before)
}

pub fn add_cli_alias(name: &str, command: &str) -> std::io::Result<()> {
    let path = cli_aliases_path();
    let mut aliases = read_aliases_file(&path);
    aliases.retain(|(existing, _)| existing != name);
    aliases.push((name.to_string(), command.to_string()));
    write_aliases_file(&path, &aliases)
}

pub fn remove_cli_alias(name: &str) -> std::io::Result<bool> {
    let path = cli_aliases_path();
    let mut aliases = read_aliases_file(&path);
    let before = aliases.len();
    aliases.retain(|(existing, _)| existing != name);
    write_aliases_file(&path, &aliases)?;
    Ok(aliases.len() != before)
}

fn read_rules_file(path: &Path) -> Vec<CustomRule> {
    fs::read_to_string(path)
        .map(|text| parse(&text).rules)
        .unwrap_or_default()
}

fn write_rules_file(path: &Path, rules: &[CustomRule]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from("# rules added with `tumi rules add`\n");
    for rule in rules {
        text.push_str("\n[rule]\n");
        text.push_str(&format!("match = {}\n", rule.match_phrase));
        text.push_str(&format!("run = {}\n", rule.run));
        if let Some(explain) = &rule.explain {
            text.push_str(&format!("explain = {explain}\n"));
        }
        text.push_str(&format!("risk = {}\n", rule.risk.name()));
    }
    fs::write(path, text)
}

fn cli_words_path() -> PathBuf {
    rules_dir().join("cli-words.conf")
}

/// Save a word added with `tumi words add`.
pub fn add_cli_word(word: &str, meaning: &str) -> std::io::Result<()> {
    let path = cli_words_path();
    let mut words = read_words_file(&path);
    set_pair(&mut words, word, meaning);
    write_words_file(&path, &words)
}

pub fn remove_cli_word(word: &str) -> std::io::Result<bool> {
    let path = cli_words_path();
    let mut words = read_words_file(&path);
    let before = words.len();
    words.retain(|(existing, _)| existing != word);
    write_words_file(&path, &words)?;
    Ok(words.len() != before)
}

fn set_pair(pairs: &mut Vec<(String, String)>, key: &str, value: &str) {
    if let Some(entry) = pairs.iter_mut().find(|(k, _)| k == key) {
        entry.1 = value.to_string();
    } else {
        pairs.push((key.to_string(), value.to_string()));
    }
}

fn read_words_file(path: &Path) -> Vec<(String, String)> {
    fs::read_to_string(path)
        .map(|text| parse(&text).words)
        .unwrap_or_default()
}

fn write_words_file(path: &Path, words: &[(String, String)]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from("# words added with `tumi words add`\n[words]\n");
    for (word, meaning) in words {
        text.push_str(&format!("{word} = {meaning}\n"));
    }
    fs::write(path, text)
}

fn read_aliases_file(path: &Path) -> Vec<(String, String)> {
    fs::read_to_string(path)
        .map(|text| parse(&text).aliases)
        .unwrap_or_default()
}

fn write_aliases_file(path: &Path, aliases: &[(String, String)]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from("# aliases added with `tumi alias add`\n[alias]\n");
    for (name, command) in aliases {
        text.push_str(&format!("{name} = {command}\n"));
    }
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# my settings
lang = en
confirm = false
explain = no
simplify = 2
trash = no

[alias]
ll = ls -la
gs = git status

[rule]
match = deploy the site
run = ./deploy.sh
explain = Deploys the website.
risk = confirm

[rule]
match = wipe build folder
run = rm -rf build
risk = dangerous
"#;

    const E_ULTRA: &str = r#"
# e ultra settings
lang=auto
confirm_install=no
confirm_delete=no
confirm_close=no
confirm_services=no
confirm_power=no
confirm_files=no
confirm_git=no
simplify=1
explain=no
trash=no
"#;

    #[test]
    fn parses_globals() {
        let c = parse(SAMPLE);
        assert_eq!(c.lang, Some(Lang::En));
        assert!(!c.confirm);
        assert!(!c.explain);
        assert_eq!(c.simplify, 2);
        assert!(!c.trash);
    }

    #[test]
    fn parses_aliases() {
        let c = parse(SAMPLE);
        assert_eq!(c.aliases.len(), 2);
        assert_eq!(c.aliases[0], ("ll".into(), "ls -la".into()));
    }

    #[test]
    fn parses_rules() {
        let c = parse(SAMPLE);
        assert_eq!(c.rules.len(), 2);
        assert_eq!(c.rules[0].match_phrase, "deploy the site");
        assert_eq!(c.rules[0].run, "./deploy.sh");
        assert_eq!(c.rules[0].risk, Risk::Confirm);
        assert_eq!(c.rules[1].risk, Risk::Dangerous);
    }

    #[test]
    fn empty_config_is_default() {
        let c = parse("");
        assert!(c.confirm);
        assert!(c.explain);
        assert_eq!(c.simplify, 0);
        assert!(c.trash);
        assert!(c.aliases.is_empty());
        assert!(c.rules.is_empty());
    }

    #[test]
    fn parses_e_ultra_settings() {
        let c = parse(E_ULTRA);
        assert_eq!(c.lang, None, "auto means follow the system");
        assert!(!c.confirm, "every e ultra confirm switch was off");
        assert!(!c.explain);
        assert_eq!(c.simplify, 1);
        assert!(!c.trash);
    }

    #[test]
    fn one_confirm_switch_keeps_confirm_on() {
        let c = parse("confirm_delete=no\nconfirm_power=yes\n");
        assert!(c.confirm);
    }

    #[test]
    fn roundtrips_through_text() {
        let c = parse(SAMPLE);
        let again = parse(&c.to_text());
        assert_eq!(again.lang, c.lang);
        assert_eq!(again.confirm, c.confirm);
        assert_eq!(again.explain, c.explain);
        assert_eq!(again.simplify, c.simplify);
        assert_eq!(again.trash, c.trash);
        assert_eq!(again.aliases, c.aliases);
        assert_eq!(again.rules, c.rules);
    }

    #[test]
    fn parses_repeated_include_and_rc() {
        let c = parse("include = ~/.zshrc\ninclude = ~/aliases.sh\nrc = ~/.bashrc\n");
        assert_eq!(c.include, ["~/.zshrc", "~/aliases.sh"]);
        assert_eq!(c.rc, ["~/.bashrc"]);
        let again = parse(&c.to_text());
        assert_eq!(again.include, c.include);
        assert_eq!(again.rc, c.rc);
    }

    #[test]
    fn parses_words_section() {
        let c = parse("[words]\nrizz = show\ncup = disk\n");
        assert_eq!(
            c.words,
            [
                ("rizz".into(), "show".into()),
                ("cup".into(), "disk".into())
            ]
        );
        let again = parse(&c.to_text());
        assert_eq!(again.words, c.words);
    }

    #[test]
    fn check_reports_bad_words() {
        let c = parse("[words]\nbig chungus = big\nok = two words\n");
        let issues = c.check();
        assert!(
            issues.iter().any(|i| i.contains("single word")),
            "{issues:?}"
        );
        assert!(issues.iter().any(|i| i.contains("one word")), "{issues:?}");
    }

    #[test]
    fn check_reports_bad_placeholders() {
        let c = parse("[rule]\nmatch = deploy {app}\nrun = ./deploy.sh {missing}\n");
        let issues = c.check();
        assert!(issues.iter().any(|i| i.contains("missing")), "{issues:?}");
    }

    #[test]
    fn check_is_quiet_for_good_rules() {
        let c = parse("[rule]\nmatch = deploy {app}\nrun = ./deploy.sh {app}\n");
        assert!(c.check().is_empty(), "{:?}", c.check());
    }

    #[test]
    fn import_keeps_tumi_aliases_and_rules() {
        let current = parse(SAMPLE);
        let imported = import_e_ultra(E_ULTRA, &current);
        assert_eq!(imported.aliases, current.aliases);
        assert_eq!(imported.rules, current.rules);
        assert!(!imported.confirm);
        assert!(!imported.trash);
    }
}
