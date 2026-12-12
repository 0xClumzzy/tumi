//! Turn a messy human sentence into clean canonical tokens.
//!
//! `"yo pls gimme the last 20 lines of log.txt rn"` becomes
//! `["last", "20", "lines", "of", "log.txt"]`, so the rule catalog only needs
//! to speak one dialect: plain English.

use crate::i18n::{self, Lang};

#[derive(Clone, Debug, PartialEq)]
pub struct NormToken {
    /// Canonical lowercase text used for matching.
    pub text: String,
    /// Original spelling, used when a command needs the real value.
    pub raw: String,
}

/// Contractions and glued slang expand into plain words.
const CONTRACTIONS: &[(&str, &[&str])] = &[
    ("what's", &["what", "is"]),
    ("whats", &["what", "is"]),
    ("where's", &["where", "is"]),
    ("wheres", &["where", "is"]),
    ("who's", &["who", "is"]),
    ("how's", &["how", "is"]),
    ("that's", &["that", "is"]),
    ("it's", &["it", "is"]),
    ("i'm", &["i", "am"]),
    ("im", &["i", "am"]),
    ("don't", &["do", "not"]),
    ("dont", &["do", "not"]),
    ("doesn't", &["does", "not"]),
    ("isn't", &["is", "not"]),
    ("can't", &["can", "not"]),
    ("cant", &["can", "not"]),
    ("won't", &["will", "not"]),
    ("let's", &["let", "us"]),
    ("i've", &["i", "have"]),
    ("ive", &["i", "have"]),
    ("you're", &["you", "are"]),
    ("youre", &["you", "are"]),
    ("we're", &["we", "are"]),
    ("they're", &["they", "are"]),
    ("i'll", &["i", "will"]),
    ("gonna", &["going", "to"]),
    ("wanna", &["want", "to"]),
    ("gotta", &["got", "to"]),
    ("lemme", &["let", "me"]),
    ("dunno", &["do", "not", "know"]),
    ("ain't", &["is", "not"]),
    ("y'all", &["you", "all"]),
];

/// Single-word slang and shorthand.
const SLANG: &[(&str, &str)] = &[
    ("lappy", "computer"),
    ("laptop", "computer"),
    ("rig", "computer"),
    ("box", "computer"),
    ("machine", "computer"),
    ("pc", "computer"),
    ("brain", "memory"),
    ("laggy", "slow"),
    ("lagging", "slow"),
    ("freezing", "slow"),
    ("chonk", "big"),
    ("thicc", "big"),
    ("beefy", "big"),
    ("heavy", "big"),
    ("smol", "small"),
    ("lil", "small"),
    ("peep", "show"),
    ("scope", "show"),
    ("suss", "check"),
    ("net", "network"),
    ("hdd", "disk"),
    ("ssd", "disk"),
    ("pix", "images"),
    ("pics", "images"),
    ("pic", "image"),
    ("vid", "videos"),
    ("vids", "videos"),
    ("tunes", "music"),
    ("songs", "music"),
    ("docs", "documents"),
    ("dl", "downloads"),
    ("dls", "downloads"),
    ("dir", "folder"),
    ("directory", "folder"),
    ("directories", "folder"),
    ("repository", "repo"),
    ("wi-fi", "wifi"),
    ("wireless", "wifi"),
    ("u", "you"),
    ("ur", "your"),
    ("r", "are"),
    ("2", "to"),
    ("4", "for"),
    ("b4", "before"),
    ("cuz", "because"),
    ("coz", "because"),
    ("nuke", "delete"),
    ("yeet", "delete"),
    ("rip", "delete"),
    ("toss", "delete"),
    ("bin", "delete"),
    ("ditch", "delete"),
    ("86", "delete"),
    ("eating", "using"),
    ("hogging", "using"),
    ("flex", "show"),
    ("prolly", "probably"),
    ("prob", "probably"),
    ("kiddo", "you"),
    ("chief", "you"),
    ("gimme", "get"),
];

/// Multi-word slang, applied after single tokens.
const PHRASES: &[(&[&str], &[&str])] = &[
    (&["get", "rid", "of"], &["delete"]),
    (&["throw", "away"], &["delete"]),
    (&["wipe", "out"], &["delete"]),
    (&["clean", "up"], &["clean"]),
    (&["free", "up"], &["clean"]),
    (&["check", "out"], &["show"]),
    (&["look", "at"], &["show"]),
    (&["look", "up"], &["lookup"]),
    (&["zip", "up"], &["zip"]),
    (&["peek", "at"], &["show"]),
    (&["pull", "up"], &["show"]),
    (&["set", "up"], &["install"]),
    (&["hook", "up"], &["install"]),
    (&["spin", "up"], &["start"]),
    (&["fire", "up"], &["start"]),
    (&["boot", "up"], &["start"]),
    (&["shut", "down"], &["shutdown"]),
    (&["power", "off"], &["shutdown"]),
    (&["log", "out"], &["logout"]),
    (&["sign", "out"], &["logout"]),
    (&["turn", "off"], &["stop"]),
    (&["turn", "on"], &["start"]),
    (&["switch", "off"], &["stop"]),
    (&["switch", "on"], &["start"]),
    (&["taking", "up"], &["using"]),
    (&["kind", "of"], &[]),
    (&["sort", "of"], &[]),
    (&["a", "lot", "of"], &[]),
    (&["right", "now"], &[]),
    (&["for", "real"], &[]),
    (&["no", "cap"], &[]),
    (&["on", "god"], &[]),
    (&["vibe", "check"], &["check"]),
];

/// Words that carry no meaning for matching.
const FILLER: &[&str] = &[
    "a",
    "an",
    "the",
    "please",
    "pls",
    "plz",
    "plox",
    "thx",
    "thanks",
    "just",
    "like",
    "um",
    "uh",
    "hey",
    "ok",
    "okay",
    "so",
    "basically",
    "actually",
    "literally",
    "lowkey",
    "highkey",
    "ngl",
    "tbh",
    "fr",
    "deadass",
    "fam",
    "bro",
    "bruh",
    "dude",
    "mate",
    "maybe",
    "some",
    "my",
    "your",
    "our",
    "their",
    "this",
    "that",
    "these",
    "those",
    "you",
    "ya",
    "kinda",
    "sorta",
    "now",
    "asap",
    "rn",
    "imo",
    "imho",
    "tho",
    "though",
    "well",
    "hmm",
    "eh",
    "yo",
    "sup",
    "can",
    "could",
    "would",
    "will",
    "want",
    "need",
    "going",
    "got",
    "give",
    "me",
    "i",
    "probably",
];

/// Clean a literal from a rule pattern the same way request words are
/// cleaned: expand contractions and drop filler words. Slots (`{...}`) and
/// alternatives (`a|b`) are left untouched.
pub fn normalize_pattern_word(word: &str) -> Vec<String> {
    if word.starts_with('{') || word.contains('|') {
        return vec![word.to_string()];
    }
    let lower = word.to_lowercase().replace('\u{2019}', "'");
    let pieces: Vec<&str> = match CONTRACTIONS.iter().find(|(k, _)| *k == lower) {
        Some((_, expansion)) => expansion.to_vec(),
        None => vec![lower.as_str()],
    };
    pieces
        .into_iter()
        .filter(|piece| !FILLER.contains(piece))
        .map(|piece| piece.to_string())
        .collect()
}

pub fn normalize(input: &str, _lang: Lang, vocab: &[(String, String)]) -> Vec<NormToken> {
    let mut out: Vec<NormToken> = Vec::new();

    for word in input.split_whitespace() {
        let raw = clean_raw(word);
        if raw.is_empty() {
            continue;
        }
        let lower = raw.to_lowercase().replace('\u{2019}', "'");

        let pieces: Vec<&str> = match CONTRACTIONS.iter().find(|(k, _)| *k == lower) {
            Some((_, expansion)) => expansion.to_vec(),
            None => vec![lower.as_str()],
        };

        for piece in pieces {
            // Your own dictionary wins over everything else.
            let text = match vocab.iter().find(|(word, _)| word == piece) {
                Some((_, meaning)) => meaning.clone(),
                None => match i18n::canonical(piece) {
                    Some(en) => en.to_string(),
                    None => piece.to_string(),
                },
            };
            let text = match SLANG.iter().find(|(k, _)| *k == text) {
                Some((_, replacement)) => replacement.to_string(),
                None => text,
            };
            if text.is_empty() || FILLER.contains(&text.as_str()) {
                continue;
            }
            out.push(NormToken {
                text,
                raw: raw.clone(),
            });
        }
    }

    apply_phrases(out)
}

fn apply_phrases(tokens: Vec<NormToken>) -> Vec<NormToken> {
    let mut out: Vec<NormToken> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    'outer: while i < tokens.len() {
        for (pattern, replacement) in PHRASES {
            if i + pattern.len() <= tokens.len()
                && pattern
                    .iter()
                    .enumerate()
                    .all(|(k, w)| tokens[i + k].text == *w)
            {
                let raw = tokens[i..i + pattern.len()]
                    .iter()
                    .map(|t| t.raw.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                for repl in *replacement {
                    out.push(NormToken {
                        text: (*repl).to_string(),
                        raw: raw.clone(),
                    });
                }
                i += pattern.len();
                continue 'outer;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

fn clean_raw(word: &str) -> String {
    let mut s = word.trim();
    // Matching pairs of surrounding quotes are not part of the value.
    for (open, close) in [
        ('"', '"'),
        ('\'', '\''),
        ('`', '`'),
        ('(', ')'),
        ('[', ']'),
        ('{', '}'),
    ] {
        if s.len() >= 2 && s.starts_with(open) && s.ends_with(close) {
            s = &s[1..s.len() - 1];
            break;
        }
    }
    s.trim_start_matches(|c: char| {
        matches!(c, '"' | '\'' | '`' | '(' | '[' | '{' | '¿' | '¡' | '<')
    })
    .trim_end_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | '`' | ')' | ']' | '}' | ',' | ';' | ':' | '!' | '?' | '>'
        )
    })
    .trim_end_matches(|c: char| c == '.' && !matches!(s, "." | ".."))
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(input: &str) -> Vec<String> {
        normalize(input, Lang::En, &[])
            .into_iter()
            .map(|t| t.text)
            .collect()
    }

    #[test]
    fn contractions_expand() {
        assert_eq!(
            texts("what's eating my ram"),
            vec!["what", "is", "using", "ram"]
        );
    }

    #[test]
    fn politeness_and_slang_go_away() {
        assert_eq!(texts("yo pls install vlc asap"), vec!["install", "vlc"]);
        assert_eq!(
            texts("gimme the last 20 lines of log.txt rn"),
            vec!["get", "last", "20", "lines", "of", "log.txt"]
        );
    }

    #[test]
    fn slang_maps_to_canonical() {
        assert_eq!(texts("yeet node_modules"), vec!["delete", "node_modules"]);
        assert_eq!(texts("spin up a server"), vec!["start", "server"]);
        assert_eq!(texts("peep my downloads"), vec!["show", "downloads"]);
    }

    #[test]
    fn phrases_merge() {
        assert_eq!(texts("get rid of old logs"), vec!["delete", "old", "logs"]);
        assert_eq!(
            texts("shut down the computer"),
            vec!["shutdown", "computer"]
        );
    }

    #[test]
    fn unknown_words_are_kept_as_is() {
        assert_eq!(texts("instala vlc"), vec!["instala", "vlc"]);
        assert_eq!(texts("安装 vlc"), vec!["安装", "vlc"]);
    }

    #[test]
    fn custom_words_apply() {
        let vocab = vec![("rizz".to_string(), "show".to_string())];
        let got: Vec<String> = normalize("rizz downloads", Lang::En, &vocab)
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(got, ["show", "downloads"]);
    }

    #[test]
    fn raw_spelling_is_preserved() {
        let toks = normalize("delete Big Notes.txt", Lang::En, &[]);
        assert_eq!(toks[1].raw, "Big");
        assert_eq!(toks[1].text, "big");
    }

    #[test]
    fn more_natural_words_map() {
        assert_eq!(texts("my laptop is slow"), ["computer", "is", "slow"]);
        assert_eq!(texts("create a directory"), ["create", "folder"]);
        assert_eq!(texts("zip up the project"), ["zip", "project"]);
        assert_eq!(
            texts("look up example.com"),
            ["lookup", "example.com"]
        );
    }
}
