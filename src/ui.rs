//! Terminal output: colors, previews and prompts.

use std::env;
use std::io::{self, IsTerminal, Write};

use crate::i18n::{t, Lang, Msg};
use crate::safety::Risk;

#[derive(Clone, Copy)]
pub enum Style {
    Bold,
    Dim,
    Green,
    Yellow,
    Red,
    Cyan,
}

pub struct Ui {
    color: bool,
    quiet: bool,
}

impl Ui {
    pub fn new(no_color: bool, quiet: bool) -> Ui {
        let color = !no_color
            && env::var_os("NO_COLOR").is_none()
            && io::stdout().is_terminal()
            && env::var("TERM").map(|term| term != "dumb").unwrap_or(true);
        Ui { color, quiet }
    }

    pub fn paint(&self, style: Style, text: &str) -> String {
        if !self.color {
            return text.to_string();
        }
        let code = match style {
            Style::Bold => "1",
            Style::Dim => "2",
            Style::Green => "32",
            Style::Yellow => "33",
            Style::Red => "31",
            Style::Cyan => "36",
        };
        format!("\x1b[{code}m{text}\x1b[0m")
    }

    /// Show the command we are about to run plus its explanation.
    pub fn preview(&self, command: &str, explanation: &str, risk: Risk) {
        if self.quiet {
            println!("{command}");
            return;
        }
        let mut lines = command.lines();
        if let Some(first) = lines.next() {
            println!(
                "  {} {}",
                self.paint(Style::Green, "→"),
                self.paint(Style::Bold, first)
            );
        }
        for line in lines {
            println!("    {}", self.paint(Style::Bold, line));
        }
        if !explanation.is_empty() {
            println!("    {}", self.paint(Style::Dim, explanation));
        }
        match risk {
            Risk::Safe => {}
            Risk::Confirm => {
                println!("  {}", self.paint(Style::Yellow, "! this changes things"))
            }
            Risk::Dangerous => {
                println!(
                    "  {}",
                    self.paint(Style::Red, "! destructive - double check")
                )
            }
        }
    }

    /// Ask before running something. `None` means we cannot ask (no terminal).
    pub fn confirm(&self, lang: Lang) -> Option<bool> {
        if !io::stdin().is_terminal() {
            return None;
        }
        print!("  {} ", self.paint(Style::Cyan, t(lang, Msg::RunIt)));
        io::stdout().flush().ok();
        let mut line = String::new();
        if io::stdin().read_line(&mut line).is_err() {
            return Some(false);
        }
        let answer = line.trim().to_lowercase();
        Some(matches!(
            answer.as_str(),
            "y" | "yes" | "yeah" | "ye" | "s" | "si" | "sí" | "sim" | "o" | "oui" | "j" | "ja"
        ))
    }

    pub fn error(&self, msg: &str) {
        eprintln!("  {} {msg}", self.paint(Style::Red, "x"));
    }

    pub fn warn(&self, msg: &str) {
        eprintln!("  {} {msg}", self.paint(Style::Yellow, "!"));
    }

    pub fn info(&self, msg: &str) {
        println!("  {msg}");
    }

    pub fn dim(&self, msg: &str) {
        println!("  {}", self.paint(Style::Dim, msg));
    }

    pub fn banner(&self, lang: Lang) {
        println!();
        println!(
            "  {}  {}",
            self.paint(Style::Cyan, "tumi"),
            self.paint(Style::Dim, t(lang, Msg::Welcome))
        );
        println!("  {}", self.paint(Style::Dim, t(lang, Msg::HelpHint)));
        println!();
    }

    pub fn prompt(&self) -> String {
        format!("{} ", self.paint(Style::Cyan, ">"))
    }
}
