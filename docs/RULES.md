# Adding rules and intents

There are two ways in: from the terminal (no source code), or in the engine.

## From the terminal

```sh
tumi rules add "deploy {app}" "./deploy.sh {app}" --explain "Deploys {app}." --risk confirm
tumi rules remove "deploy {app}"
tumi rules                  # built-in catalog + your rules

tumi alias add gs "git status"
tumi alias remove gs
tumi alias                  # your aliases

tumi config --check         # spot broken placeholders, missing files, duplicates
```

- `{name}` captures words from the request and drops them into the command.
- The match has to cover the whole request (after filler words are removed).
- Captured values are shell-quoted in `run`, but kept as-is in `explain`.
- Rules and aliases added this way are saved in
  `~/.config/tumi/rules.d/cli-rules.conf` and `cli-aliases.conf`.

### Rule packs

Anything in `~/.config/tumi/rules.d/*.conf` is loaded automatically, so a pack
is just a file you can share:

```toml
[rule]
match = deploy {app}
run = ./deploy.sh {app}
explain = Deploys {app}.
risk = confirm      # safe | confirm | dangerous

[alias]
gs = git status
```

## In the engine

Built-in intents live in `src/engine/rules.rs`.

1. Write a builder:

```rust
fn build_deploy(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let app = apps(caps, "apps")?;
    done(
        format!("./deploy.sh {}", shq(app[0])),
        format!("Deploys {}.", app[0]),
    )
}
```

2. Add it to the `RULES` table (order matters: specific before generic):

```rust
rule!("deploy", Risk::Confirm, build_deploy, [
    "deploy {apps}",
    "ship {apps}",
]),
```

3. Add a test next to the other rule tests and run `cargo test`.

### Pattern syntax

| syntax | meaning |
|---|---|
| `install\|get\|grab` | alternatives for one word |
| `{apps}` | slot capturing one or more tokens |
| `{path:src}` | slot with a named capture |
| `{number?}` | optional slot |
| `{strictpath:path}` | only spans that clearly look like a path |

Built-in slots: `apps`, `path` (anything file-like), `strictpath`, `query`,
`ext`, `size`, `number`, `duration`, `host`, `url`, `service`, `port`, `lang`,
`text`. Any other name is a free-text capture, e.g. `{app}`.

### How matching works

1. The request is normalized: contractions expand, slang maps to canonical
   words, filler words are dropped.
2. Each pattern is tried starting at every token.
3. Score = 4 per matched literal + 3 per slot − 2 per leftover word (+2 when
   everything is covered). The best score wins; ties go to the earlier rule.

### What a builder gets

`MatchCtx` has the raw request and `env`: home, cwd, distro/package manager,
language, trash preference, shell, session, desktop, detected project,
git branch and compose file.

Helpers in `rules.rs`: `done()`, `shq()`, `apps()`, `path()`, `exts()`,
`size()`, `number()`, `duration()`, `url()`, `port()`, `lang()`, `service()`.

### Hooks

For logic that doesn't fit a pattern, set `hook = /path/to/script` in the config.
The script gets the request as `$1`, prints a command and exits `0` to accept it.
It only runs when no rule matched, and its command still goes through the safety
guard and confirmation.
