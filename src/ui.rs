//! Terminal output: cozy colors, shell-aware highlighting, previews, prompts.
//!
//! Colors adapt to the terminal: truecolor when it says so, the 256-color
//! palette when it can, plain ANSI otherwise, and no escapes at all when
//! `--no-color`, `NO_COLOR` or a dumb terminal is in play.

use std::env;
use std::io::{self, IsTerminal, Write};

use crate::i18n::{t, Lang, Msg};
use crate::safety::Risk;

#[derive(Clone, Copy)]
pub enum Style {
    Bold,
    Dim,
}

/// How many colors the terminal can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Depth {
    None,
    Basic,
    Ansi256,
    TrueColor,
}

/// A soft color from the cozy palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Program names and the tumi prompt.
    Accent,
    /// The first word of a command.
    Command,
    /// `git status`, `docker ps`: the word after a known tool.
    Subcommand,
    /// `-y`, `--oneline`.
    Flag,
    /// Quoted strings.
    Text,
    /// `$HOME`, `FOO=bar`.
    Variable,
    /// `|`, `&&`, `>`, `;`.
    Operator,
    /// Bare numbers.
    Number,
    /// File, folder and URL-ish words.
    Path,
    /// `# like this`
    Comment,
    /// Quiet secondary text.
    Muted,
    /// Completed successfully.
    Good,
    /// Something that changes things.
    Warn,
    /// Destructive or refused.
    Bad,
}

pub struct Ui {
    depth: Depth,
    quiet: bool,
}

impl Ui {
    pub fn new(no_color: bool, quiet: bool) -> Ui {
        Ui {
            depth: detect_depth(no_color),
            quiet,
        }
    }

    pub fn paint(&self, style: Style, text: &str) -> String {
        if self.depth == Depth::None {
            return text.to_string();
        }
        let code = match style {
            Style::Bold => "1",
            Style::Dim => "2",
        };
        format!("\x1b[{code}m{text}\x1b[0m")
    }

    /// Paint text with a palette tone, downsampling to what the terminal
    /// supports.
    pub fn tone(&self, tone: Tone, text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        let rgb = tone_rgb(tone);
        match self.depth {
            Depth::None => text.to_string(),
            Depth::Basic => format!("\x1b[{}m{text}\x1b[0m", basic_code(tone)),
            Depth::Ansi256 => format!("\x1b[38;5;{}m{text}\x1b[0m", xterm256(rgb)),
            Depth::TrueColor => format!(
                "\x1b[38;2;{};{};{}m{text}\x1b[0m",
                rgb.0, rgb.1, rgb.2
            ),
        }
    }

    /// A shell command with each part in its own color.
    pub fn highlight(&self, command: &str) -> String {
        if self.depth == Depth::None {
            return command.to_string();
        }
        let mut out = String::with_capacity(command.len());
        for span in shell_spans(command) {
            match part_tone(span.part) {
                Some(tone) => out.push_str(&self.tone(tone, &span.text)),
                None => out.push_str(&span.text),
            }
        }
        out
    }

    /// Show the command we are about to run plus its explanation.
    pub fn preview(&self, command: &str, explanation: &str, risk: Risk) {
        if self.quiet {
            println!("{command}");
            return;
        }
        let arrow = self.tone(Tone::Accent, "→");
        for (i, line) in command.lines().enumerate() {
            if i == 0 {
                println!("  {arrow} {}", self.highlight(line));
            } else {
                println!("    {}", self.highlight(line));
            }
        }
        if !explanation.is_empty() {
            println!("    {}", self.tone(Tone::Muted, explanation));
        }
        match risk {
            Risk::Safe => {}
            Risk::Confirm => {
                println!("    {}", self.tone(Tone::Warn, "· changes things"))
            }
            Risk::Dangerous => println!(
                "    {}",
                self.tone(Tone::Bad, "· destructive, double check")
            ),
        }
    }

    /// Ask before running something. `None` means we cannot ask (no terminal).
    pub fn confirm(&self, lang: Lang) -> Option<bool> {
        if !io::stdin().is_terminal() {
            return None;
        }
        print!("  {} ", self.tone(Tone::Accent, t(lang, Msg::RunIt)));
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
        eprintln!("  {} {msg}", self.tone(Tone::Bad, "×"));
    }

    pub fn warn(&self, msg: &str) {
        eprintln!("  {} {msg}", self.tone(Tone::Warn, "!"));
    }

    pub fn info(&self, msg: &str) {
        println!("  {msg}");
    }

    pub fn dim(&self, msg: &str) {
        println!("  {}", self.paint(Style::Dim, msg));
    }

    pub fn is_quiet(&self) -> bool {
        self.quiet
    }

    /// One line of a command's stderr, under a soft rose gutter.
    pub fn err_line(&self, line: &str) {
        let line = line.trim_end();
        if line.is_empty() {
            eprintln!();
            return;
        }
        self.err_begin(line);
        self.err_end();
    }

    /// Start a stderr line that may not be complete yet (a password prompt,
    /// for example), so it shows up immediately.
    pub fn err_begin(&self, text: &str) {
        eprint!("  {} {text}", self.tone(Tone::Bad, "│"));
    }

    /// More text for the line started by `err_begin`.
    pub fn err_more(&self, text: &str) {
        eprint!("{text}");
    }

    pub fn err_end(&self) {
        eprintln!();
    }

    /// A quiet success footer, for the interactive mode.
    pub fn done(&self, took: &str) {
        println!(
            "  {} {}",
            self.tone(Tone::Good, "✓"),
            self.paint(Style::Dim, &format!("done in {took}"))
        );
    }

    /// A failure footer with the exit code.
    pub fn failed(&self, code: i32, took: &str) {
        eprintln!(
            "  {} {}",
            self.tone(Tone::Bad, "×"),
            self.paint(Style::Bold, &format!("exit {code} after {took}"))
        );
        eprintln!(
            "    {}",
            self.paint(
                Style::Dim,
                "that failed - `tumi fix` can suggest a next step"
            )
        );
    }

    /// A chat-style line from tumi, for the conversational replies.
    pub fn say(&self, msg: &str) {
        println!("  {} {msg}", self.tone(Tone::Accent, "tumi"));
    }

    pub fn banner(&self, lang: Lang) {
        println!();
        println!(
            "  {}  {}",
            self.tone(Tone::Accent, "tumi"),
            self.paint(Style::Dim, t(lang, Msg::Welcome))
        );
        println!("  {}", self.paint(Style::Dim, t(lang, Msg::HelpHint)));
        println!();
    }

    pub fn prompt(&self) -> String {
        format!("{} ", self.tone(Tone::Accent, "❯"))
    }
}

fn detect_depth(no_color: bool) -> Depth {
    if no_color
        || env::var_os("NO_COLOR").is_some()
        || env::var("CLICOLOR").map(|v| v == "0").unwrap_or(false)
        || !io::stdout().is_terminal()
        || env::var("TERM").map(|term| term == "dumb").unwrap_or(false)
    {
        return Depth::None;
    }
    let colorterm = env::var("COLORTERM").unwrap_or_default().to_lowercase();
    if colorterm.contains("truecolor") || colorterm.contains("24bit") {
        return Depth::TrueColor;
    }
    let term = env::var("TERM").unwrap_or_default().to_lowercase();
    if term.contains("truecolor") || term.contains("24bit") {
        Depth::TrueColor
    } else if term.contains("256color") {
        Depth::Ansi256
    } else {
        Depth::Basic
    }
}

// ── the palette ───────────────────────────────────────────────────────────

fn tone_rgb(tone: Tone) -> (u8, u8, u8) {
    match tone {
        Tone::Accent => (0xe8, 0xa8, 0x7c),    // peach
        Tone::Command => (0xe6, 0xb8, 0x8c),   // apricot
        Tone::Subcommand => (0x9f, 0xc9, 0xc0),// soft teal
        Tone::Flag => (0xc3, 0xaa, 0xdc),      // lavender
        Tone::Text => (0xa9, 0xc4, 0x9a),      // sage
        Tone::Variable => (0xd9, 0x9a, 0x8b),  // terracotta
        Tone::Operator => (0x8f, 0xa6, 0xc2),  // dusty blue
        Tone::Number => (0xe3, 0xd0, 0x9b),    // sand
        Tone::Path => (0x93, 0xc5, 0xd1),      // frost
        Tone::Comment => (0x7d, 0x77, 0x85),   // warm gray
        Tone::Muted => (0x9a, 0x94, 0xa0),     // lilac gray
        Tone::Good => (0xa9, 0xc4, 0x9a),      // sage
        Tone::Warn => (0xdf, 0xbe, 0x8f),
        Tone::Bad => (0xd9, 0x8f, 0x8f),
    }
}

fn part_tone(part: Part) -> Option<Tone> {
    Some(match part {
        Part::Plain => return None,
        Part::Command => Tone::Command,
        Part::Subcommand => Tone::Subcommand,
        Part::Flag => Tone::Flag,
        Part::Text => Tone::Text,
        Part::Variable => Tone::Variable,
        Part::Operator => Tone::Operator,
        Part::Number => Tone::Number,
        Part::Path => Tone::Path,
        Part::Comment => Tone::Comment,
    })
}

fn dist2(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let d = |x: u8, y: u8| {
        let d = x as i32 - y as i32;
        (d * d) as u32
    };
    d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
}

/// The 16 classic ANSI colors can't show pastels, so map each tone to its
/// closest classic meaning instead of its closest RGB value.
fn basic_code(tone: Tone) -> u8 {
    match tone {
        Tone::Accent => 33,
        Tone::Command => 96,
        Tone::Subcommand => 36,
        Tone::Flag => 95,
        Tone::Text => 92,
        Tone::Variable => 91,
        Tone::Operator => 97,
        Tone::Number => 93,
        Tone::Path => 94,
        Tone::Comment | Tone::Muted => 90,
        Tone::Good => 92,
        Tone::Warn => 33,
        Tone::Bad => 31,
    }
}

const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

fn cube_index(value: u8) -> usize {
    CUBE.iter()
        .enumerate()
        .min_by_key(|(_, level)| (value as i32 - **level as i32).abs())
        .map(|(i, _)| i)
        .unwrap_or(0)
}

fn xterm256(rgb: (u8, u8, u8)) -> u8 {
    let (r, g, b) = rgb;
    let (ri, gi, bi) = (cube_index(r), cube_index(g), cube_index(b));
    let cube = (16 + 36 * ri + 6 * gi + bi) as u8;
    let cube_rgb = (CUBE[ri], CUBE[gi], CUBE[bi]);

    let avg = (r as u16 + g as u16 + b as u16) / 3;
    let gray_i = (avg.saturating_sub(8) / 10).min(23) as u8;
    let gray_v = 8 + 10 * gray_i;
    let gray_rgb = (gray_v, gray_v, gray_v);

    if dist2(rgb, gray_rgb) < dist2(rgb, cube_rgb) {
        232 + gray_i
    } else {
        cube
    }
}

// ── shell highlighting ───────────────────────────────────────────────────

/// What one piece of a command is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Plain,
    Command,
    Subcommand,
    Flag,
    Text,
    Variable,
    Operator,
    Number,
    Path,
    Comment,
}

/// A piece of the command, with the exact text it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub part: Part,
    pub text: String,
}

enum Piece<'a> {
    Space(&'a str),
    Op(&'a str),
    Word(&'a str),
    Quoted(&'a str),
    Comment(&'a str),
}

/// Words that keep the command position open: `sudo git status` should
/// highlight `git` as the command.
const PREFIX_CMDS: &[&str] = &[
    "sudo", "doas", "env", "time", "nice", "nohup", "command", "exec", "builtin", "xargs",
    "watch",
];

/// Tools whose second word is a subcommand.
const MULTIWORD: &[&str] = &[
    "git", "docker", "podman", "cargo", "npm", "pnpm", "yarn", "systemctl", "apt", "apt-get",
    "dnf", "yum", "zypper", "pacman", "yay", "brew", "kubectl", "rustup", "go", "pip", "pip3",
    "conda", "flatpak", "snap", "tumi", "gh",
];

fn is_op(c: char) -> bool {
    matches!(c, '|' | '&' | ';' | '<' | '>' | '(' | ')')
}

fn lex(input: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let start = i;
        let ch = input[i..].chars().next().unwrap();
        if ch.is_whitespace() {
            while i < input.len() {
                let c = input[i..].chars().next().unwrap();
                if !c.is_whitespace() {
                    break;
                }
                i += c.len_utf8();
            }
            pieces.push(Piece::Space(&input[start..i]));
        } else if ch == '#' {
            while i < input.len() && !input[i..].starts_with('\n') {
                i += input[i..].chars().next().unwrap().len_utf8();
            }
            pieces.push(Piece::Comment(&input[start..i]));
        } else if matches!(ch, '\'' | '"' | '`') {
            let quote = ch;
            i += ch.len_utf8();
            while i < input.len() {
                let c = input[i..].chars().next().unwrap();
                i += c.len_utf8();
                if c == '\\' && quote != '\'' && i < input.len() {
                    i += input[i..].chars().next().unwrap().len_utf8();
                } else if c == quote {
                    break;
                }
            }
            pieces.push(Piece::Quoted(&input[start..i]));
        } else if is_op(ch) {
            i += ch.len_utf8();
            while i < input.len() {
                let c = input[i..].chars().next().unwrap();
                if !is_op(c) {
                    break;
                }
                i += c.len_utf8();
            }
            pieces.push(Piece::Op(&input[start..i]));
        } else {
            while i < input.len() {
                let c = input[i..].chars().next().unwrap();
                if c.is_whitespace() || is_op(c) || matches!(c, '\'' | '"' | '`') {
                    break;
                }
                i += c.len_utf8();
            }
            pieces.push(Piece::Word(&input[start..i]));
        }
    }
    pieces
}

/// Split a shell command into colored parts. The concatenated span text is
/// always exactly the input.
pub fn shell_spans(input: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut expect_command = true;
    let mut expect_path = false;
    let mut last_command: Option<String> = None;
    let mut sub_seen = false;

    for piece in lex(input) {
        match piece {
            Piece::Space(text) => {
                if text.contains('\n') {
                    expect_command = true;
                    last_command = None;
                    sub_seen = false;
                }
                spans.push(Span {
                    part: Part::Plain,
                    text: text.to_string(),
                });
            }
            Piece::Comment(text) => spans.push(Span {
                part: Part::Comment,
                text: text.to_string(),
            }),
            Piece::Quoted(text) => {
                if expect_command {
                    expect_command = false;
                    last_command = None;
                }
                expect_path = false;
                spans.push(Span {
                    part: Part::Text,
                    text: text.to_string(),
                });
            }
            Piece::Op(text) => {
                // `>&2` duplicates a file descriptor; `> file` writes to one.
                let redirect =
                    (text.contains('>') || text.starts_with('<')) && !text.ends_with('&');
                spans.push(Span {
                    part: Part::Operator,
                    text: text.to_string(),
                });
                if redirect {
                    expect_path = true;
                } else if text.contains('|') || text.contains('&') || text.contains(';') {
                    expect_command = true;
                    last_command = None;
                    sub_seen = false;
                }
            }
            Piece::Word(text) => {
                let part = if expect_command {
                    expect_command = false;
                    last_command = Some(base_name(text));
                    sub_seen = false;
                    Part::Command
                } else if expect_path {
                    expect_path = false;
                    Part::Path
                } else if text.starts_with('-') && text.len() > 1 {
                    Part::Flag
                } else if text.starts_with('$') || is_assignment(text) {
                    Part::Variable
                } else if text.parse::<f64>().is_ok() {
                    Part::Number
                } else if looks_like_path(text) {
                    Part::Path
                } else if !sub_seen
                    && last_command
                        .as_deref()
                        .map(|c| MULTIWORD.contains(&c))
                        .unwrap_or(false)
                {
                    sub_seen = true;
                    Part::Subcommand
                } else {
                    Part::Plain
                };
                // `sudo`, `env`, `time`... are not the command themselves.
                if part == Part::Command && PREFIX_CMDS.contains(&text) {
                    expect_command = true;
                    last_command = None;
                }
                spans.push(Span {
                    part,
                    text: text.to_string(),
                });
            }
        }
    }
    spans
}

fn base_name(word: &str) -> String {
    word.rsplit('/')
        .next()
        .unwrap_or(word)
        .to_lowercase()
}

fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn looks_like_path(word: &str) -> bool {
    word.starts_with('~')
        || word.starts_with('.')
        || word.starts_with('/')
        || word.contains('/')
        || file_ext(word)
}

fn file_ext(word: &str) -> bool {
    match word.rsplit_once('.') {
        Some((_, ext)) => {
            !ext.is_empty()
                && ext.len() <= 5
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(command: &str) -> String {
        shell_spans(command)
            .into_iter()
            .map(|span| span.text)
            .collect()
    }

    fn parts(command: &str) -> Vec<(Part, String)> {
        shell_spans(command)
            .into_iter()
            .filter(|span| span.part != Part::Plain && !span.text.trim().is_empty())
            .map(|span| (span.part, span.text))
            .collect()
    }

    fn has(command: &str, part: Part, text: &str) -> bool {
        parts(command)
            .into_iter()
            .any(|(p, t)| p == part && t == text)
    }

    #[test]
    fn spans_rebuild_the_input() {
        for command in [
            "sudo apt-get install -y vlc",
            "git commit -m \"fix: the bug\"",
            "cat notes.txt | grep -i error > out.log",
            "echo $HOME && ls -la",
            "find . -name '*.pdf' -size +5M",
            "make build 2>&1 | tee log.txt",
            "",
            "   ",
        ] {
            assert_eq!(joined(command), command);
        }
    }

    #[test]
    fn commands_flags_and_strings() {
        assert!(has("git commit -m \"fix bug\"", Part::Command, "git"));
        assert!(has("git commit -m \"fix bug\"", Part::Subcommand, "commit"));
        assert!(has("git commit -m \"fix bug\"", Part::Flag, "-m"));
        assert!(has("git commit -m \"fix bug\"", Part::Text, "\"fix bug\""));
    }

    #[test]
    fn sudo_keeps_the_command_position() {
        assert!(has("sudo apt-get install vlc", Part::Command, "sudo"));
        assert!(has("sudo apt-get install vlc", Part::Command, "apt-get"));
        assert!(has("sudo apt-get install vlc", Part::Subcommand, "install"));
    }

    #[test]
    fn pipes_start_a_new_command() {
        assert!(has("cat log.txt | grep error", Part::Command, "cat"));
        assert!(has("cat log.txt | grep error", Part::Command, "grep"));
        assert!(has("cat log.txt | grep error", Part::Operator, "|"));
        assert!(has("cat log.txt | grep error", Part::Path, "log.txt"));
    }

    #[test]
    fn redirect_targets_are_paths() {
        assert!(has("echo hi > notes.txt", Part::Operator, ">"));
        assert!(has("echo hi > notes.txt", Part::Path, "notes.txt"));
    }

    #[test]
    fn variables_numbers_and_comments() {
        assert!(has("echo $HOME", Part::Variable, "$HOME"));
        assert!(has("tail -n 20 log.txt", Part::Number, "20"));
        assert!(has("ls # list things", Part::Comment, "# list things"));
    }

    #[test]
    fn a_newline_restarts_the_command() {
        assert!(has("ls\nrm notes.txt", Part::Command, "rm"));
    }
}
