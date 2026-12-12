//! The matching engine.
//!
//! A request is normalized into tokens, then every rule pattern is tried
//! against them. Patterns are sequences of literal alternatives and typed
//! slots, e.g. `install|get|grab {apps}`. The best-scoring match wins, and its
//! builder turns the captured slots into a shell command.

pub mod explain;
pub mod normalize;
pub mod rules;
pub mod slots;

use std::path::PathBuf;
use std::sync::OnceLock;

use crate::i18n::Lang;
use crate::safety::Risk;
use crate::sysinfo::PackageManager;

use normalize::NormToken;
use slots::{Slot, SlotCtx, SlotValue};

/// Everything about the machine a builder might need.
#[derive(Clone, Debug)]
pub struct Env {
    pub home: PathBuf,
    pub cwd: PathBuf,
    pub distro: PackageManager,
    pub lang: Lang,
    /// Use the trash for deletes when the config allows it.
    pub trash: bool,
    pub shell: String,
    pub session: crate::sysinfo::Session,
    pub desktop: String,
    pub project: Option<crate::sysinfo::Project>,
    pub git_branch: Option<String>,
    pub compose: Option<PathBuf>,
    /// Your own dictionary words.
    pub words: Vec<(String, String)>,
}

impl Env {
    pub fn detect() -> Env {
        let home = crate::sysinfo::home_dir();
        let cwd = crate::sysinfo::cwd();
        Env {
            home,
            cwd: cwd.clone(),
            distro: PackageManager::detect(),
            lang: Lang::En,
            trash: true,
            shell: crate::sysinfo::shell_name(),
            session: crate::sysinfo::session(),
            desktop: crate::sysinfo::desktop(),
            project: crate::sysinfo::detect_project(&cwd),
            git_branch: crate::sysinfo::git_branch(&cwd),
            compose: crate::sysinfo::detect_compose(&cwd),
            words: Vec::new(),
        }
    }

    pub fn slot_ctx(&self) -> SlotCtx {
        SlotCtx {
            home: self.home.clone(),
            cwd: self.cwd.clone(),
        }
    }

    #[cfg(test)]
    pub fn fake() -> Env {
        Env {
            home: PathBuf::from("/home/sam"),
            cwd: PathBuf::from("/work"),
            distro: PackageManager::Apt,
            lang: Lang::En,
            trash: true,
            shell: "bash".into(),
            session: crate::sysinfo::Session::X11,
            desktop: "gnome".into(),
            project: None,
            git_branch: None,
            compose: None,
            words: Vec::new(),
        }
    }
}

/// Context handed to a rule's builder.
pub struct MatchCtx<'a> {
    pub raw: &'a str,
    pub env: &'a Env,
}

/// What a builder produces.
pub struct Built {
    pub command: String,
    pub explanation: String,
    /// Optional risk override; otherwise the rule's risk is used.
    pub risk: Option<Risk>,
}

/// One thing tumi knows how to do.
pub struct RuleDef {
    pub name: &'static str,
    /// Alternative phrasings. Literals can be `a|b|c`; `{slot}` captures one,
    /// `{slot?}` is optional, `{slot:name}` names the capture.
    pub patterns: &'static [&'static str],
    pub risk: Risk,
    pub build: fn(&MatchCtx, &Captures) -> Option<Built>,
}

pub struct Capture {
    pub name: String,
    pub value: SlotValue,
}

#[derive(Default)]
pub struct Captures {
    pub entries: Vec<Capture>,
}

impl Captures {
    pub fn get(&self, name: &str) -> Option<&SlotValue> {
        self.entries
            .iter()
            .find(|c| c.name == name)
            .map(|c| &c.value)
    }
}

/// A resolved request.
pub struct Match {
    pub rule: &'static str,
    pub command: String,
    pub explanation: String,
    pub risk: Risk,
    pub confidence: f32,
}

enum PatElem {
    Lit(Vec<String>),
    Slot {
        slot: Slot,
        name: String,
        optional: bool,
    },
}

fn parse_pattern(pattern: &str) -> Vec<PatElem> {
    let mut elems = Vec::new();
    let words: Vec<String> = pattern
        .split_whitespace()
        .flat_map(normalize::normalize_pattern_word)
        .collect();
    for word in &words {
        if let Some(inner) = word.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
            let optional = inner.ends_with('?');
            let inner = inner.trim_end_matches('?');
            let (slot_name, capture_name) = match inner.split_once(':') {
                Some((slot, name)) => (slot, Some(name.to_string())),
                None => (inner, None),
            };
            let slot = match slot_name {
                "apps" => Slot::Apps,
                "path" => Slot::Path,
                "strictpath" => Slot::StrictPath,
                "query" => Slot::Query,
                "ext" => Slot::Ext,
                "size" => Slot::Size,
                "number" => Slot::Number,
                "duration" => Slot::Duration,
                "host" => Slot::Host,
                "url" => Slot::Url,
                "service" => Slot::Service,
                "port" => Slot::Port,
                "lang" => Slot::Lang,
                "text" => Slot::Text,
                // Anything else is a user-defined capture, e.g. `{app}`.
                _ => Slot::Text,
            };
            let name = capture_name.unwrap_or_else(|| slot_name.to_string());
            elems.push(PatElem::Slot {
                slot,
                name,
                optional,
            });
        } else {
            elems.push(PatElem::Lit(
                word.split('|').map(|s| s.to_string()).collect(),
            ));
        }
    }
    elems
}

/// The built-in catalog, parsed once per process. The patterns never change,
/// so the allocation-heavy parsing is done on first use and reused after.
fn parsed_catalog() -> &'static [Vec<&'static [PatElem]>] {
    static PARSED: OnceLock<Vec<Vec<&'static [PatElem]>>> = OnceLock::new();
    PARSED.get_or_init(|| {
        rules::RULES
            .iter()
            .map(|rule| {
                rule.patterns
                    .iter()
                    .map(|pattern| {
                        let elems: &'static [PatElem] =
                            Box::leak(parse_pattern(pattern).into_boxed_slice());
                        elems
                    })
                    .collect()
            })
            .collect()
    })
}

fn lit_matches(token: &str, lit: &str) -> bool {
    if token == lit {
        return true;
    }
    if lit.len() >= 3 && token.len() >= 3 {
        // Plural tolerance, without building "lit + s" strings.
        if token.strip_suffix('s') == Some(lit) || lit.strip_suffix('s') == Some(token) {
            return true;
        }
    }
    if lit.len() >= 5 && token.len() >= 5 && lit.len().abs_diff(token.len()) <= 1 {
        return crate::util::within_one_edit(token, lit);
    }
    false
}

struct MatchStats {
    literals: usize,
    slots: usize,
}

fn match_at(
    elems: &[PatElem],
    toks: &[NormToken],
    ei: usize,
    ti: usize,
    slot_ctx: &SlotCtx,
    caps: &mut Vec<Capture>,
    stats: &mut MatchStats,
) -> Option<usize> {
    if ei == elems.len() {
        return Some(ti);
    }
    match &elems[ei] {
        PatElem::Lit(alts) => {
            let tok = toks.get(ti)?;
            if alts.iter().any(|lit| lit_matches(&tok.text, lit)) {
                stats.literals += 1;
                if let Some(end) = match_at(elems, toks, ei + 1, ti + 1, slot_ctx, caps, stats) {
                    return Some(end);
                }
                stats.literals -= 1;
            }
            None
        }
        PatElem::Slot {
            slot,
            name,
            optional,
        } => {
            let remaining = toks.len() - ti;
            let is_last = ei + 1 == elems.len();
            // The last slot prefers the longest span; earlier slots prefer the
            // shortest. Walk the range in that order without building a Vec.
            let mut k = if is_last { remaining } else { 1 };
            while k >= 1 && k <= remaining {
                let span = &toks[ti..ti + k];
                if let Some(value) = slot.extract(span, slot_ctx) {
                    let capture_name = unique_name(caps, name);
                    caps.push(Capture {
                        name: capture_name,
                        value,
                    });
                    stats.slots += 1;
                    if let Some(end) = match_at(elems, toks, ei + 1, ti + k, slot_ctx, caps, stats)
                    {
                        return Some(end);
                    }
                    stats.slots -= 1;
                    caps.pop();
                }
                if is_last {
                    k -= 1;
                } else {
                    k += 1;
                }
            }
            if *optional {
                return match_at(elems, toks, ei + 1, ti, slot_ctx, caps, stats);
            }
            None
        }
    }
}

fn unique_name(caps: &[Capture], name: &str) -> String {
    if !caps.iter().any(|c| c.name == name) {
        return name.to_string();
    }
    let mut i = 2;
    loop {
        let candidate = format!("{name}{i}");
        if !caps.iter().any(|c| c.name == candidate) {
            return candidate;
        }
        i += 1;
    }
}

/// Run the request through the rule catalog and return the best command.
pub fn resolve(request: &str, env: &Env) -> Option<Match> {
    let lang = env.lang;
    let tokens = normalize::normalize(request, lang, &env.words);
    if tokens.is_empty() {
        return None;
    }
    let slot_ctx = env.slot_ctx();
    let ctx = MatchCtx { raw: request, env };

    let mut best: Option<(i32, usize, Match)> = None;

    for (rule, patterns) in rules::RULES.iter().zip(parsed_catalog()) {
        for elems in patterns {
            // A pattern may sit anywhere in the sentence ("git push code"
            // contains "push code"), so try every starting token.
            for start in 0..tokens.len() {
                let mut caps = Vec::new();
                let mut stats = MatchStats {
                    literals: 0,
                    slots: 0,
                };
                let Some(end) =
                    match_at(elems, &tokens, 0, start, &slot_ctx, &mut caps, &mut stats)
                else {
                    continue;
                };
                let consumed = end - start;
                let leftover = tokens.len().saturating_sub(consumed);
                let mut score =
                    stats.literals as i32 * 4 + stats.slots as i32 * 3 - leftover as i32 * 2;
                if consumed == tokens.len() {
                    score += 2;
                }
                if score < 4 {
                    continue;
                }
                let better = match &best {
                    Some((best_score, best_lits, _)) => {
                        score > *best_score || (score == *best_score && stats.literals > *best_lits)
                    }
                    None => true,
                };
                // Building can do real work (formatting, PATH lookups), so
                // only build when this match could actually win.
                if !better {
                    continue;
                }
                let captures = Captures { entries: caps };
                let Some(built) = (rule.build)(&ctx, &captures) else {
                    continue;
                };
                let m = Match {
                    rule: rule.name,
                    command: built.command,
                    explanation: built.explanation,
                    risk: built.risk.unwrap_or(rule.risk),
                    confidence: consumed as f32 / tokens.len() as f32,
                };
                best = Some((score, stats.literals, m));
            }
        }
    }

    best.map(|(_, _, m)| m)
}

/// Match a user-defined rule pattern (which may contain `{name}` captures)
/// against a request. The pattern must cover the whole request. Returns the
/// captured values as (name, text) pairs.
pub fn match_custom(pattern: &str, request: &str, env: &Env) -> Option<Vec<(String, String)>> {
    let tokens = normalize::normalize(request, env.lang, &env.words);
    if tokens.is_empty() {
        return None;
    }
    let elems = parse_pattern(pattern);
    let slot_ctx = env.slot_ctx();
    let mut caps = Vec::new();
    let mut stats = MatchStats {
        literals: 0,
        slots: 0,
    };
    let end = match_at(&elems, &tokens, 0, 0, &slot_ctx, &mut caps, &mut stats)?;
    if end != tokens.len() {
        return None;
    }
    Some(
        caps.into_iter()
            .map(|capture| {
                let text = match capture.value {
                    SlotValue::Words(words) => words.join(" "),
                    SlotValue::Text(text) => text,
                    SlotValue::Path(path) => path,
                    SlotValue::Ext(exts) => exts.join(" "),
                    SlotValue::Size(n) | SlotValue::Number(n) | SlotValue::Duration(n) => {
                        n.to_string()
                    }
                    SlotValue::Url(url) => url,
                    SlotValue::Port(port) => port.to_string(),
                    SlotValue::Lang(lang) => lang,
                };
                (capture.name, text)
            })
            .collect(),
    )
}

/// Closest supported phrasings, for when nothing matched.
pub fn suggest(request: &str, env: &Env, limit: usize) -> Vec<String> {
    let tokens = normalize::normalize(request, env.lang, &env.words);
    let wanted: Vec<&str> = tokens.iter().map(|t| t.text.as_str()).collect();
    let mut scored: Vec<(usize, String)> = Vec::new();
    for patterns in parsed_catalog() {
        for elems in patterns {
            let words: Vec<&str> = elems
                .iter()
                .filter_map(|e| match e {
                    PatElem::Lit(alts) => alts.first().map(|s| s.as_str()),
                    PatElem::Slot { .. } => None,
                })
                .collect();
            let hits = words.iter().filter(|w| wanted.contains(w)).count();
            if hits == 0 {
                continue;
            }
            let readable = elems
                .iter()
                .map(|e| match e {
                    PatElem::Lit(alts) => alts.first().cloned().unwrap_or_default(),
                    PatElem::Slot { name, .. } => format!("<{name}>"),
                })
                .collect::<Vec<_>>()
                .join(" ");
            scored.push((hits * 10 + words.len(), readable));
        }
    }
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    scored.dedup_by(|a, b| a.1 == b.1);
    scored.into_iter().take(limit).map(|(_, s)| s).collect()
}

/// Rule catalog for `tumi rules`.
pub fn catalog() -> Vec<(&'static str, &'static str, Risk)> {
    rules::RULES
        .iter()
        .map(|r| (r.name, r.patterns.first().copied().unwrap_or(""), r.risk))
        .collect()
}

/// Look one rule up by name: exact match first, then a loose contains match,
/// so `tumi rules install` finds `install` and `install_flatpak`.
pub fn find_rule(name: &str) -> Option<&'static RuleDef> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    rules::RULES
        .iter()
        .find(|rule| rule.name == wanted)
        .or_else(|| rules::RULES.iter().find(|rule| rule.name.contains(&wanted)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env::fake()
    }

    #[test]
    fn resolves_install() {
        let m = resolve("install vlc and gimp", &env()).expect("match");
        assert_eq!(m.rule, "install");
        assert!(m.command.contains("apt-get install"));
        assert!(m.command.contains("vlc"));
    }

    #[test]
    fn resolves_with_slang() {
        let m = resolve("yo pls grab firefox", &env()).expect("match");
        assert_eq!(m.rule, "install");
        assert!(m.command.contains("firefox"));
    }

    #[test]
    fn resolves_memory_hogs() {
        let m = resolve("what's eating my ram", &env()).expect("match");
        assert_eq!(m.rule, "mem_hogs");
        assert!(m.command.contains("ps aux"));
    }

    #[test]
    fn no_match_for_gibberish() {
        assert!(resolve("flibbertigibbet", &env()).is_none());
    }

    #[test]
    fn suggestions_are_relevant() {
        let s = suggest("install stuff", &env(), 3);
        assert!(!s.is_empty());
    }

    #[test]
    fn pattern_parsing_handles_alternatives_and_names() {
        let elems = parse_pattern("install|get {apps} in {path:where}");
        assert_eq!(elems.len(), 4);
        match &elems[0] {
            PatElem::Lit(alts) => {
                assert_eq!(alts, &["install".to_string(), "get".to_string()])
            }
            _ => panic!("expected literal"),
        }
    }

    #[test]
    fn fuzzy_literals_are_tolerant() {
        assert!(lit_matches("instal", "install"));
        assert!(lit_matches("files", "file"));
        assert!(!lit_matches("top", "stop"));
    }
}
