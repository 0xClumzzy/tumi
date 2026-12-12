//! Slot extractors: the pieces a request can fill in.
//!
//! A pattern like `find {ext} files bigger than {size} in {path}` is matched
//! against normalized tokens; each slot decides whether a span of tokens makes
//! sense and turns it into a typed value the command builder can use.

use std::path::PathBuf;

use super::normalize::NormToken;
use crate::util::{expand_tilde, parse_number};

#[derive(Clone, Debug)]
pub struct SlotCtx {
    pub home: PathBuf,
    pub cwd: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Apps,
    /// Permissive: anything that can be a file name.
    Path,
    /// Only things that clearly look like a path (used where an app name
    /// could be meant instead).
    StrictPath,
    Query,
    Ext,
    Size,
    Number,
    Duration,
    Host,
    Url,
    Service,
    Port,
    Lang,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SlotValue {
    Text(String),
    Words(Vec<String>),
    Path(String),
    Ext(Vec<String>),
    Size(u64),
    Number(u64),
    Duration(u64),
    Url(String),
    Port(u16),
    Lang(String),
}

impl SlotValue {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            SlotValue::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_words(&self) -> Option<&[String]> {
        match self {
            SlotValue::Words(w) => Some(w),
            _ => None,
        }
    }
    pub fn as_path(&self) -> Option<&str> {
        match self {
            SlotValue::Path(p) => Some(p),
            _ => None,
        }
    }
    pub fn as_exts(&self) -> Option<&[String]> {
        match self {
            SlotValue::Ext(e) => Some(e),
            _ => None,
        }
    }
    pub fn as_size(&self) -> Option<u64> {
        match self {
            SlotValue::Size(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_number(&self) -> Option<u64> {
        match self {
            SlotValue::Number(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_duration(&self) -> Option<u64> {
        match self {
            SlotValue::Duration(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_url(&self) -> Option<&str> {
        match self {
            SlotValue::Url(u) => Some(u),
            _ => None,
        }
    }
    pub fn as_port(&self) -> Option<u16> {
        match self {
            SlotValue::Port(p) => Some(*p),
            _ => None,
        }
    }
    pub fn as_lang(&self) -> Option<&str> {
        match self {
            SlotValue::Lang(l) => Some(l),
            _ => None,
        }
    }
}

impl Slot {
    pub fn extract(&self, span: &[NormToken], ctx: &SlotCtx) -> Option<SlotValue> {
        if span.is_empty() {
            return None;
        }
        // Number works on the tokens directly; the others need the joined text.
        if *self == Slot::Number {
            return span
                .iter()
                .find_map(|t| parse_number(&t.text).or_else(|| parse_number(&t.raw)))
                .map(SlotValue::Number);
        }
        let raw = span
            .iter()
            .map(|t| t.raw.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        match self {
            Slot::Apps => parse_apps(&raw).map(SlotValue::Words),
            Slot::Path => parse_any_path(&raw, ctx).map(SlotValue::Path),
            Slot::StrictPath => parse_path(&raw, ctx).map(SlotValue::Path),
            Slot::Query => clean_query(&raw).map(SlotValue::Text),
            Slot::Ext => parse_exts(&raw).map(SlotValue::Ext),
            Slot::Size => parse_size(&raw).map(SlotValue::Size),
            Slot::Number => unreachable!("handled above"),
            Slot::Duration => parse_duration(&raw).map(SlotValue::Duration),
            Slot::Host => parse_host(&raw).map(SlotValue::Text),
            Slot::Url => parse_url(&raw).map(SlotValue::Url),
            Slot::Service => parse_service(&raw).map(SlotValue::Text),
            Slot::Port => parse_port(&raw).map(SlotValue::Port),
            Slot::Lang => parse_lang(&raw).map(SlotValue::Lang),
            Slot::Text => Some(SlotValue::Text(raw)),
        }
    }
}

// ── apps ───────────────────────────────────────────────────────────────────

const APP_NOISE: &[&str] = &[
    "the",
    "a",
    "an",
    "app",
    "apps",
    "application",
    "applications",
    "package",
    "packages",
    "program",
    "programs",
    "called",
    "named",
    "my",
    "please",
    "and",
];

fn parse_apps(raw: &str) -> Option<Vec<String>> {
    let cleaned = raw.replace([',', '&', '+'], " and ");
    let mut apps = Vec::new();
    for part in cleaned.split(" and ") {
        let words: Vec<String> = part
            .split_whitespace()
            .map(|w| w.to_lowercase())
            .filter(|w| !APP_NOISE.contains(&w.as_str()))
            .collect();
        if words.is_empty() {
            continue;
        }
        // "get the last 20 lines" is not an install request.
        if words.iter().any(|w| {
            w.chars().all(|c| c.is_ascii_digit())
                || w.contains('/')
                || w.contains('.')
                || matches!(
                    w.as_str(),
                    "line"
                        | "lines"
                        | "file"
                        | "files"
                        | "folder"
                        | "process"
                        | "processes"
                        | "memory"
                        | "disk"
                        | "space"
                        | "battery"
                        | "wifi"
                )
        }) {
            continue;
        }
        let phrase = words.join(" ");
        if let Some(alias) = app_alias(&phrase) {
            apps.push(alias.to_string());
        } else {
            apps.push(phrase);
        }
    }
    let mut unique: Vec<String> = Vec::new();
    for app in apps {
        if !unique.contains(&app) {
            unique.push(app);
        }
    }
    if unique.is_empty() {
        None
    } else {
        Some(unique)
    }
}

fn app_alias(phrase: &str) -> Option<&'static str> {
    Some(match phrase {
        "vs code" | "vscode" | "visual studio code" | "code editor" => "code",
        "chrome" | "google chrome" => "google-chrome",
        "brave" => "brave-browser",
        "edge" | "microsoft edge" => "microsoft-edge",
        "node" | "node js" | "nodejs" => "nodejs",
        "python" => "python3",
        "pip" => "python3-pip",
        "vscodium" => "vscodium",
        "postgres" => "postgresql",
        "docker" => "docker.io",
        _ => return None,
    })
}

// ── paths ─────────────────────────────────────────────────────────────────

const PATH_NOISE: &[&str] = &[
    "my",
    "the",
    "a",
    "an",
    "this",
    "that",
    "folder",
    "directory",
    "dir",
    "files",
    "file",
];

fn known_dir(word: &str) -> Option<&'static str> {
    Some(match word {
        "downloads" | "download" => "Downloads",
        "documents" | "document" | "docs" => "Documents",
        "desktop" => "Desktop",
        "pictures" | "photos" | "images" | "image" => "Pictures",
        "music" | "songs" => "Music",
        "videos" | "video" | "movies" => "Videos",
        "public" => "Public",
        "templates" => "Templates",
        _ => return None,
    })
}

/// Like `parse_path`, but any leftover text is accepted as a file name, so
/// `cat notes`, `move a to b` or `chmod +x run` work without extensions.
fn parse_any_path(raw: &str, ctx: &SlotCtx) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(path) = parse_path(raw, ctx) {
        return Some(path);
    }
    Some(expand_tilde(raw, &ctx.home))
}

fn parse_path(raw: &str, ctx: &SlotCtx) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let expanded = expand_tilde(raw, &ctx.home);
    if raw.contains('/') || raw.starts_with('~') || raw.starts_with('.') {
        return Some(expanded);
    }

    if raw.contains('_') {
        return Some(expanded);
    }

    let words: Vec<String> = raw.split_whitespace().map(|w| w.to_lowercase()).collect();
    let meaningful: Vec<&String> = words
        .iter()
        .filter(|w| !PATH_NOISE.contains(&w.as_str()))
        .collect();

    // Common project folders, even when they do not exist yet.
    const DEV_DIRS: &[&str] = &[
        "node_modules",
        "target",
        "build",
        "dist",
        "venv",
        ".venv",
        "__pycache__",
        ".git",
        "out",
        "tmp",
    ];
    if meaningful.len() == 1 && DEV_DIRS.contains(&meaningful[0].as_str()) {
        return Some(expanded);
    }

    // "my downloads folder" -> ~/Downloads
    if meaningful.len() == 1 {
        if let Some(dir) = known_dir(meaningful[0]) {
            return Some(ctx.home.join(dir).display().to_string());
        }
        if meaningful[0] == "home" {
            return Some(ctx.home.display().to_string());
        }
        if matches!(meaningful[0].as_str(), "tmp" | "temp") {
            return Some("/tmp".into());
        }
    }

    // Something that looks like a file: has an extension or an inner dot.
    let last = words.last().map(|s| s.as_str()).unwrap_or("");
    if last.contains('.') && last != "." && last != ".." {
        return Some(expanded);
    }
    if is_known_ext(last) {
        return Some(expanded);
    }

    // Something that exists right now.
    if ctx.cwd.join(raw).exists() || ctx.home.join(raw).exists() {
        return Some(expanded);
    }

    None
}

// ── extensions ────────────────────────────────────────────────────────────

const EXT_GROUPS: &[(&str, &[&str])] = &[
    (
        "images",
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic"],
    ),
    (
        "image",
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic"],
    ),
    (
        "photos",
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic"],
    ),
    (
        "photo",
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic"],
    ),
    (
        "pics",
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic"],
    ),
    (
        "pictures",
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic"],
    ),
    ("videos", &["mp4", "mkv", "avi", "mov", "webm"]),
    ("video", &["mp4", "mkv", "avi", "mov", "webm"]),
    ("movies", &["mp4", "mkv", "avi", "mov", "webm"]),
    ("music", &["mp3", "flac", "wav", "ogg", "m4a"]),
    ("audio", &["mp3", "flac", "wav", "ogg", "m4a"]),
    ("songs", &["mp3", "flac", "wav", "ogg", "m4a"]),
    (
        "archives",
        &["zip", "tar", "gz", "tgz", "xz", "bz2", "7z", "rar"],
    ),
    (
        "archive",
        &["zip", "tar", "gz", "tgz", "xz", "bz2", "7z", "rar"],
    ),
    ("docs", &["pdf", "doc", "docx", "odt", "txt", "md"]),
    ("documents", &["pdf", "doc", "docx", "odt", "txt", "md"]),
    ("logs", &["log"]),
    (
        "code",
        &["rs", "py", "js", "ts", "sh", "c", "cpp", "go", "java"],
    ),
];

const KNOWN_EXTS: &[&str] = &[
    "pdf", "txt", "md", "log", "csv", "json", "xml", "yaml", "yml", "toml", "ini", "conf", "sh",
    "bash", "py", "rs", "js", "ts", "jsx", "tsx", "c", "cpp", "h", "hpp", "go", "java", "kt", "rb",
    "php", "sql", "db", "html", "css", "scss", "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg",
    "ico", "heic", "mp3", "flac", "wav", "ogg", "m4a", "mp4", "mkv", "avi", "mov", "webm", "zip",
    "tar", "gz", "tgz", "xz", "bz2", "7z", "rar", "deb", "rpm", "iso", "img", "exe", "msi", "apk",
    "doc", "docx", "odt", "xls", "xlsx", "ppt", "pptx", "epub",
];

fn is_known_ext(token: &str) -> bool {
    let token = token.trim_start_matches('.').to_lowercase();
    KNOWN_EXTS.contains(&token.as_str())
}

fn parse_exts(raw: &str) -> Option<Vec<String>> {
    let mut exts: Vec<String> = Vec::new();
    for token in raw.split_whitespace() {
        let mut tok = token.to_lowercase();
        tok = tok.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        let tok = tok.trim_start_matches('.');
        if tok.is_empty() {
            continue;
        }
        if let Some((_, group)) = EXT_GROUPS.iter().find(|(name, _)| *name == tok) {
            exts.extend(group.iter().map(|e| (*e).to_string()));
            continue;
        }
        if KNOWN_EXTS.contains(&tok) {
            exts.push(tok.to_string());
            continue;
        }
        if let Some(singular) = tok.strip_suffix('s') {
            if KNOWN_EXTS.contains(&singular) {
                exts.push(singular.to_string());
                continue;
            }
            if let Some((_, group)) = EXT_GROUPS.iter().find(|(name, _)| *name == singular) {
                exts.extend(group.iter().map(|e| (*e).to_string()));
            }
        }
    }
    exts.sort();
    exts.dedup();
    if exts.is_empty() {
        None
    } else {
        Some(exts)
    }
}

// ── numbers, sizes, durations ──────────────────────────────────────────────

fn unit_bytes(unit: &str) -> Option<u64> {
    Some(match unit {
        "b" | "byte" | "bytes" => 1,
        "k" | "kb" | "kib" | "kilobyte" | "kilobytes" => 1024,
        "m" | "mb" | "mib" | "megabyte" | "megabytes" => 1024 * 1024,
        "g" | "gb" | "gib" | "gigabyte" | "gigabytes" => 1024 * 1024 * 1024,
        "t" | "tb" | "tib" | "terabyte" | "terabytes" => 1024 * 1024 * 1024 * 1024,
        _ => return None,
    })
}

fn parse_size(raw: &str) -> Option<u64> {
    let words: Vec<String> = raw.split_whitespace().map(|w| w.to_lowercase()).collect();
    for (i, word) in words.iter().enumerate() {
        // combined form: 5mb, 500k
        let split = word.find(|c: char| !c.is_ascii_digit());
        if let Some(pos) = split {
            if pos > 0 {
                if let (Some(n), Some(unit)) =
                    (parse_number(&word[..pos]), unit_bytes(&word[pos..]))
                {
                    return Some(n * unit);
                }
            }
        }
        if let Some(n) = parse_number(word) {
            if let Some(unit) = words.get(i + 1).and_then(|u| unit_bytes(u)) {
                return Some(n * unit);
            }
            return Some(n * 1024 * 1024);
        }
    }
    None
}

fn parse_duration(raw: &str) -> Option<u64> {
    let lower = raw.to_lowercase();
    if lower.contains("half an hour") || lower.contains("half hour") {
        return Some(30);
    }
    let words: Vec<String> = lower.split_whitespace().map(|w| w.to_string()).collect();
    for (i, word) in words.iter().enumerate() {
        // 30m, 2h, 1d
        let split = word.find(|c: char| !c.is_ascii_digit());
        if let Some(pos) = split {
            if pos > 0 {
                let n = parse_number(&word[..pos])?;
                let minutes = match &word[pos..] {
                    "s" | "sec" | "secs" | "seconds" => 1,
                    "m" | "min" | "mins" | "minutes" => n,
                    "h" | "hr" | "hrs" | "hours" => n * 60,
                    "d" | "days" => n * 1440,
                    "w" | "weeks" => n * 10080,
                    _ => continue,
                };
                return Some(minutes.max(1));
            }
        }
        if let Some(n) = parse_number(word).or(if matches!(word.as_str(), "a" | "an") {
            Some(1)
        } else {
            None
        }) {
            let unit = words.get(i + 1).map(|s| s.as_str()).unwrap_or("min");
            let minutes = match unit {
                "s" | "sec" | "secs" | "second" | "seconds" => 1,
                "m" | "min" | "mins" | "minute" | "minutes" => n,
                "h" | "hr" | "hrs" | "hour" | "hours" => n * 60,
                "d" | "day" | "days" => n * 1440,
                "w" | "week" | "weeks" => n * 10080,
                _ => n,
            };
            return Some(minutes.max(1));
        }
    }
    None
}

// ── hosts, urls, services, ports, languages ────────────────────────────────

fn parse_host(raw: &str) -> Option<String> {
    let first = raw.split_whitespace().next()?;
    let host = first
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/');
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

fn parse_url(raw: &str) -> Option<String> {
    let first = raw.split_whitespace().next()?;
    if first.starts_with("http://") || first.starts_with("https://") {
        return Some(first.to_string());
    }
    if first.starts_with("www.") {
        return Some(format!("https://{first}"));
    }
    // Check the TLD of the host part, so "github.com/user/repo" works too.
    let host = first.split('/').next().unwrap_or(first);
    if host.contains('.') {
        let tld = host.rsplit('.').next().unwrap_or("");
        const TLDS: &[&str] = &[
            "com", "org", "net", "io", "dev", "rs", "co", "edu", "gov", "ai", "app", "xyz", "info",
            "me", "sh", "gg", "so", "uk", "de", "fr", "es", "in", "bw", "za",
        ];
        if TLDS.contains(&tld) {
            return Some(format!("https://{first}"));
        }
    }
    None
}

fn parse_service(raw: &str) -> Option<String> {
    let words: Vec<String> = raw
        .split_whitespace()
        .map(|w| w.to_lowercase())
        .filter(|w| !matches!(w.as_str(), "the" | "service" | "daemon" | "my"))
        .collect();
    if words.is_empty() {
        return None;
    }
    let joined = words.join(" ");
    Some(
        match joined.as_str() {
            "wifi" | "wi fi" | "network" | "networking" => "NetworkManager",
            "bluetooth" => "bluetooth",
            "sound" | "audio" => "pipewire",
            "printer" | "printing" => "cups",
            "ssh" => "sshd",
            "cron" => "cron",
            "docker" => "docker",
            _ => return Some(words.join("-")),
        }
        .to_string(),
    )
}

fn parse_port(raw: &str) -> Option<u16> {
    raw.split_whitespace()
        .find_map(|w| {
            w.trim_matches(|c: char| !c.is_ascii_digit())
                .parse::<u16>()
                .ok()
        })
        .filter(|p| *p > 0)
}

fn parse_lang(raw: &str) -> Option<String> {
    let first = raw.split_whitespace().next()?.to_lowercase();
    Some(
        match first.as_str() {
            "python" | "py" => "python",
            "bash" | "sh" | "shell" | "zsh" => "bash",
            "js" | "javascript" | "node" => "javascript",
            "rust" | "rs" => "rust",
            "go" | "golang" => "go",
            _ => return None,
        }
        .to_string(),
    )
}

fn clean_query(raw: &str) -> Option<String> {
    let mut words: Vec<&str> = raw.split_whitespace().collect();
    const LEAD: &[&str] = &["for", "the", "a", "about", "of", "named", "called"];
    const TAIL: &[&str] = &["file", "files", "please"];
    while words
        .first()
        .map(|w| LEAD.contains(&w.to_lowercase().as_str()))
        .unwrap_or(false)
    {
        words.remove(0);
    }
    while words
        .last()
        .map(|w| TAIL.contains(&w.to_lowercase().as_str()))
        .unwrap_or(false)
    {
        words.pop();
    }
    if words.is_empty() {
        None
    } else {
        Some(words.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> SlotCtx {
        SlotCtx {
            home: PathBuf::from("/home/sam"),
            cwd: PathBuf::from("/work"),
        }
    }

    fn toks(text: &str) -> Vec<NormToken> {
        text.split_whitespace()
            .map(|w| NormToken {
                text: w.to_lowercase(),
                raw: w.to_string(),
            })
            .collect()
    }

    #[test]
    fn known_folders_become_home_paths() {
        assert_eq!(
            Slot::Path
                .extract(&toks("downloads"), &ctx())
                .unwrap()
                .as_path(),
            Some("/home/sam/Downloads")
        );
        assert_eq!(
            Slot::Path
                .extract(&toks("my documents folder"), &ctx())
                .unwrap()
                .as_path(),
            Some("/home/sam/Documents")
        );
    }

    #[test]
    fn dotted_names_are_paths() {
        assert_eq!(
            Slot::Path
                .extract(&toks("notes.txt"), &ctx())
                .unwrap()
                .as_path(),
            Some("notes.txt")
        );
        assert_eq!(
            Slot::Path
                .extract(&toks("~/backup.tar.gz"), &ctx())
                .unwrap()
                .as_path(),
            Some("/home/sam/backup.tar.gz")
        );
    }

    #[test]
    fn strict_paths_reject_plain_words() {
        assert!(Slot::StrictPath.extract(&toks("firefox"), &ctx()).is_none());
        assert_eq!(
            Slot::Path
                .extract(&toks("firefox"), &ctx())
                .unwrap()
                .as_path(),
            Some("firefox")
        );
    }

    #[test]
    fn extensions_group_and_singularize() {
        assert_eq!(
            Slot::Ext
                .extract(&toks("pdfs"), &ctx())
                .unwrap()
                .as_exts()
                .unwrap(),
            ["pdf"]
        );
        let images = Slot::Ext.extract(&toks("images"), &ctx()).unwrap();
        assert!(images.as_exts().unwrap().contains(&"png".to_string()));
        assert!(Slot::Ext.extract(&toks("banana"), &ctx()).is_none());
    }

    #[test]
    fn sizes_parse() {
        assert_eq!(
            Slot::Size.extract(&toks("5mb"), &ctx()).unwrap().as_size(),
            Some(5 * 1024 * 1024)
        );
        assert_eq!(
            Slot::Size
                .extract(&toks("500 kb"), &ctx())
                .unwrap()
                .as_size(),
            Some(500 * 1024)
        );
        assert_eq!(
            Slot::Size
                .extract(&toks("2 gigabytes"), &ctx())
                .unwrap()
                .as_size(),
            Some(2 * 1024 * 1024 * 1024)
        );
    }

    #[test]
    fn durations_parse() {
        assert_eq!(
            Slot::Duration
                .extract(&toks("30 minutes"), &ctx())
                .unwrap()
                .as_duration(),
            Some(30)
        );
        assert_eq!(
            Slot::Duration
                .extract(&toks("2 hours"), &ctx())
                .unwrap()
                .as_duration(),
            Some(120)
        );
        assert_eq!(
            Slot::Duration
                .extract(&toks("half an hour"), &ctx())
                .unwrap()
                .as_duration(),
            Some(30)
        );
        assert_eq!(
            Slot::Duration
                .extract(&toks("1d"), &ctx())
                .unwrap()
                .as_duration(),
            Some(1440)
        );
    }

    #[test]
    fn apps_split_and_alias() {
        let apps = Slot::Apps.extract(&toks("vlc and gimp"), &ctx()).unwrap();
        assert_eq!(apps.as_words().unwrap(), ["vlc", "gimp"]);
        let apps = Slot::Apps.extract(&toks("vs code"), &ctx()).unwrap();
        assert_eq!(apps.as_words().unwrap(), ["code"]);
    }

    #[test]
    fn app_slot_rejects_non_apps() {
        assert!(Slot::Apps
            .extract(&toks("the last 20 lines"), &ctx())
            .is_none());
        assert!(Slot::Apps.extract(&toks("notes.txt"), &ctx()).is_none());
    }

    #[test]
    fn urls_and_ports() {
        assert_eq!(
            Slot::Url
                .extract(&toks("example.com"), &ctx())
                .unwrap()
                .as_url(),
            Some("https://example.com")
        );
        assert_eq!(
            Slot::Port.extract(&toks("8080"), &ctx()).unwrap().as_port(),
            Some(8080)
        );
    }

    #[test]
    fn languages_map() {
        assert_eq!(
            Slot::Lang
                .extract(&toks("python"), &ctx())
                .unwrap()
                .as_lang(),
            Some("python")
        );
        assert_eq!(
            Slot::Lang.extract(&toks("JS"), &ctx()).unwrap().as_lang(),
            Some("javascript")
        );
        assert!(Slot::Lang.extract(&toks("cobol"), &ctx()).is_none());
    }
}
