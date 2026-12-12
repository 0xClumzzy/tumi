//! Chat-style replies and follow-ups for the interactive mode.
//!
//! No model, no network: a request is matched against small phrase tables and
//! answered with fixed text. Same words in, same reply out.

/// Something the user said about the previous command.
#[derive(Debug, PartialEq, Eq)]
pub enum FollowUp {
    /// "again", "do it again", "repeat that"
    Again,
    /// "do that in downloads", "same in ~/tmp"
    InDir(String),
    /// "what did you do", "show last"
    ShowLast,
}

/// A conversational follow-up, if the request is one.
pub fn follow_up(input: &str) -> Option<FollowUp> {
    // Keep path characters intact, only trim punctuation around words.
    let words: Vec<String> = input
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| {
                c.is_ascii_punctuation() && !matches!(c, '~' | '/' | '.' | '_' | '-')
            })
            .to_string()
        })
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return None;
    }
    let lower: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();

    // "…instead", "…please" are politeness, not part of the path.
    let mut end = lower.len();
    while end > 0 {
        match lower[end - 1].as_str() {
            "please" | "pls" | "instead" | "now" => end -= 1,
            _ => break,
        }
    }

    let text = lower[..end].join(" ");
    match text.as_str() {
        "again" | "do it again" | "do that again" | "repeat" | "repeat that" | "same thing"
        | "same again" | "one more time" | "run it again" => return Some(FollowUp::Again),
        "what did you do" | "what was that" | "show me that" | "show that" | "show last"
        | "last command" | "what was the last command" => return Some(FollowUp::ShowLast),
        _ => {}
    }

    const PREFIXES: &[&str] = &[
        "do that in",
        "do it in",
        "run that in",
        "run it in",
        "same in",
        "same but in",
        "that in",
        "again in",
        "in",
    ];
    for prefix in PREFIXES {
        let plen = prefix.split_whitespace().count();
        if end <= plen || lower[..plen].join(" ") != *prefix {
            continue;
        }
        let dir = words[plen..end].join(" ");
        if dir.is_empty() {
            continue;
        }
        // A bare "in <words>" only means "run that there" when it looks like
        // a path, so "in the terminal..." stays a normal request.
        if *prefix == "in" && end - plen > 1 && !dir.contains('/') && !dir.contains('~') {
            continue;
        }
        return Some(FollowUp::InDir(dir));
    }
    None
}

/// A chat reply for pure small talk, or `None` when the request should go to
/// the rule engine.
pub fn reply(input: &str) -> Option<&'static str> {
    let words: Vec<String> = input
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_string())
        .collect();
    if words.is_empty() {
        return None;
    }
    let w: Vec<&str> = words.iter().map(|word| word.as_str()).collect();
    let text = w.join(" ");

    if greeting(&w) {
        return Some(pick(GREETINGS, &text));
    }
    if how_are_you(&text) {
        return Some(pick(HOW_ARE_YOU, &text));
    }
    if identity(&w, &text) {
        return Some(pick(IDENTITY, &text));
    }
    if ai_question(&w, &text) {
        return Some(pick(AI_ANSWERS, &text));
    }
    if capabilities(&text) {
        return Some(pick(CAPABILITIES, &text));
    }
    if thanks(&w) {
        return Some(pick(THANKS_REPLIES, &text));
    }
    if bye(&text) {
        return Some(pick(BYES, &text));
    }
    if compliment(&text) {
        return Some(pick(COMPLIMENTS, &text));
    }
    if sorry(&text) {
        return Some(pick(SORRY_REPLIES, &text));
    }
    if acknowledgement(&text) {
        return Some(pick(ACKS, &text));
    }
    None
}

fn greeting(w: &[&str]) -> bool {
    const HEADS: &[&str] = &["hi", "hello", "hey", "yo", "sup", "howdy", "hiya", "heya", "hola"];
    const TAILS: &[&str] = &[
        "there", "tumi", "bot", "again", "friend", "buddy", "mate", "fam", "all", "yall",
        "everyone",
    ];
    if HEADS.contains(&w[0]) && w[1..].iter().all(|word| TAILS.contains(word)) {
        return true;
    }
    matches!(w.join(" ").as_str(), "good morning" | "good afternoon" | "good evening")
}

fn how_are_you(text: &str) -> bool {
    text.starts_with("how are you")
        || text.starts_with("how you doing")
        || text.starts_with("hows it going")
        || text.starts_with("how is it going")
        || matches!(
            text,
            "you good" | "you ok" | "you alright" | "how are things" | "whats up" | "what is up"
        )
}

fn identity(w: &[&str], text: &str) -> bool {
    (text.starts_with("who are you") && w.len() <= 5)
        || matches!(
            text,
            "what are you" | "whats your name" | "what is your name" | "your name"
        )
}

fn ai_question(w: &[&str], text: &str) -> bool {
    const KEYS: &[&str] = &[
        "ai", "bot", "robot", "human", "model", "llm", "gpt", "chatgpt", "claude", "machine",
        "person",
    ];
    let asks = text.starts_with("are you")
        || text.starts_with("you a ")
        || text.contains(" you a ")
        || text.contains(" you an ");
    asks && KEYS.iter().any(|key| w.contains(key))
}

fn capabilities(text: &str) -> bool {
    matches!(
        text,
        "what can you do"
            | "what do you do"
            | "what can i ask"
            | "what can i ask you"
            | "what are you good at"
            | "how do i use you"
            | "what can you do for me"
            | "what can you help with"
            | "commands"
    )
}

fn thanks(w: &[&str]) -> bool {
    const HEADS: &[&str] = &["thanks", "thank", "thx", "ty", "tysm", "cheers"];
    const TAILS: &[&str] = &[
        "you", "a", "lot", "so", "much", "man", "mate", "bro", "tumi", "again",
    ];
    HEADS.contains(&w[0]) && w[1..].iter().all(|word| TAILS.contains(word))
}

fn bye(text: &str) -> bool {
    matches!(
        text,
        "bye"
            | "goodbye"
            | "see ya"
            | "see you"
            | "cya"
            | "later"
            | "good night"
            | "night"
            | "peace"
            | "im out"
            | "i am out"
    )
}

fn compliment(text: &str) -> bool {
    matches!(
        text,
        "good bot"
            | "nice"
            | "cool"
            | "great"
            | "awesome"
            | "perfect"
            | "you rock"
            | "i love you"
            | "love you"
            | "good job"
            | "well done"
            | "nice work"
            | "goat"
            | "legend"
    ) || (text.starts_with("you are ")
        && ["smart", "great", "awesome", "good", "the best", "cool", "funny"]
            .iter()
            .any(|word| text.ends_with(word)))
}

fn sorry(text: &str) -> bool {
    matches!(text, "sorry" | "my bad" | "oops" | "my fault" | "apologies")
}

fn acknowledgement(text: &str) -> bool {
    matches!(
        text,
        "ok" | "okay"
            | "k"
            | "sure"
            | "got it"
            | "i see"
            | "right"
            | "yes"
            | "yeah"
            | "yep"
            | "yup"
            | "no"
            | "nope"
            | "hmm"
            | "interesting"
            | "fair enough"
            | "makes sense"
    )
}

/// Pick one option based on the input, so the same words always get the same
/// reply.
fn pick(options: &'static [&'static str], seed: &str) -> &'static str {
    let hash = seed
        .bytes()
        .fold(0usize, |acc, byte| acc.wrapping_mul(31).wrapping_add(byte as usize));
    options[hash % options.len()]
}

const GREETINGS: &[&str] = &[
    "hey! what are we doing today?",
    "yo. what do you need?",
    "hi! tell me what you want to do.",
    "sup. what's the plan?",
];

const HOW_ARE_YOU: &[&str] = &[
    "running fine - no feelings, just rules. what can i do for you?",
    "all good over here. what do you need?",
    "no ai, no mood swings. what are we doing?",
];

const IDENTITY: &[&str] = &[
    "i'm tumi - your terminal, in plain English. i turn what you say into shell commands.",
    "your terminal using just rules.",
];

const AI_ANSWERS: &[&str] = &[
    "nope - no ai here, just a rulebook. same words in, same command out."
];

const CAPABILITIES: &[&str] = &[
    "i can do packages, processes, disk, files, text, network, power, system, git, projects and docker. just ask.",
    "most of the boring stuff: install, find, delete, check, restart, git, builds... try me. `tumi rules` lists everything.",
];

const THANKS_REPLIES: &[&str] = &["no problem.", "anytime.", "got you."];

const BYES: &[&str] = &[
    "bye! come back when the terminal acts up.",
    "later. i'll be here.",
];

const COMPLIMENTS: &[&str] = &[
    "appreciate it.",
    "thanks - the rulebook does the heavy lifting.",
];

const SORRY_REPLIES: &[&str] = &["all good.", "no worries."];

const ACKS: &[&str] = &[
    "cool. what's next?",
    "got it. next?",
    "ok. what else?",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_up_on_the_last_command() {
        assert_eq!(follow_up("again"), Some(FollowUp::Again));
        assert_eq!(follow_up("do it again please"), Some(FollowUp::Again));
        assert_eq!(
            follow_up("do that in downloads instead"),
            Some(FollowUp::InDir("downloads".into()))
        );
        assert_eq!(
            follow_up("in ~/Downloads"),
            Some(FollowUp::InDir("~/Downloads".into()))
        );
        assert_eq!(follow_up("what did you do"), Some(FollowUp::ShowLast));
        assert_eq!(follow_up("install vlc"), None);
        assert_eq!(follow_up("find pdfs in downloads"), None);
        assert_eq!(follow_up("in the terminal"), None);
    }

    #[test]
    fn small_talk_gets_a_reply() {
        for input in [
            "hi",
            "hello there",
            "how are you",
            "who are you",
            "are you an ai",
            "what can you do",
            "thanks!",
            "bye",
            "good bot",
            "sorry",
            "ok",
        ] {
            assert!(reply(input).is_some(), "{input}");
        }
    }

    #[test]
    fn real_requests_are_not_chat() {
        for input in [
            "install vlc and gimp",
            "whats eating my ram",
            "thanks now install vlc",
            "find pdfs bigger than 5mb in downloads",
            "help me kill a process",
            "are you using my ram",
        ] {
            assert_eq!(reply(input), None, "{input}");
        }
    }

    #[test]
    fn replies_are_deterministic() {
        assert_eq!(reply("hi"), reply("hi"));
        assert_eq!(reply("who are you"), reply("who are you"));
    }
}
