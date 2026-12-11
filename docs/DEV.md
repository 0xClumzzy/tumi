# tumi developer guide

Everything you need to hack on tumi: the mental model, the architecture, the
matching engine, every module, and recipes for extending each part.

If you just want to use tumi, read [GUIDE.md](GUIDE.md). If you want to add
rules from the shell, read [RULES.md](RULES.md).

---

## Contents

1. [Quick start](#quick-start)
2. [Mental model](#mental-model)
3. [Repo layout](#repo-layout)
4. [Request lifecycle](#request-lifecycle)
5. [The matching engine](#the-matching-engine)
6. [The rule catalog](#the-rule-catalog)
7. [Environment awareness](#environment-awareness)
8. [Safety](#safety)
9. [Execution, history and `tumi fix`](#execution-history-and-tumi-fix)
10. [Configuration and extensibility](#configuration-and-extensibility)
11. [Shell aliases and functions](#shell-aliases-and-functions)
12. [UI layer](#ui-layer)
13. [CLI and modes](#cli-and-modes)
14. [Extension cookbook](#extension-cookbook)
15. [Testing](#testing)
16. [Debugging](#debugging)
17. [Code conventions](#code-conventions)
18. [Docs and release](#docs-and-release)
19. [Sharp edges](#sharp-edges)
20. [Where to go next](#where-to-go-next)

---

## Quick start

```sh
cargo build            # debug binary: target/debug/tumi
cargo test             # unit + end-to-end tests
cargo run -- -n install vlc
cargo run -- env
```

There are **no external crates**. Everything is `std`. Keep it that way unless
there is a very good reason (the roadmap calls this out).

Toolchain: Rust 1.74+ (`Cargo.toml` has `rust-version = "1.74"`).

---

## Mental model

tumi is a **deterministic natural-language-to-command matcher**, not a model.

1. Your sentence is normalized into lowercase canonical tokens.
2. A catalog of patterns is matched against those tokens.
3. The best-scoring match is turned into a shell command by a builder.
4. The command is inspected for risk, shown, confirmed and executed.

Same input → same output, offline, in a few milliseconds. When something is
ambiguous, tumi picks the best-scoring interpretation; when nothing matches, it
suggests the closest patterns it knows.

This is the trade-off to keep in mind for every feature: we get speed, privacy
and predictability, and we give up open-ended understanding. Extensibility
(rules, words, hooks) is how we buy some of that back.

---

## Repo layout

```
tumi/
├── Cargo.toml
├── src/
│   ├── main.rs          entry point, subcommand dispatch, config commands
│   ├── cli.rs           argument parsing into Mode/Options
│   ├── app.rs           orchestration: request -> plan -> confirm -> run
│   ├── repl.rs          interactive prompt
│   ├── engine/
│   │   ├── mod.rs       Env, RuleDef, Captures, matching + scoring
│   │   ├── normalize.rs contractions, slang, filler -> canonical tokens
│   │   ├── slots.rs     typed slot extractors
│   │   ├── rules.rs     the built-in rule catalog + builders
│   │   └── explain.rs   `tumi explain`
│   ├── safety.rs        Risk levels + destructive-command guard
│   ├── exec.rs          runs commands through the shell, captures stderr
│   ├── fixer.rs         `tumi fix`: error text -> suggested command
│   ├── history.rs       timestamped history with failures
│   ├── config.rs        config parsing, rule packs, terminal-managed rules
│   ├── shellcfg.rs      aliases/functions from the user's shell files
│   ├── sysinfo.rs       machine facts: distro, session, project, tools...
│   ├── i18n.rs          language seam (English today)
│   ├── ui.rs            colors, previews, prompts
│   └── util.rs          quoting, edit distance, placeholders, formatting
├── docs/
│   ├── GUIDE.md         user guide
│   ├── RULES.md         adding rules
│   └── DEV.md           this file
├── tests/cli.rs         end-to-end tests against the real binary
├── install.sh
├── ROADMAP.md
└── README.md
```

---

## Request lifecycle

For `tumi -n "last 20 lines of log.txt"`:

```
main.rs
  cli::parse(args)                      -> Options { mode: Request([...]), dry_run: true }
  run(opts)
    app::App::new(&opts)
      config::Config::load()            main config + rules.d/*
      engine::Env::detect()             home, cwd, distro, shell, session, project, git...
      shellcfg::load(include, home)      aliases/functions from your shell files
      history::History::load()
    app.handle(request)
      i18n::detect(request)             (English for now)
      explain_request(request)?          "what does X do" shortcut
      custom_match(request)              config rules (with {captures}) + aliases
      engine::resolve(request, &env)      built-in rules
        normalize::normalize(...)
        for each rule/pattern: match + score + build
      shell_match(request)               your aliases/functions
      hook_match(request)                config hook script
      no_match -> suggestions, exit 4
      safety::guard(command, home)       refuse/warn
      ui.preview(...)                    command + explanation + risk
      if dry_run: history.record("dry") -> exit 0
      confirm unless safe/--yes
      exec::run(...)                     shell -c, stderr captured
      history.record("ok"|"fail", stderr)
```

The entry point for everything is `App::handle`; the REPL and the CLI share it.

---

## The matching engine

All in `src/engine/`.

### Normalization (`normalize.rs`)

Input is split into whitespace words, then each word is:

1. cleaned (surrounding quotes removed, trailing punctuation stripped),
2. expanded if it is a contraction (`what's` → `what is`, `gimme` → `give me`…),
3. mapped through your `[words]` dictionary,
4. mapped through the built-in slang table (`yeet` → `delete`),
5. dropped if it is filler (`please`, `the`, `bro`, `rn`…).

Finally multi-word phrases are merged (`spin up` → `start`, `get rid of` →
`delete`).

The result is a `Vec<NormToken>`:

```rust
pub struct NormToken {
    pub text: String, // canonical, lowercase, used for matching
    pub raw: String,  // original spelling, used when building commands
}
```

`raw` matters: if you type `My Notes.txt`, the path keeps its case. Paths are
never lowercased for the generated command.

Gotcha: alternatives in patterns (`install|get`) bypass pattern normalization,
so don't put filler words in alternatives.

### Patterns

A pattern is a whitespace-separated mix of:

| syntax | meaning |
|---|---|
| `install` | literal |
| `install\|get\|grab` | alternatives |
| `{apps}` | slot, captures 1+ tokens |
| `{path:src}` | slot with a capture name |
| `{number?}` | optional slot |

`parse_pattern` turns a pattern into:

```rust
enum PatElem {
    Lit(Vec<String>),
    Slot { slot: Slot, name: String, optional: bool },
}
```

Unknown slot names become `Slot::Text` with that name, which is what makes
`{app}`, `{msg}` or `{name}` work in user-defined rules.

Literal matching is forgiving: exact, then plural (`file` vs `files`), then
Levenshtein distance ≤ 1 when both words are at least 5 characters.

### Slots and values (`slots.rs`)

`Slot::extract(span, &SlotCtx) -> Option<SlotValue>` decides whether a span
makes sense and returns a typed value.

```rust
pub enum Slot {
    Apps, Path, StrictPath, Query, Ext, Size, Number, Duration,
    Host, Url, Service, Port, Lang, Text,
}

pub enum SlotValue {
    Text(String), Words(Vec<String>), Path(String), Ext(Vec<String>),
    Size(u64), Number(u64), Duration(u64), Url(String), Port(u16), Lang(String),
}
```

Builders use the `as_*` helpers (`as_words`, `as_path`, `as_size`…).

Highlights:

- **Apps** splits on `and`, `,`, `&`, `+`, strips noise words, applies app
  aliases (`vs code` → `code`), rejects path-like/numeric spans and known
  non-app words, then dedupes. It never fails on a plausible app list.
- **Path** is permissive: `~` expansion, known folders (`downloads` →
  `~/Downloads`), dotted names, existing files, `_`-names, project folders
  (`node_modules`…), and anything else as a last resort. **StrictPath** only
  accepts spans that clearly look like a path; it is used where an app name
  could be meant instead (delete, open, list).
- **Ext** accepts a single known extension (`pdf`), plurals (`pdfs`) and groups
  (`images` → jpg/jpeg/png/…).
- **Size** parses `5mb`, `500 kb`, `2 gigabytes`.
- **Duration** parses `30 minutes`, `2 hours`, `half an hour`, `1d` into
  minutes.
- **Url** accepts `http(s)://…`, `www.…`, and domains with a known TLD.

`SlotCtx` carries `home` and `cwd` for path decisions.

### Matching and scoring (`mod.rs`)

`resolve(request, env)`:

1. Normalize the request.
2. For every rule and pattern, try to match starting at every token index.
3. `match_at` is a recursive backtracker: literals must match the next token;
   a slot tries span lengths (shortest first, except a trailing slot which tries
   longest first) and recurses.
4. Score a successful match:

```
score = 4 * matched_literals + 3 * filled_slots - 2 * leftover_tokens
if consumed == all_tokens { score += 2 }
```

5. Ignore scores below 4.
6. Run the rule's builder. If it returns `None`, keep looking.
7. Keep the highest score; ties go to more literals, then to the earlier rule.

That is why word order is flexible, extra chatter costs a little, and
`start-anywhere` matching lets `push code` match inside `git push my code`
(while `git push` scores lower).

### Builders

```rust
pub struct Built {
    pub command: String,
    pub explanation: String,
    pub risk: Option<Risk>, // override the rule's risk
}
```

A builder gets `&MatchCtx` (raw request + `&Env`) and `&Captures`, and returns
`Option<Built>`. Return `None` when the captured data doesn't actually make
sense (the engine then tries other rules).

`Captures::get(name)` gives the `SlotValue`. Duplicate slot names in one
pattern get suffixes (`path`, `path2`) unless you name them (`{path:src}`).

---

## The rule catalog

`src/engine/rules.rs` is one big static table:

```rust
rule!("install", Risk::Confirm, build_install, [
    "install {apps}",
    "get {apps}",
]),
```

Read it top to bottom: rules are tried in order, so specific phrasings come
first. Grouped by territory with comments (packages, processes, disk, find,
open, archives, project, network, power, system, services, media, git, docker,
codegen).

Builders live below the table, in the same order as the sections. Helpers:

```rust
done(cmd, explanation)        // Some(Built { ..., risk: None })
text/apps/path/exts/size/...  // pull a capture out of Captures
shq(s)                       // shell-quote anything that came from the user
pkg_list(apps)               // quote a list of package names
```

---

## Environment awareness

`engine::Env` is detected once per invocation and handed to every builder:

```rust
pub struct Env {
    pub home: PathBuf,
    pub cwd: PathBuf,
    pub distro: PackageManager,
    pub lang: Lang,
    pub trash: bool,
    pub shell: String,
    pub session: Session,          // Wayland | X11 | Tty
    pub desktop: String,           // "kde", "gnome", "sway"...
    pub project: Option<Project>,  // kind + root, walked up from cwd
    pub git_branch: Option<String>,
    pub compose: Option<PathBuf>,
    pub words: Vec<(String, String)>,
}
```

Facts come from `sysinfo.rs`: `/etc/os-release`, `$SHELL`, `$WAYLAND_DISPLAY` /
`$DISPLAY`, `$XDG_CURRENT_DESKTOP`, project marker files walked upward, `.git/HEAD`
read directly (no subprocess), compose files, and `command -v` lookups.

`tumi env` prints all of it; `tumi --json env` prints it as JSON.

Use it in builders instead of hardcoding:

```rust
let tool = crate::sysinfo::screenshot_tool(ctx.env.session, &ctx.env.desktop);
```

---

## Safety

`safety.rs` has two layers:

```rust
pub enum Risk { Safe, Confirm, Dangerous }
pub enum Guard { Ok, Warn(String), Refuse(String) }
```

- Each rule declares a `Risk`. `Safe` runs immediately, the others ask.
- `guard(command, home)` inspects the final command text and refuses
  catastrophic ones (`rm`/`mv`/trash on `/`, home, system dirs, `mkfs`, raw disk
  writes, fork bombs) and warns about recursive deletes or top-level dirs.
- `--force` suppresses warnings, never refusals.
- Without a terminal, risky commands exit `3` and ask for `-y`.

Any new rule that deletes, installs, restarts or moves things should be at
least `Risk::Confirm`.

---

## Execution, history and `tumi fix`

`exec::run(command, rc_files, home) -> Outcome`:

- starts `$SHELL -c <script>` (bash/zsh/sh),
- sources the configured `rc` files first (so shell functions exist),
- inherits stdin/stdout (interactive and long-running commands still work),
- pipes and echoes stderr while collecting it,
- returns `Outcome { code, stderr }`.

`history.rs` stores `timestamp \t status \t request \t command \t error` in
`~/.local/share/tumi/history` (`ok`, `fail` or `dry`). Failures keep their
stderr tail.

`fixer::analyze(command, error, env)` pattern-matches the error text and returns
`Fix { why, command }` for common problems (sudo, missing package, busy port,
full disk, package locks, git conflicts, SSH auth, broken archives, OOM…).
`tumi fix` finds the last failed entry and offers the command for confirmation.

---

## Configuration and extensibility

`config.rs` parses an INI-ish file at `~/.config/tumi/config`:

```toml
confirm = true
include = ~/.zshrc
rc = ~/.config/bash/aliases.sh

[alias]
ll = ls -la

[words]
rizz = show

[rule]
match = deploy {app}
run = ./deploy.sh {app}
explain = Deploys {app}.
risk = confirm
```

- Unknown `key=value` lines are ignored, so older settings keys still parse.
- Repeated `include`/`rc` keys accumulate.
- `rules.d/*.conf` files are merged after the main config (rules, aliases and
  words). This is the drop-in pack mechanism.
- Rules added with `tumi rules add` go to `rules.d/cli-rules.conf`; aliases to
  `cli-aliases.conf`; words to `cli-words.conf`.
- `Config::check()` powers `tumi config --check` (placeholder mismatches,
  missing files, duplicates, multi-word dictionary entries).

Custom rules are matched by `engine::match_custom`: the pattern must cover the
whole request, captures become `(name, text)` pairs, and `fill_template` drops
them into `run` (shell-quoted) and `explain` (raw).

---

## Shell aliases and functions

`shellcfg.rs` reads the files listed under `include` on every run:

- `alias name='value'` (single and double quotes, escapes, multiple per line)
- function definitions, multi-line or one-line
- `source` lines, followed up to depth 3, with `$VAR` / `${VAR:-default}`
  expansion from simple assignments seen earlier in the file

First alias definition wins (so an `if command -v eza` branch beats its
fallback); the last function definition wins. Matching uses the literal first
word. Built-in rules are tried before shell aliases, and anything from a shell
file is always `Risk::Confirm`. `rc` files are sourced by `exec::run`.

---

## UI layer

`ui.rs` is intentionally small:

```rust
ui.preview(command, explanation, risk)
ui.confirm(lang) -> Option<bool>   // None when stdin is not a terminal
ui.error / warn / info / dim
ui.paint(Style::Bold, "text")      // no-op when colors are off
```

Colors turn off when stdout isn't a terminal, `NO_COLOR` is set, `TERM=dumb`,
or `--no-color` is passed.

---

## CLI and modes

`cli.rs` turns argv into:

```rust
pub struct Options { mode, dry_run, yes, force, json, quiet, no_color, lang }
```

`Mode` is one of `Request`, `Explain`, `History`, `Config(ConfigAction)`,
`Rules(RulesAction)`, `Aliases(AliasAction)`, `Words(WordsAction)`, `Env`, `Fix`,
`Again`, `Help`, `Version`.

The first positional word decides the subcommand; flags before it are global.
`explain` takes everything after it verbatim (so its own flags survive).

`main.rs::run` dispatches. Add a new mode in three places: the enum + parser in
`cli.rs`, the match arm in `main.rs`, and the help text.

Exit codes: `0` ok, `1` error, `2` usage, `3` needs confirmation, `4` no match,
`5` refused, `130` cancelled.

---

## Extension cookbook

### Add a new intent (built-in rule)

1. Write a builder in `src/engine/rules.rs` near its section:

```rust
fn build_deploy(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    let first = apps.first()?;
    done(
        format!("./deploy.sh {}", shq(first)),
        format!("Deploys {first}."),
    )
}
```

2. Add it to `RULES` (specific before generic):

```rust
rule!("deploy", Risk::Confirm, build_deploy, [
    "deploy {apps}",
    "ship {apps} to production",
]),
```

3. Add a test in the `rules.rs` test module:

```rust
#[test]
fn deploys_apps() {
    let command = cmd("deploy vlc");
    assert!(command.contains("./deploy.sh vlc"), "{command}");
}
```

4. `cargo test` and try it: `cargo run -- -n deploy vlc`.

### Add a new slot

1. Add a variant to `Slot` and (if needed) `SlotValue` in `slots.rs`.
2. Add the extract arm in `Slot::extract`.
3. Write a `parse_*` function returning `Option<SlotValue>`.
4. Add the keyword to `parse_pattern` in `engine/mod.rs` (`"myslot" => Slot::MySlot`).
5. Use it in a pattern: `"do {myslot}"`.
6. Add unit tests for the parser next to the others.

### Add a package manager

1. Add a variant to `PackageManager` in `sysinfo.rs`.
2. Detect it in `detect()` (os-release id, then binary fallback).
3. Fill in `name`, `install`, `remove`, `update_all`, `search`, `info`,
   `list_installed`, `clean`.
4. Add it to the README/GUIDE lists if it's user-visible.

### Teach it new slang

In `normalize.rs`:

- one word → `SLANG`
- several words → `PHRASES`
- noise → `FILLER`
- a contraction → `CONTRACTIONS`

Always add a case to the normalize tests.

### Add words without touching code

`tumi words add sus check` (or `[words]` in the config / a rules.d pack).

### Add a language

1. Add a variant to `Lang` in `i18n.rs` (+ `code`, `name`, `from_code`).
2. Translate the `t()` messages for it.
3. Add hint words in `detect()` if it shares a script with another language.
4. Add a `WORD_TABLE` and map words in `canonical()` if it needs keyword
   translation.
5. Add a `--lang <code>` test and a detection test.

### Add an explainer command

Add a `cmd(...)` or `cmd_sub(...)` entry to `COMMANDS` in `engine/explain.rs`:

```rust
cmd("htop", "interactive process viewer", &[("-u", "only one user")], &[]),
```

Long flags are keyed with dashes (`--no-pager`), short ones as `-x`.

### Add a `tumi fix` pattern

In `fixer.rs::analyze`, put the most specific checks first (e.g. SSH auth
before generic "permission denied") and return:

```rust
Some(Fix { why: "plain reason.".into(), command: "next command".into() })
```

Add a test with realistic error text.

### Add a config key

1. Field on `Config` + its default.
2. Parse it in `parse()` (global section or a new section).
3. Emit it in `to_text()` so imports/round-trips keep it.
4. Validate it in `check()` if it can be wrong.
5. Document it in the README/GUIDE config table.
6. Add a parse + round-trip test.

### Add a CLI subcommand

1. Variant in `Mode` (and an action enum if it has sub-actions).
2. Parse it in `cli.rs::parse` before treating the word as a request.
3. Dispatch it in `main.rs::run`.
4. Add help lines.
5. Add a parser test and an end-to-end test in `tests/cli.rs`.

---

## Testing

Two layers:

**Unit tests** live at the bottom of each module (`#[cfg(test)] mod tests`).
They cover normalization, slots, matching, safety, config, shell parsing,
history, exec, the fixer and app helpers.

**End-to-end tests** (`tests/cli.rs`) run the real binary in a throwaway
sandbox: `HOME`, `XDG_CONFIG_HOME` and `XDG_DATA_HOME` point to a temp folder,
`NO_COLOR=1` and `TERM=dumb` are set, and the sandbox is deleted afterwards.
`Sandbox::run` executes in the sandbox root, `run_in` in a subfolder (used for
project detection), `write_config` / `write` plant files, and `path` builds
paths inside it.

Guidelines:

- Never touch the real home folder in a test.
- Never run a destructive command for real; assert on `-n` output.
- Prefer asserting on a stable fragment (`cargo test`, `*.pdf`, `-size +5M`)
  over the whole command line.
- When you add a rule, add at least one end-to-end example too.
- Broken pipe, quoting and UTF-8 are the usual suspects when a test is flaky.

Run one test while iterating:

```sh
cargo test engine::rules::tests::find
cargo test --test cli custom_rules
```

---

## Debugging

```sh
tumi -n "<request>"          # show the command without running it
tumi -n --json "<request>"   # rule name, command, risk, confidence
tumi rules                   # what is in the catalog
tumi env                     # what tumi thinks about this machine
tumi config --check          # broken rules/files
RUST_BACKTRACE=1 cargo run -- ...
cargo test -- --nocapture
```

If a request picks the wrong rule, remember the scoring formula and add a more
specific pattern (more literals) instead of making a generic one greedier.
Temporary `eprintln!` in `resolve` works fine; remove it before committing.

---

## Code conventions

- **std only.** No crates. No `unsafe`.
- Unix/Linux assumptions are fine (paths, `/proc`, `os-release`).
- Quote everything that came from the user with `shq` before it enters a command.
- Builders return `Option<Built>` and never panic on missing captures.
- Explanations: short, sentence case, end with a period, describe the effect
  ("Moves X to the trash."), not the mechanism.
- Risk honestly: deletes/installs/moves/restarts are at least `Confirm`.
- Rules: specific before generic; a new pattern is cheaper than a new rule.
- Match against normalized tokens, build from `raw`.
- Comments explain *why*, not *what*.
- `cargo fmt` and `cargo clippy --all-targets` should be clean.

---

## Docs and release

Docs live in `docs/`:

- `GUIDE.md` - the user guide (every example is verified against the binary)
- `RULES.md` - adding rules from the shell or the engine
- `DEV.md` - this file

When you add a user-visible feature, update `README.md` (one line), `GUIDE.md`
(usage), and `ROADMAP.md` if it closes an item.

Release:

```sh
# bump the version in Cargo.toml
cargo fmt
cargo clippy --all-targets
cargo test
cargo build --release
./install.sh
```

---

## Sharp edges

- Pattern **alternatives bypass filler normalization**: don't write
  `install|the install`; write `install`.
- A **trailing slot is greedy**: `{path}` at the end swallows everything. Name
  slots (`{path:src}`) when a pattern has two.
- **Filler words can be data**: `move a to b` loses `a`. Use clearer names or
  the permissive path slot's existing-file check.
- **Path vs app ambiguity** is solved by `StrictPath` in delete/open/list and by
  `Apps` rejecting path-like spans elsewhere. Keep that invariant when adding
  rules.
- **Start-anywhere matching** means a bare one-word pattern can match inside a
  longer request; the leftover penalty and the score-4 threshold are what stop
  nonsense. Check `tumi -n` when adding one-word patterns.
- **Rule order breaks ties**, not only scores.
- Shell-config aliases are **always Confirm**, and built-in rules win over them.
- The **first** alias definition wins in a file; the **last** function
  definition wins.
- `simplify > 0` hides the explanation; `trash = no` forces `rm`.
- The `hook` only runs when nothing else matched, and its output always asks.
- Don't add network calls to the matcher. Only the generated command touches the
  network.

---

## Where to go next

- [GUIDE.md](GUIDE.md) - what users see
- [RULES.md](RULES.md) - adding rules
- [ROADMAP.md](../ROADMAP.md) - the wishlist, with the hard problems written down
- `src/engine/rules.rs` - the best place to learn by example
