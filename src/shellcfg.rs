//! Read aliases and functions out of the user's shell files.
//!
//! Files listed under `include` in the tumi config are parsed on every run, so
//! editing your dotfiles updates tumi automatically. `source` lines are
//! followed (with basic `$VAR` / `${VAR:-default}` expansion), which means a
//! zshrc that sources `aliases.sh` brings both in.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::util::expand_tilde;

#[derive(Clone, Debug, Default)]
pub struct ShellConfig {
    pub aliases: Vec<(String, String)>,
    /// name and full definition text
    pub functions: Vec<(String, String)>,
}

/// Parse every configured file (and anything they source).
pub fn load(files: &[String], home: &Path) -> ShellConfig {
    let mut config = ShellConfig::default();
    for file in files {
        let path = PathBuf::from(expand_tilde(file, home));
        parse_file(&path, home, &mut config, 0);
    }
    config
}

/// Parse one file's text. `base` is the folder used for relative sources.
pub fn parse_text(text: &str, base: &Path, home: &Path, config: &mut ShellConfig, depth: usize) {
    if depth > 3 {
        return;
    }
    let mut vars: HashMap<String, String> = HashMap::new();
    vars.insert("HOME".into(), home.display().to_string());
    vars.insert("PWD".into(), base.display().to_string());

    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }

        // Track simple assignments so source paths with variables resolve.
        if let Some((name, value)) = simple_assignment(trimmed) {
            let value = value.trim_matches('"').trim_matches('\'').to_string();
            let expanded = expand_vars(&value, &vars);
            vars.insert(name.to_string(), expanded);
        }

        // A function may be many lines long; consume it as a block.
        if let Some((name, body, consumed)) = parse_function(&lines[i..]) {
            if is_importable_function(&name) {
                set_function(config, &name, &body.join("\n"));
            }
            i += consumed;
            continue;
        }

        if let Some(target) = source_target(trimmed) {
            let expanded = expand_vars(&target, &vars);
            let path = if expanded.starts_with('/') {
                PathBuf::from(&expanded)
            } else if expanded.starts_with('~') {
                PathBuf::from(expand_tilde(&expanded, home))
            } else {
                base.join(&expanded)
            };
            parse_file(&path, home, config, depth + 1);
            i += 1;
            continue;
        }

        if trimmed.starts_with("alias ") || trimmed.starts_with("alias\t") {
            for (name, value) in parse_alias_line(trimmed) {
                set_alias(config, &name, &value);
            }
        }
        i += 1;
    }
}

fn parse_file(path: &Path, home: &Path, config: &mut ShellConfig, depth: usize) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let base = path.parent().unwrap_or(home);
    parse_text(&text, base, home, config, depth);
}

fn set_alias(config: &mut ShellConfig, name: &str, value: &str) {
    // First definition wins: `if command -v eza; then alias ls=...; else
    // alias ls=...; fi` should keep the preferred branch.
    if config.aliases.iter().any(|(n, _)| n == name) {
        return;
    }
    config.aliases.push((name.to_string(), value.to_string()));
}

fn set_function(config: &mut ShellConfig, name: &str, body: &str) {
    if let Some(entry) = config.functions.iter_mut().find(|(n, _)| n == name) {
        entry.1 = body.to_string();
    } else {
        config.functions.push((name.to_string(), body.to_string()));
    }
}

// ── aliases ────────────────────────────────────────────────────────────────

fn parse_alias_line(line: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = line
        .trim_start()
        .strip_prefix("alias")
        .unwrap_or("")
        .trim_start();
    if rest.starts_with("--") {
        rest = rest.trim_start_matches("--").trim_start();
        // `alias -- -='cd -'`: drop the -- option terminator, then read name=value.
    }
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim().to_string();
        let (value, remaining) = read_shell_word(&rest[eq + 1..]);
        if valid_alias_name(&name) {
            out.push((name, value));
        }
        rest = remaining.trim_start();
        if rest.is_empty() || rest.starts_with('#') {
            break;
        }
    }
    out
}

fn valid_alias_name(name: &str) -> bool {
    !name.is_empty()
        && name != "-"
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_@%:.,+~-".contains(c))
}

/// Read one shell word, handling quotes and backslash escapes.
fn read_shell_word(s: &str) -> (String, &str) {
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('\'') {
        if let Some(end) = rest.find('\'') {
            return (rest[..end].to_string(), &rest[end + 1..]);
        }
        return (rest.to_string(), "");
    }
    if let Some(rest) = s.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.char_indices();
        while let Some((i, ch)) = chars.next() {
            match ch {
                '"' => return (out, &rest[i + 1..]),
                '\\' => {
                    if let Some((_, next)) = chars.next() {
                        match next {
                            '"' | '\\' | '$' | '`' => out.push(next),
                            _ => {
                                out.push('\\');
                                out.push(next);
                            }
                        }
                    }
                }
                _ => out.push(ch),
            }
        }
        return (out, "");
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    (s[..end].to_string(), &s[end..])
}

// ── functions ──────────────────────────────────────────────────────────────

fn is_importable_function(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('_')
        && !matches!(
            name,
            "alias" | "unalias" | "cd" | "source" | "command" | "builtin"
        )
}

fn valid_function_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_.:+-".contains(c))
}

/// If these lines start a function, return (name, body lines, lines consumed).
fn parse_function(lines: &[&str]) -> Option<(String, Vec<String>, usize)> {
    let first = lines.first()?.trim_start();
    let (name, opens) = if let Some(after) = first.strip_prefix("function ") {
        let end = after
            .find(|c: char| c.is_whitespace() || c == '(' || c == '{')
            .unwrap_or(after.len());
        (after[..end].to_string(), after[end..].contains('{'))
    } else {
        let paren = first.find("()")?;
        (
            first[..paren].trim().to_string(),
            first[paren + 2..].contains('{'),
        )
    };
    if !valid_function_name(&name) || !opens {
        return None;
    }

    let mut depth = 0i32;
    let mut body = Vec::new();
    for (idx, line) in lines.iter().take(500).enumerate() {
        depth += brace_delta(line);
        body.push((*line).to_string());
        if depth <= 0 && (idx > 0 || line.contains('}')) {
            return Some((name, body, idx + 1));
        }
    }
    None
}

/// Net `{` minus `}` on a line, ignoring quotes and comments.
fn brace_delta(line: &str) -> i32 {
    let mut delta = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match quote {
            Some(q) => {
                if ch == '\\' && q == '"' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => quote = Some(ch),
                '#' => break,
                '{' => delta += 1,
                '}' => delta -= 1,
                _ => {}
            },
        }
    }
    delta
}

// ── sourcing ───────────────────────────────────────────────────────────────

fn source_target(line: &str) -> Option<String> {
    let rest = line
        .strip_prefix("source ")
        .or_else(|| line.strip_prefix(". "))?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let target = if let Some(s) = rest.strip_prefix('"') {
        s.split('"').next()?
    } else if let Some(s) = rest.strip_prefix('\'') {
        s.split('\'').next()?
    } else {
        rest.split_whitespace().next()?
    };
    Some(target.to_string())
}

fn simple_assignment(line: &str) -> Option<(&str, &str)> {
    let line = line.strip_prefix("export ").unwrap_or(line);
    let (name, value) = line.split_once('=')?;
    let name = name.trim();
    let mut chars = name.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some((name, value.trim()))
}

fn expand_vars(input: &str, vars: &HashMap<String, String>) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() {
            if chars[i + 1] == '{' {
                if let Some(end) = (i + 2..chars.len()).find(|&j| chars[j] == '}') {
                    let inner: String = chars[i + 2..end].iter().collect();
                    let (name, default) = match inner.split_once(":-") {
                        Some((name, default)) => (name, Some(default)),
                        None => (inner.as_str(), None),
                    };
                    let value = vars
                        .get(name)
                        .cloned()
                        .or_else(|| default.map(|d| expand_vars(d, vars)))
                        .unwrap_or_default();
                    out.push_str(&value);
                    i = end + 1;
                    continue;
                }
            } else {
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_')
                {
                    end += 1;
                }
                if end > start {
                    let name: String = chars[start..end].iter().collect();
                    if let Some(value) = vars.get(&name) {
                        out.push_str(value);
                    }
                    i = end;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> PathBuf {
        PathBuf::from("/home/sam")
    }

    #[test]
    fn parses_single_quoted_aliases() {
        let mut cfg = ShellConfig::default();
        parse_text(
            "alias ll='ls -la'\nalias gs=\"git status\"\n",
            Path::new("/x"),
            &home(),
            &mut cfg,
            0,
        );
        assert_eq!(
            cfg.aliases,
            [
                ("ll".to_string(), "ls -la".to_string()),
                ("gs".to_string(), "git status".to_string()),
            ]
        );
    }

    #[test]
    fn parses_escaped_double_quotes() {
        let mut cfg = ShellConfig::default();
        parse_text(
            "alias localip=\"ip route | awk '{if(\\$i==\\\"src\\\") print}'\"\n",
            Path::new("/x"),
            &home(),
            &mut cfg,
            0,
        );
        assert_eq!(cfg.aliases[0].1, "ip route | awk '{if($i==\"src\") print}'");
    }

    #[test]
    fn first_alias_definition_wins() {
        let mut cfg = ShellConfig::default();
        parse_text(
            "alias ls='eza'\nalias ls='ls --color'\n",
            Path::new("/x"),
            &home(),
            &mut cfg,
            0,
        );
        assert_eq!(cfg.aliases[0].1, "eza");
    }

    #[test]
    fn last_function_definition_wins() {
        let mut cfg = ShellConfig::default();
        parse_text(
            "f() {\n  echo one\n}\nf() {\n  echo two\n}\n",
            Path::new("/x"),
            &home(),
            &mut cfg,
            0,
        );
        assert_eq!(cfg.functions.len(), 1);
        assert!(cfg.functions[0].1.contains("two"));
    }

    #[test]
    fn ignores_flag_like_names() {
        let mut cfg = ShellConfig::default();
        parse_text("alias -- -='cd -'\n", Path::new("/x"), &home(), &mut cfg, 0);
        assert!(cfg.aliases.is_empty());
    }

    #[test]
    fn parses_multiline_functions() {
        let text = "gcom() {\n  git add -A\n  git commit -m \"$1\"\n}\n";
        let mut cfg = ShellConfig::default();
        parse_text(text, Path::new("/x"), &home(), &mut cfg, 0);
        assert_eq!(cfg.functions.len(), 1);
        assert_eq!(cfg.functions[0].0, "gcom");
        assert!(cfg.functions[0].1.contains("git commit"));
    }

    #[test]
    fn parses_single_line_functions() {
        let mut cfg = ShellConfig::default();
        parse_text(
            "mkcd() { mkdir -p \"$1\" && cd \"$1\"; }\n",
            Path::new("/x"),
            &home(),
            &mut cfg,
            0,
        );
        assert_eq!(cfg.functions.len(), 1);
        assert_eq!(cfg.functions[0].0, "mkcd");
    }

    #[test]
    fn skips_private_functions() {
        let mut cfg = ShellConfig::default();
        parse_text(
            "_helper() {\n  true\n}\n",
            Path::new("/x"),
            &home(),
            &mut cfg,
            0,
        );
        assert!(cfg.functions.is_empty());
    }

    #[test]
    fn braces_in_quotes_do_not_confuse() {
        let text = "f() {\n  awk '{print $1}'\n  echo done\n}\n";
        let mut cfg = ShellConfig::default();
        parse_text(text, Path::new("/x"), &home(), &mut cfg, 0);
        assert_eq!(cfg.functions.len(), 1);
    }

    #[test]
    fn expands_variables() {
        let mut vars = HashMap::new();
        vars.insert("HOME".to_string(), "/home/sam".to_string());
        assert_eq!(expand_vars("$HOME/x", &vars), "/home/sam/x");
        assert_eq!(expand_vars("${MISSING:-fallback}", &vars), "fallback");
        assert_eq!(expand_vars("${HOME}/y", &vars), "/home/sam/y");
    }

    #[test]
    fn follows_sources() {
        let dir = std::env::temp_dir().join(format!("tumi-shellcfg-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        fs::write(dir.join("aliases.sh"), "alias zz='echo hi'\n").unwrap();
        let rc = "DOTFILES_DIR=\"${DOTFILES_DIR:-$HOME/.config}\"\nsource \"$DOTFILES_DIR/aliases.sh\"\n";
        // $HOME/.config/aliases.sh would not exist; point DOTFILES_DIR at the temp dir.
        let rc = rc.replace("$HOME/.config", &dir.display().to_string());
        let mut cfg = ShellConfig::default();
        parse_text(&rc, &dir, &home(), &mut cfg, 0);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(cfg.aliases, [("zz".to_string(), "echo hi".to_string())]);
    }
}
