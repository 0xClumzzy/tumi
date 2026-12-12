//! Argument parsing.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigAction {
    Show,
    Path,
    Edit,
    Check,
    Import { from: Option<String> },
    ImportShell { files: Vec<String> },
    Link { target: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RulesAction {
    List,
    Show {
        name: String,
    },
    Add {
        match_phrase: String,
        run: String,
        explain: Option<String>,
        risk: String,
    },
    Remove {
        match_phrase: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AliasAction {
    List,
    Add { name: String, command: String },
    Remove { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WordsAction {
    List,
    Add { word: String, meaning: String },
    Remove { word: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Request(Vec<String>),
    Explain(Vec<String>),
    History { clear: bool, limit: Option<usize> },
    Config(ConfigAction),
    Rules(RulesAction),
    Aliases(AliasAction),
    Words(WordsAction),
    Env,
    Fix,
    Again,
    Completions { shell: String },
    Help,
    Version,
}

pub struct Options {
    pub mode: Mode,
    pub dry_run: bool,
    pub yes: bool,
    pub force: bool,
    pub json: bool,
    pub quiet: bool,
    pub no_color: bool,
    pub lang: Option<String>,
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        mode: Mode::Request(Vec::new()),
        dry_run: false,
        yes: false,
        force: false,
        json: false,
        quiet: false,
        no_color: false,
        lang: None,
    };
    let mut request: Vec<String> = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => {
                opts.mode = Mode::Help;
                return Ok(opts);
            }
            "-V" | "--version" => {
                opts.mode = Mode::Version;
                return Ok(opts);
            }
            "-n" | "--dry-run" => opts.dry_run = true,
            "-y" | "--yes" => opts.yes = true,
            "-f" | "--force" => opts.force = true,
            "-j" | "--json" => opts.json = true,
            "-q" | "--quiet" => opts.quiet = true,
            "--no-color" => opts.no_color = true,
            "-l" | "--lang" => {
                i += 1;
                opts.lang = Some(args.get(i).ok_or("--lang needs a value")?.clone());
            }
            _ if arg.starts_with("--lang=") => {
                opts.lang = Some(arg["--lang=".len()..].to_string());
            }
            "--" => {
                request.extend(args[i + 1..].iter().cloned());
                break;
            }
            _ => {
                if request.is_empty() {
                    match arg.as_str() {
                        "explain" => {
                            opts.mode = Mode::Explain(args[i + 1..].to_vec());
                            return Ok(opts);
                        }
                        "history" => {
                            opts.mode = parse_history(&args[i + 1..])?;
                            return Ok(opts);
                        }
                        "config" => {
                            opts.mode = parse_config(&args[i + 1..])?;
                            return Ok(opts);
                        }
                        "rules" => {
                            opts.mode = Mode::Rules(parse_rules(&args[i + 1..])?);
                            return Ok(opts);
                        }
                        "alias" | "aliases" => {
                            opts.mode = Mode::Aliases(parse_aliases(&args[i + 1..])?);
                            return Ok(opts);
                        }
                        "words" | "word" | "dictionary" | "diction" => {
                            opts.mode = Mode::Words(parse_words(&args[i + 1..])?);
                            return Ok(opts);
                        }
                        "env" | "doctor" => {
                            opts.mode = Mode::Env;
                            return Ok(opts);
                        }
                        "completions" | "completion" => {
                            opts.mode = Mode::Completions {
                                shell: args.get(i + 1).cloned().unwrap_or_default(),
                            };
                            return Ok(opts);
                        }
                        "fix" => {
                            opts.mode = Mode::Fix;
                            return Ok(opts);
                        }
                        "again" => {
                            opts.mode = Mode::Again;
                            // Flags after the subcommand still count here
                            // (`tumi again -n`).
                            for rest in &args[i + 1..] {
                                match rest.as_str() {
                                    "-n" | "--dry-run" => opts.dry_run = true,
                                    "-y" | "--yes" => opts.yes = true,
                                    "-f" | "--force" => opts.force = true,
                                    "-j" | "--json" => opts.json = true,
                                    "-q" | "--quiet" => opts.quiet = true,
                                    _ => {}
                                }
                            }
                            return Ok(opts);
                        }
                        "version" => {
                            opts.mode = Mode::Version;
                            return Ok(opts);
                        }
                        "help" => {
                            opts.mode = Mode::Help;
                            return Ok(opts);
                        }
                        _ => {}
                    }
                }
                request.push(arg.clone());
            }
        }
        i += 1;
    }

    opts.mode = Mode::Request(request);
    Ok(opts)
}

fn parse_history(args: &[String]) -> Result<Mode, String> {
    let mut clear = false;
    let mut limit = None;
    for arg in args {
        match arg.as_str() {
            "--clear" | "-c" => clear = true,
            other => match other.parse::<usize>() {
                Ok(n) => limit = Some(n),
                Err(_) => return Err(format!("unexpected history argument: {other}")),
            },
        }
    }
    Ok(Mode::History { clear, limit })
}

fn parse_config(args: &[String]) -> Result<Mode, String> {
    let Some(first) = args.first() else {
        return Ok(Mode::Config(ConfigAction::Show));
    };
    let action = match first.as_str() {
        "--path" => ConfigAction::Path,
        "--edit" | "-e" => ConfigAction::Edit,
        "--check" => ConfigAction::Check,
        "--import" => ConfigAction::Import {
            from: args.get(1).cloned(),
        },
        "--import-shell" => ConfigAction::ImportShell {
            files: args[1..].to_vec(),
        },
        "--link" => ConfigAction::Link {
            target: args.get(1).cloned(),
        },
        other => return Err(format!("unexpected config argument: {other}")),
    };
    Ok(Mode::Config(action))
}

fn parse_rules(args: &[String]) -> Result<RulesAction, String> {
    match args.first().map(|s| s.as_str()) {
        None | Some("list") => Ok(RulesAction::List),
        Some("add") => {
            let mut positionals: Vec<String> = Vec::new();
            let mut explain = None;
            let mut risk = "confirm".to_string();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--explain" => {
                        i += 1;
                        explain = Some(args.get(i).ok_or("--explain needs some text")?.clone());
                    }
                    "--risk" => {
                        i += 1;
                        risk = args.get(i).ok_or("--risk needs a value")?.clone();
                    }
                    other => positionals.push(other.to_string()),
                }
                i += 1;
            }
            let match_phrase = positionals
                .first()
                .cloned()
                .ok_or("rules add needs a match phrase, e.g. \"deploy {app}\"")?;
            let run = positionals
                .get(1)
                .cloned()
                .ok_or("rules add needs a command, e.g. \"./deploy.sh {app}\"")?;
            Ok(RulesAction::Add {
                match_phrase,
                run,
                explain,
                risk,
            })
        }
        Some("remove" | "rm" | "delete") => Ok(RulesAction::Remove {
            match_phrase: args
                .get(1)
                .cloned()
                .ok_or("rules remove needs the match phrase")?,
        }),
        Some("show") => Ok(RulesAction::Show {
            name: args.get(1).cloned().ok_or("rules show needs a rule name")?,
        }),
        Some(other) if !other.starts_with('-') => Ok(RulesAction::Show {
            name: other.to_string(),
        }),
        Some(other) => Err(format!("unexpected rules argument: {other}")),
    }
}

fn parse_words(args: &[String]) -> Result<WordsAction, String> {
    match args.first().map(|s| s.as_str()) {
        None | Some("list") => Ok(WordsAction::List),
        Some("add") => Ok(WordsAction::Add {
            word: args
                .get(1)
                .cloned()
                .ok_or("words add needs a word, e.g. `tumi words add rizz show`")?,
            meaning: args
                .get(2)
                .cloned()
                .ok_or("words add needs a meaning, e.g. `tumi words add rizz show`")?,
        }),
        Some("remove" | "rm" | "delete") => Ok(WordsAction::Remove {
            word: args.get(1).cloned().ok_or("words remove needs a word")?,
        }),
        Some(other) => Err(format!("unexpected words argument: {other}")),
    }
}

fn parse_aliases(args: &[String]) -> Result<AliasAction, String> {
    match args.first().map(|s| s.as_str()) {
        None | Some("list") => Ok(AliasAction::List),
        Some("add") => {
            let name = args
                .get(1)
                .cloned()
                .ok_or("alias add needs a name, e.g. `tumi alias add gs \"git status\"`")?;
            let command = args[2..].join(" ");
            if command.trim().is_empty() {
                return Err("alias add needs a command".into());
            }
            Ok(AliasAction::Add { name, command })
        }
        Some("remove" | "rm" | "delete") => Ok(AliasAction::Remove {
            name: args.get(1).cloned().ok_or("alias remove needs a name")?,
        }),
        Some(other) => Err(format!("unexpected alias argument: {other}")),
    }
}

pub fn print_help() {
    println!(
        "tumi {} - talk to your terminal in plain English",
        env!("CARGO_PKG_VERSION")
    );
    println!();
    println!("USAGE:");
    println!("  tumi <request...>             work out a command and run it");
    println!("  tumi explain <command...>     break a shell command into parts");
    println!("  tumi history [N] [--clear]    show or clear past requests");
    println!("  tumi again                    repeat the last command");
    println!("  tumi config [--path|--edit]   show or edit the config");
    println!("  tumi config --import FILE    merge settings from an older config");
    println!("  tumi config --import-shell [FILES...]");
    println!("                                read aliases/functions from shell files");
    println!("  tumi config --link [DIR]      symlink the config into your dotfiles");
    println!("  tumi config --check           look for config mistakes");
    println!("  tumi rules                    list everything tumi understands");
    println!("  tumi rules <name>             details for one rule");
    println!("  tumi rules add \"match {{x}}\" \"cmd {{x}}\" [--explain TEXT] [--risk LEVEL]");
    println!("                                add your own rule");
    println!("  tumi rules remove \"match {{x}}\"");
    println!("  tumi alias [list]             your aliases");
    println!("  tumi alias add NAME COMMAND...");
    println!("  tumi alias remove NAME");
    println!("  tumi words [list]             your own dictionary");
    println!("  tumi words add WORD MEANING   teach tumi a word");
    println!("  tumi words remove WORD");
    println!("  tumi env                      what tumi sees about this machine");
    println!("  tumi fix                      suggest a fix for the last failure");
    println!("  tumi completions <shell>      bash, zsh or fish completion script");
    println!("  tumi                          interactive mode");
    println!();
    println!("OPTIONS:");
    println!("  -n, --dry-run     print the command without running it");
    println!("  -y, --yes         run without asking");
    println!("  -f, --force       override safety warnings");
    println!("  -j, --json        print the result as JSON");
    println!("  -q, --quiet       only print the command");
    println!("      --no-color    plain output");
    println!("  -l, --lang <code> language (en)");
    println!();
    println!("EXAMPLES:");
    println!("  tumi install vlc and gimp");
    println!("  tumi whats eating my ram");
    println!("  tumi find pdfs bigger than 5mb in downloads");
    println!("  tumi yeet node_modules");
    println!("  tumi restart the ssh service");
    println!("  tumi explain tar -xzf backup.tar.gz");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(|w| w.to_string()).collect()
    }

    #[test]
    fn parses_flags_and_request() {
        let o = parse(&args("-n install vlc")).unwrap();
        assert!(o.dry_run);
        assert_eq!(o.mode, Mode::Request(vec!["install".into(), "vlc".into()]));
    }

    #[test]
    fn parses_subcommands() {
        assert_eq!(
            parse(&args("explain ls -la")).unwrap().mode,
            Mode::Explain(vec!["ls".into(), "-la".into()])
        );
        assert_eq!(
            parse(&args("rules")).unwrap().mode,
            Mode::Rules(RulesAction::List)
        );
        assert_eq!(parse(&args("again")).unwrap().mode, Mode::Again);
        assert_eq!(
            parse(&args("history 5")).unwrap().mode,
            Mode::History {
                clear: false,
                limit: Some(5)
            }
        );
    }

    #[test]
    fn explain_keeps_its_own_flags() {
        let o = parse(&args("explain tail -n 20 file")).unwrap();
        assert!(!o.dry_run);
        assert_eq!(
            o.mode,
            Mode::Explain(vec!["tail".into(), "-n".into(), "20".into(), "file".into()])
        );
    }

    #[test]
    fn double_dash_stops_flag_parsing() {
        let o = parse(&args("-n -- -weird app")).unwrap();
        assert!(o.dry_run);
        assert_eq!(o.mode, Mode::Request(vec!["-weird".into(), "app".into()]));
    }

    #[test]
    fn lang_flag_works() {
        assert_eq!(
            parse(&args("--lang=es install vlc")).unwrap().lang,
            Some("es".into())
        );
        assert_eq!(
            parse(&args("--lang en install vlc")).unwrap().lang,
            Some("en".into())
        );
    }

    #[test]
    fn missing_lang_value_errors() {
        assert!(parse(&args("--lang")).is_err());
    }

    #[test]
    fn flags_after_again_still_apply() {
        let o = parse(&args("again -n")).unwrap();
        assert_eq!(o.mode, Mode::Again);
        assert!(o.dry_run);
    }

    #[test]
    fn rules_show_and_completions_parse() {
        assert_eq!(
            parse(&args("rules install")).unwrap().mode,
            Mode::Rules(RulesAction::Show {
                name: "install".into()
            })
        );
        assert_eq!(
            parse(&args("rules show install")).unwrap().mode,
            Mode::Rules(RulesAction::Show {
                name: "install".into()
            })
        );
        assert_eq!(
            parse(&args("completions zsh")).unwrap().mode,
            Mode::Completions {
                shell: "zsh".into()
            }
        );
        assert_eq!(
            parse(&args("completions")).unwrap().mode,
            Mode::Completions {
                shell: String::new()
            }
        );
    }

    #[test]
    fn config_actions_parse() {
        assert_eq!(
            parse(&args("config")).unwrap().mode,
            Mode::Config(ConfigAction::Show)
        );
        assert_eq!(
            parse(&args("config --import")).unwrap().mode,
            Mode::Config(ConfigAction::Import { from: None })
        );
        assert_eq!(
            parse(&args("config --import /tmp/old.conf")).unwrap().mode,
            Mode::Config(ConfigAction::Import {
                from: Some("/tmp/old.conf".into())
            })
        );
        assert_eq!(
            parse(&args("config --import-shell ~/.zshrc")).unwrap().mode,
            Mode::Config(ConfigAction::ImportShell {
                files: vec!["~/.zshrc".into()]
            })
        );
        assert_eq!(
            parse(&args("config --link /tmp/dots")).unwrap().mode,
            Mode::Config(ConfigAction::Link {
                target: Some("/tmp/dots".into())
            })
        );
    }
}
