//! Language support.
//!
//! For now tumi speaks English only. The `Lang` type and the message table are
//! the seam where Setswana (`tn`) will be added later: new languages get a
//! variant here, their strings in `t()`, and optional keyword mappings in
//! `canonical()`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let code = code.to_ascii_lowercase();
        let code = code.split(['-', '_']).next().unwrap_or(&code);
        match code {
            "en" => Some(Lang::En),
            _ => None,
        }
    }
}

/// Short UI strings, so a future language only has to fill a table.
#[derive(Clone, Copy)]
pub enum Msg {
    RunIt,
    Cancelled,
    NoMatch,
    Bye,
    NeedYes,
    Refused,
    DryRun,
    Welcome,
    HelpHint,
}

pub fn t(_lang: Lang, msg: Msg) -> &'static str {
    match msg {
        Msg::RunIt => "Run it? [y/N]",
        Msg::Cancelled => "Cancelled.",
        Msg::NoMatch => "I don't understand that one yet.",
        Msg::Bye => "Bye!",
        Msg::NeedYes => "This one needs confirmation; rerun with -y.",
        Msg::Refused => "I won't run that.",
        Msg::DryRun => "(dry run - not executed)",
        Msg::Welcome => "tumi - talk to your terminal in plain English.",
        Msg::HelpHint => "Type :help for commands, :q to quit.",
    }
}

/// Detect the language of a request. English is the only language for now.
pub fn detect(_input: &str) -> Lang {
    Lang::En
}

/// Map a request word to an English canonical token. No non-English mappings
/// yet; Setswana words will be added here.
pub fn canonical(_token: &str) -> Option<&'static str> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_detected() {
        assert_eq!(detect("what is eating my ram"), Lang::En);
    }

    #[test]
    fn codes_roundtrip() {
        assert_eq!(Lang::from_code("en"), Some(Lang::En));
        assert_eq!(Lang::from_code("en-GB"), Some(Lang::En));
        assert_eq!(Lang::from_code("tn"), None);
    }

    #[test]
    fn messages_are_english() {
        assert_eq!(t(Lang::En, Msg::RunIt), "Run it? [y/N]");
        assert_eq!(t(Lang::En, Msg::Bye), "Bye!");
    }
}
