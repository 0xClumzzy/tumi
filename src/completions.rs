//! Shell completion scripts, printed by `tumi completions <shell>`.
//!
//! They are plain static text so the binary stays dependency-free; install
//! them the way your shell expects, e.g.
//! `tumi completions zsh > ~/.zfunc/_tumi`.

pub const BASH: &str = r#"# bash completion for tumi
_tumi() {
    local cur prev
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    local subcommands="explain history again config rules alias words env fix completions help version"
    local flags="-n --dry-run -y --yes -f --force -j --json -q --quiet --no-color -l --lang -h --help -V --version"

    case "$prev" in
        config) COMPREPLY=($(compgen -W "--path --edit --check --import --import-shell --link" -- "$cur")); return ;;
        rules|alias|aliases|words|word|dictionary) COMPREPLY=($(compgen -W "list add remove" -- "$cur")); return ;;
        completions) COMPREPLY=($(compgen -W "bash zsh fish" -- "$cur")); return ;;
        --lang|-l) COMPREPLY=($(compgen -W "en" -- "$cur")); return ;;
    esac

    if [[ "$cur" == -* ]]; then
        COMPREPLY=($(compgen -W "$flags" -- "$cur"))
    elif [[ $COMP_CWORD -eq 1 ]]; then
        COMPREPLY=($(compgen -W "$subcommands" -- "$cur"))
    else
        COMPREPLY=($(compgen -f -- "$cur"))
    fi
}
complete -F _tumi tumi
"#;

pub const ZSH: &str = r#"#compdef tumi
_tumi() {
    local -a subcommands
    subcommands=(
        'explain:break a shell command into parts'
        'history:show or clear past requests'
        'again:repeat the last command'
        'config:show or edit the config'
        'rules:list or manage rules'
        'alias:manage aliases'
        'words:manage your dictionary'
        'env:what tumi sees about this machine'
        'fix:suggest a fix for the last failure'
        'completions:print a shell completion script'
        'help:show help'
        'version:show the version'
    )
    _arguments -C \
        '(-n --dry-run)'{-n,--dry-run}'[print the command without running it]' \
        '(-y --yes)'{-y,--yes}'[run without asking]' \
        '(-f --force)'{-f,--force}'[override safety warnings]' \
        '(-j --json)'{-j,--json}'[print the result as JSON]' \
        '(-q --quiet)'{-q,--quiet}'[only print the command]' \
        '--no-color[plain output]' \
        '(-l --lang)'{-l,--lang}'[language code]:lang:(en)' \
        '1:command:->subcommand' \
        '*::argument:->args'
    case $state in
        subcommand) _describe 'command' subcommands ;;
        args)
            case $words[1] in
                completions) _values 'shell' bash zsh fish ;;
                config) _values 'action' --path --edit --check --import --import-shell --link ;;
                rules|alias|words) _values 'action' list add remove ;;
            esac
            ;;
    esac
}
_tumi "$@"
"#;

pub const FISH: &str = r#"# fish completion for tumi
complete -c tumi -f
complete -c tumi -n '__fish_use_subcommand' -a 'explain history again config rules alias words env fix completions help version'
complete -c tumi -n '__fish_seen_subcommand_from completions' -a 'bash zsh fish'
complete -c tumi -n '__fish_seen_subcommand_from config' -a '--path --edit --check --import --import-shell --link'
complete -c tumi -n '__fish_seen_subcommand_from rules alias words' -a 'list add remove'
complete -c tumi -s n -l dry-run -d 'print the command without running it'
complete -c tumi -s y -l yes -d 'run without asking'
complete -c tumi -s f -l force -d 'override safety warnings'
complete -c tumi -s j -l json -d 'print the result as JSON'
complete -c tumi -s q -l quiet -d 'only print the command'
complete -c tumi -l no-color -d 'plain output'
complete -c tumi -s l -l lang -x -a 'en' -d 'language code'
complete -c tumi -s h -l help -d 'show help'
complete -c tumi -s V -l version -d 'show version'
"#;

/// The completion script for `shell`, if we have one.
pub fn script(shell: &str) -> Option<&'static str> {
    match shell.to_lowercase().as_str() {
        "bash" => Some(BASH),
        "zsh" => Some(ZSH),
        "fish" => Some(FISH),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_has_a_script() {
        for shell in ["bash", "zsh", "fish", "ZSH"] {
            let script = script(shell).unwrap_or_else(|| panic!("no script for {shell}"));
            assert!(script.contains("tumi"), "{shell}");
        }
        assert!(script("powershell").is_none());
    }
}
