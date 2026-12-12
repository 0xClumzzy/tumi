//! Interactive mode: `tumi` with no arguments on a terminal.

use std::io::{self, BufRead, Write};

use crate::app::App;
use crate::i18n::{t, Lang, Msg};

pub fn start(app: &mut App) -> i32 {
    app.interactive = true;
    app.ui.banner(app.lang);
    let stdin = io::stdin();
    loop {
        print!("{}", app.ui.prompt());
        io::stdout().flush().ok();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match line {
            ":q" | ":quit" | "exit" | "quit" | "q" => break,
            ":help" | "help" => print_help(app),
            ":history" => {
                app.run_history(Some(10), false);
            }
            ":fix" => {
                app.run_fix();
            }
            ":clear" => {
                print!("\x1b[2J\x1b[H");
                app.ui.banner(app.lang);
            }
            _ if line.starts_with(":lang") => {
                let code = line.split_whitespace().nth(1);
                match code.and_then(Lang::from_code) {
                    Some(lang) => {
                        app.lang = lang;
                        app.env.lang = lang;
                        app.ui.info(&format!("language: {}", lang.name()));
                    }
                    None => app.ui.warn("only `en` is supported right now"),
                }
            }
            _ => {
                app.handle(line);
            }
        }
    }
    println!("{}", t(app.lang, Msg::Bye));
    0
}

fn print_help(app: &App) {
    app.ui.info("type a request in plain English, for example:");
    for example in [
        "install vlc and gimp",
        "what's eating my ram",
        "find pdfs bigger than 5mb in downloads",
        "last 20 lines of log.txt",
        "restart the ssh service",
    ] {
        app.ui.dim(&format!("  {example}"));
    }
    println!();
    app.ui.info("commands:");
    for (cmd, what) in [
        (":help", "this help"),
        (":history", "recent requests"),
        (":fix", "suggest a fix for the last failure"),
        (":clear", "clear the screen"),
        (":q", "quit"),
    ] {
        println!("  {:<10} {}", cmd, what);
    }
    println!();
    app.ui.info("chat follow-ups:");
    for example in [
        "again",
        "do that in downloads",
        "what did you do",
    ] {
        app.ui.dim(&format!("  {example}"));
    }
}
