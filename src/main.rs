//! tumi - your terminal, in plain English.

mod app;
mod chat;
mod cli;
mod completions;
mod config;
mod engine;
mod exec;
mod fixer;
mod history;
mod i18n;
mod repl;
mod safety;
mod shellcfg;
mod sysinfo;
mod ui;
mod util;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::exit;

fn main() {
    // Piping into `head` closes stdout early; exit quietly instead of
    // panicking with a broken-pipe error.
    std::panic::set_hook(Box::new(|info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        if message.contains("Broken pipe") {
            std::process::exit(141);
        }
        match info.location() {
            Some(location) => eprintln!(
                "tumi: internal error: {message} ({}:{}:{})",
                location.file(),
                location.line(),
                location.column()
            ),
            None => eprintln!("tumi: internal error: {message}"),
        }
    }));

    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match cli::parse(&args) {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("tumi: {err}\n\ntry `tumi --help`");
            exit(2);
        }
    };
    exit(run(opts));
}

fn run(opts: cli::Options) -> i32 {
    match opts.mode.clone() {
        cli::Mode::Help => {
            cli::print_help();
            0
        }
        cli::Mode::Version => {
            println!("tumi {}", env!("CARGO_PKG_VERSION"));
            0
        }
        cli::Mode::Rules(action) => rules_command(action),
        cli::Mode::Aliases(action) => aliases_command(action),
        cli::Mode::Words(action) => words_command(action),
        cli::Mode::Env => app::env_report(opts.json),
        cli::Mode::Fix => {
            let mut app = app::App::new(&opts);
            app.run_fix()
        }
        cli::Mode::Config(action) => config_command(action),
        cli::Mode::Explain(parts) => {
            let app = app::App::new(&opts);
            app.run_explain(&parts.join(" "))
        }
        cli::Mode::History { clear, limit } => {
            let mut app = app::App::new(&opts);
            app.run_history(limit, clear)
        }
        cli::Mode::Again => {
            let mut app = app::App::new(&opts);
            app.run_again()
        }
        cli::Mode::Completions { shell } => completions_command(&shell),
        cli::Mode::Request(words) => {
            let mut app = app::App::new(&opts);
            if words.is_empty() {
                if std::io::stdin().is_terminal() {
                    repl::start(&mut app)
                } else {
                    cli::print_help();
                    0
                }
            } else {
                app.handle(&words.join(" "))
            }
        }
    }
}

fn completions_command(shell: &str) -> i32 {
    if shell.is_empty() {
        eprintln!("tumi: which shell? try `tumi completions bash`, `zsh` or `fish`");
        return 2;
    }
    match completions::script(shell) {
        Some(script) => {
            print!("{script}");
            0
        }
        None => {
            eprintln!("tumi: no completion script for “{shell}” (try bash, zsh or fish)");
            2
        }
    }
}

fn print_rules() {
    println!("  everything tumi understands:\n");
    for (name, pattern, risk) in engine::catalog() {
        println!("  {:<20} {:<44} {}", name, pattern, risk.label());
    }
}

fn print_rule_detail(name: &str) -> i32 {
    let Some(rule) = engine::find_rule(name) else {
        eprintln!("tumi: no rule named “{name}”");
        eprintln!("       `tumi rules` lists them all");
        return 1;
    };
    println!("  {}", rule.name);
    println!("    {:<10} {}", "risk", rule.risk.label());
    println!("    {:<10} matches:", "");
    for pattern in rule.patterns {
        println!("      {pattern}");
    }
    let mut slots: Vec<String> = Vec::new();
    for pattern in rule.patterns {
        for slot in util::placeholders(pattern) {
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
    }
    if !slots.is_empty() {
        println!("    {:<10} {}", "slots", slots.join(", "));
    }
    0
}

fn print_custom_rules() {
    let config = config::Config::load();
    if config.rules.is_empty() {
        return;
    }
    println!("\n  your rules:\n");
    for rule in &config.rules {
        println!(
            "  {:<20} {:<44} {}",
            rule.match_phrase,
            rule.run,
            rule.risk.label()
        );
    }
    println!("\n  add one with: tumi rules add \"deploy {{app}}\" \"./deploy.sh {{app}}\"");
}

fn rules_command(action: cli::RulesAction) -> i32 {
    use cli::RulesAction;
    match action {
        RulesAction::List => {
            print_rules();
            print_custom_rules();
            0
        }
        RulesAction::Show { name } => print_rule_detail(&name),
        RulesAction::Add {
            match_phrase,
            run,
            explain,
            risk,
        } => add_rule(match_phrase, run, explain, risk),
        RulesAction::Remove { match_phrase } => match config::remove_cli_rule(&match_phrase) {
            Ok(true) => {
                println!("  removed rule: {match_phrase}");
                0
            }
            Ok(false) => {
                eprintln!("tumi: no rule added from the terminal matches “{match_phrase}”");
                1
            }
            Err(err) => {
                eprintln!("tumi: could not update the rules: {err}");
                1
            }
        },
    }
}

fn add_rule(match_phrase: String, run: String, explain: Option<String>, risk: String) -> i32 {
    use safety::Risk;
    if match_phrase.trim().is_empty() || run.trim().is_empty() {
        eprintln!("tumi: the match phrase and the command cannot be empty");
        return 2;
    }
    let Some(risk) = Risk::from_name(&risk) else {
        eprintln!("tumi: risk must be safe, confirm or dangerous");
        return 2;
    };
    let captured = util::placeholders(&match_phrase);
    for name in util::placeholders(&run) {
        if !captured.contains(&name) {
            eprintln!(
                "tumi: {{{name}}} is used in the command but not captured by the match phrase"
            );
            return 2;
        }
    }
    if let Some(explain) = &explain {
        for name in util::placeholders(explain) {
            if !captured.contains(&name) {
                eprintln!(
                    "tumi: {{{name}}} is used in --explain but not captured by the match phrase"
                );
                return 2;
            }
        }
    }
    let rule = config::CustomRule {
        match_phrase: match_phrase.clone(),
        run,
        explain,
        risk,
    };
    match config::add_cli_rule(&rule) {
        Ok(()) => {
            println!("  added: {match_phrase}");
            println!(
                "  saved in {}",
                config::rules_dir().join("cli-rules.conf").display()
            );
            0
        }
        Err(err) => {
            eprintln!("tumi: could not save the rule: {err}");
            1
        }
    }
}

fn words_command(action: cli::WordsAction) -> i32 {
    use cli::WordsAction;
    match action {
        WordsAction::List => {
            let config = config::Config::load();
            if config.words.is_empty() {
                println!("  no custom words yet");
                println!("  add one with: tumi words add rizz show");
                return 0;
            }
            for (word, meaning) in &config.words {
                println!("  {:<16} {}", word, meaning);
            }
            0
        }
        WordsAction::Add { word, meaning } => {
            if word.split_whitespace().count() != 1 || meaning.split_whitespace().count() != 1 {
                eprintln!("tumi: words and meanings must each be one word");
                return 2;
            }
            match config::add_cli_word(&word, &meaning) {
                Ok(()) => {
                    println!("  added: {word} = {meaning}");
                    0
                }
                Err(err) => {
                    eprintln!("tumi: could not save the word: {err}");
                    1
                }
            }
        }
        WordsAction::Remove { word } => match config::remove_cli_word(&word) {
            Ok(true) => {
                println!("  removed word: {word}");
                0
            }
            Ok(false) => {
                eprintln!("tumi: no custom word named “{word}”");
                1
            }
            Err(err) => {
                eprintln!("tumi: could not update words: {err}");
                1
            }
        },
    }
}

fn aliases_command(action: cli::AliasAction) -> i32 {
    use cli::AliasAction;
    match action {
        AliasAction::List => {
            let config = config::Config::load();
            if config.aliases.is_empty() {
                println!("  no aliases yet");
                println!("  add one with: tumi alias add gs \"git status\"");
                return 0;
            }
            for (name, command) in &config.aliases {
                println!("  {:<12} {}", name, command);
            }
            0
        }
        AliasAction::Add { name, command } => {
            if name.split_whitespace().count() != 1 {
                eprintln!("tumi: alias names cannot contain spaces");
                return 2;
            }
            match config::add_cli_alias(&name, &command) {
                Ok(()) => {
                    println!("  added alias: {name} = {command}");
                    0
                }
                Err(err) => {
                    eprintln!("tumi: could not save the alias: {err}");
                    1
                }
            }
        }
        AliasAction::Remove { name } => match config::remove_cli_alias(&name) {
            Ok(true) => {
                println!("  removed alias: {name}");
                0
            }
            Ok(false) => {
                eprintln!("tumi: no alias added from the terminal is named “{name}”");
                1
            }
            Err(err) => {
                eprintln!("tumi: could not update the aliases: {err}");
                1
            }
        },
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn config_command(action: cli::ConfigAction) -> i32 {
    use cli::ConfigAction;
    match action {
        ConfigAction::Path => {
            println!("{}", config::Config::path().display());
            0
        }
        ConfigAction::Edit => edit_config(),
        ConfigAction::Show => show_config(),
        ConfigAction::Check => check_config(),
        ConfigAction::Import { from } => import_config(from),
        ConfigAction::ImportShell { files } => import_shell_config(files),
        ConfigAction::Link { target } => link_config(target),
    }
}

fn check_config() -> i32 {
    let config = config::Config::load();
    let issues = config.check();
    if issues.is_empty() {
        println!("  config looks fine");
        return 0;
    }
    for issue in &issues {
        println!("  - {issue}");
    }
    1
}

fn edit_config() -> i32 {
    let path = config::Config::path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if !path.exists() {
        let _ = std::fs::write(&path, config::TEMPLATE);
    }
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "nano".into());
    match std::process::Command::new(editor).arg(&path).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(err) => {
            eprintln!("tumi: could not open the editor: {err}");
            1
        }
    }
}

fn show_config() -> i32 {
    let path = config::Config::path();
    println!("  {}", path.display());
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            println!();
            print!("{text}");
        }
        Err(_) => println!("  (no config yet - create it with `tumi config --edit`)"),
    }
    0
}

fn import_config(from: Option<String>) -> i32 {
    let path = config::Config::path();
    let Some(source) = from.map(std::path::PathBuf::from) else {
        eprintln!("tumi: pass the config file to import");
        eprintln!("       tumi config --import /path/to/config");
        return 1;
    };
    let text = match std::fs::read_to_string(&source) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("tumi: could not read {}: {err}", source.display());
            return 1;
        }
    };
    let current = config::Config::load();
    let mut merged = config::merge_imported(&text, &current);

    // Bring a hook script along when it sits next to the imported config.
    if let Some(parent) = source.parent() {
        let hooks = parent.join("hooks.sh");
        if hooks.exists() {
            if let Some(dest_dir) = path.parent() {
                let _ = std::fs::create_dir_all(dest_dir);
                let dest = dest_dir.join("hooks.sh");
                if std::fs::copy(&hooks, &dest).is_ok() {
                    merged.hook = Some(dest.display().to_string());
                    println!("  copied hook script to {}", dest.display());
                }
            }
        }
    }

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(err) = std::fs::write(&path, merged.to_text()) {
        eprintln!("tumi: could not write {}: {err}", path.display());
        return 1;
    }
    println!("  imported settings from {}", source.display());
    println!("  wrote {}", path.display());
    println!(
        "  lang: {}  confirm: {}  explain: {}  simplify: {}  trash: {}",
        merged.lang.map(|lang| lang.name()).unwrap_or("English"),
        yes_no(merged.confirm),
        yes_no(merged.explain),
        merged.simplify,
        yes_no(merged.trash)
    );
    0
}

/// Point tumi at shell files. They are re-read on every run, so edits to the
/// dotfiles show up immediately.
fn import_shell_config(files: Vec<String>) -> i32 {
    let path = config::Config::path();
    let home = sysinfo::home_dir();
    let files: Vec<String> = if files.is_empty() {
        default_shell_files(&home)
    } else {
        files
            .into_iter()
            .map(|file| util::expand_tilde(&file, &home))
            .collect()
    };
    if files.is_empty() {
        eprintln!("tumi: no shell files found");
        eprintln!(
            "       pass some: tumi config --import-shell ~/.zshrc ~/.config/bash/aliases.sh"
        );
        return 1;
    }

    let parsed = shellcfg::load(&files, &home);
    let mut current = config::Config::load();
    for file in &files {
        if !current.include.contains(file) {
            current.include.push(file.clone());
        }
        if !current.rc.contains(file) {
            current.rc.push(file.clone());
        }
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(err) = std::fs::write(&path, current.to_text()) {
        eprintln!("tumi: could not write {}: {err}", path.display());
        return 1;
    }
    println!(
        "  found {} aliases and {} functions in:",
        parsed.aliases.len(),
        parsed.functions.len()
    );
    for file in &files {
        println!("    {file}");
    }
    println!("  wrote {}", path.display());
    println!("  these files are re-read on every run, so edits show up automatically");
    0
}

fn default_shell_files(home: &Path) -> Vec<String> {
    let shell = std::env::var("SHELL").unwrap_or_default();
    let rc = if shell.contains("zsh") {
        home.join(".zshrc")
    } else if shell.contains("bash") {
        home.join(".bashrc")
    } else {
        home.join(".profile")
    };
    let mut files = Vec::new();
    for candidate in [
        rc,
        home.join(".bashrc"),
        home.join(".bash_aliases"),
        home.join(".config/bash/aliases.sh"),
    ] {
        if candidate.exists() {
            let file = candidate.display().to_string();
            if !files.contains(&file) {
                files.push(file);
            }
        }
    }
    files
}

/// Replace `~/.config/tumi` with a symlink into the dotfiles repo.
fn link_config(target: Option<String>) -> i32 {
    let home = sysinfo::home_dir();
    let source = config::Config::path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| home.join(".config/tumi"));
    let target = match target {
        Some(t) => PathBuf::from(util::expand_tilde(&t, &home)),
        None => default_dotfiles_target(&home),
    };
    if target.as_os_str().is_empty() {
        eprintln!("tumi: could not guess your dotfiles folder");
        eprintln!("       pass one: tumi config --link ~/Dotfiles/.config/tumi");
        return 1;
    }

    if let Ok(meta) = std::fs::symlink_metadata(&source) {
        if meta.file_type().is_symlink() {
            match std::fs::read_link(&source) {
                Ok(dest) if dest == target => {
                    println!(
                        "  already linked: {} -> {}",
                        source.display(),
                        target.display()
                    );
                    return 0;
                }
                Ok(dest) => {
                    eprintln!(
                        "tumi: {} is already a symlink to {}",
                        source.display(),
                        dest.display()
                    );
                    return 1;
                }
                Err(err) => {
                    eprintln!("tumi: could not read {}: {err}", source.display());
                    return 1;
                }
            }
        } else if meta.is_dir() {
            if let Err(err) = std::fs::create_dir_all(&target) {
                eprintln!("tumi: could not create {}: {err}", target.display());
                return 1;
            }
            if let Ok(entries) = std::fs::read_dir(&source) {
                for entry in entries.flatten() {
                    let from = entry.path();
                    let name = entry.file_name();
                    let mut to = target.join(&name);
                    if to.exists() {
                        to = target.join(format!("{}.imported", name.to_string_lossy()));
                    }
                    if let Err(err) = std::fs::rename(&from, &to) {
                        eprintln!("tumi: could not move {}: {err}", from.display());
                        return 1;
                    }
                }
            }
            if let Err(err) = std::fs::remove_dir(&source) {
                eprintln!("tumi: could not replace {}: {err}", source.display());
                return 1;
            }
        } else {
            eprintln!("tumi: {} exists and is not a folder", source.display());
            return 1;
        }
    }

    if let Some(parent) = source.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(err) = std::fs::create_dir_all(&target) {
        eprintln!("tumi: could not create {}: {err}", target.display());
        return 1;
    }
    match std::os::unix::fs::symlink(&target, &source) {
        Ok(()) => {
            println!("  linked {} -> {}", source.display(), target.display());
            println!("  your dotfiles sync now owns the tumi config");
            0
        }
        Err(err) => {
            eprintln!("tumi: could not create the symlink: {err}");
            1
        }
    }
}

fn default_dotfiles_target(home: &Path) -> PathBuf {
    for repo in ["Dotfiles", "dotfiles", ".dotfiles"] {
        let dir = home.join(repo);
        if dir.is_dir() {
            return dir.join(".config/tumi");
        }
    }
    PathBuf::new()
}
