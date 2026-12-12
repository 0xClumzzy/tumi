//! Tiny shared helpers: shell quoting, fuzzy distance, formatting.

/// Quote a string for safe use in a POSIX shell command.
pub fn shq(s: &str) -> String {
    if s.is_empty() {
        return "''".into();
    }
    let safe = s.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '.' | '/' | '_' | '-' | '+' | '@' | '%' | ':' | '=' | ',')
    });
    if safe {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Levenshtein edit distance. Only used as the test oracle for
/// `within_one_edit`; matching uses the cheaper one-edit check.
#[cfg(test)]
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// True when the edit distance between `a` and `b` is at most one. Much
/// cheaper than computing the full distance: only one scan is needed.
pub fn within_one_edit(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Equal => a.iter().zip(&b).filter(|(x, y)| x != y).count() <= 1,
        std::cmp::Ordering::Less => one_insertion(&b, &a),
        std::cmp::Ordering::Greater => one_insertion(&a, &b),
    }
}

/// `longer` is `shorter` with at most one extra character inserted.
fn one_insertion(longer: &[char], shorter: &[char]) -> bool {
    if longer.len() != shorter.len() + 1 {
        return false;
    }
    let (mut i, mut j) = (0, 0);
    let mut skipped = false;
    while i < longer.len() && j < shorter.len() {
        if longer[i] == shorter[j] {
            i += 1;
            j += 1;
        } else if skipped {
            return false;
        } else {
            skipped = true;
            i += 1;
        }
    }
    true
}

/// "a, b and c"
pub fn join_and(items: &[String]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        2 => format!("{} and {}", items[0], items[1]),
        _ => {
            let head = items[..items.len() - 1].join(", ");
            format!("{} and {}", head, items[items.len() - 1])
        }
    }
}

/// Human readable byte size.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Parse an English number word or digit string.
pub fn parse_number(s: &str) -> Option<u64> {
    let s = s.trim().to_ascii_lowercase();
    if let Ok(n) = s.replace(',', "").parse::<u64>() {
        return Some(n);
    }
    Some(match s.as_str() {
        "zero" | "none" => 0,
        "a" | "an" | "one" | "single" => 1,
        "two" | "couple" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "hundred" => 100,
        _ => return None,
    })
}

/// Placeholder names inside a template, e.g. `./deploy.sh {app}` -> ["app"].
/// Only identifier-like names count, so awk `'{print $1}'` is not mistaken
/// for a placeholder.
pub fn placeholders(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else {
            break;
        };
        let name = &rest[..close];
        rest = &rest[close + 1..];
        let name = name.trim_end_matches('?');
        let name = name.rsplit(':').next().unwrap_or(name);
        if is_placeholder_name(name) {
            out.push(name.to_string());
        }
    }
    out
}

/// `[A-Za-z_][A-Za-z0-9_]*`
pub fn is_placeholder_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Expand a leading `~` using the given home directory.
pub fn expand_tilde(path: &str, home: &std::path::Path) -> String {
    if path == "~" {
        home.display().to_string()
    } else if let Some(rest) = path.strip_prefix("~/") {
        home.join(rest).display().to_string()
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_when_needed() {
        assert_eq!(shq("vlc"), "vlc");
        assert_eq!(shq("my file.txt"), "'my file.txt'");
        assert_eq!(shq("it's"), "'it'\\''s'");
    }

    #[test]
    fn distance_works() {
        assert_eq!(edit_distance("install", "instal"), 1);
        assert_eq!(edit_distance("firefox", "firefx"), 1);
        assert_eq!(edit_distance("", "abc"), 3);
    }

    #[test]
    fn within_one_matches_the_full_distance() {
        for a in ["install", "firefox", "files", "", "abc"] {
            for b in ["instal", "firefx", "file", "", "abd", "install"] {
                assert_eq!(
                    within_one_edit(a, b),
                    edit_distance(a, b) <= 1,
                    "{a} vs {b}"
                );
            }
        }
    }

    #[test]
    fn numbers_parse() {
        assert_eq!(parse_number("20"), Some(20));
        assert_eq!(parse_number("five"), Some(5));
        assert_eq!(parse_number("nope"), None);
    }

    #[test]
    fn placeholders_found() {
        assert_eq!(
            placeholders("./deploy.sh {app} --env {env}"),
            ["app", "env"]
        );
        assert_eq!(placeholders("awk '{print $1}'"), Vec::<String>::new());
        assert_eq!(placeholders("{path:src} -> {path:dst}"), ["src", "dst"]);
        assert_eq!(placeholders("no braces"), Vec::<String>::new());
    }

    #[test]
    fn bytes_format() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
