# tumi roadmap

What works, what's next, and how the hard parts could be solved.
No promises, no dates - just a wishlist, easiest wins first.

Legend: `[x]` done · `[~]` partly possible today · `[ ]` planned

## Natural-language limits, and how to beat them

### [ ] It only understands words in its catalog
Every intent comes from rules + slang. New phrasings fail.

**Fix:** bigger synonym packs, shareable rule packs (`rules.d/*.conf`), and an
optional local-LLM fallback through the existing `hook` setting. Semantic
embeddings would help but need a model, so keep it opt-in.

### [ ] No conversation memory
`do that in downloads instead` doesn't work.

**Fix:** keep the last few matches in the REPL and let requests refer to them
(`again`, `that`, `the second one`). Session state only, nothing global.

### [ ] One intent per request, no planning
`free up 10GB` can't pick its own steps.

**Fix:** a small chain planner for common compound requests (`find ... && delete`,
`install ... and start ...`), always previewed first. Real goal planning needs a model.

### [ ] Ambiguity is guessed, not discussed
`show firefox` picks one meaning or fails.

**Fix:** in interactive mode, show the top two matches and ask which one. Scripts keep
the current "best score wins".

### [ ] Slot parsing is heuristic
`move a to b` loses `a` (a filler word) and odd names get rejected.

**Fix:** a smarter tokenizer that keeps quoted words, globs and ranges; more slots
(`{range}`, `{glob}`, `{env}`); an explicit `--quote` escape hatch.

### [x] No output awareness
It can't react to a command's result.

**Done:** stderr and the exit code are captured into history, and `tumi fix` reads the
last failure, explains it and suggests a corrected command (sudo, missing package,
busy port, full disk, git/lock/network errors...).
**Next:** `--retry` for a couple of safe retries.

### [~] Shallow environment awareness
**Done:** home, cwd, distro, shell files, plus project detection
(Rust/Node/Python/Go/Ruby/Java/PHP/CMake/Make), session/desktop detection (screenshots,
clipboard, audio), git branch, compose file, `$BROWSER`/`$EDITOR`, and `tumi env` to
see all of it.
**Next:** live service/process state and remembering earlier requests in a session.

### [ ] English only
**Next:** Setswana (`tn`), then a plain language-file format so anyone can add one.

### [~] Custom rules are literal phrases
**Done:** `{name}` captures in config rules (`match = deploy {app}`), rule packs in
`rules.d/*.conf`, `tumi rules add/remove` and `tumi alias add/remove` from the terminal.
**Next:** optional conditions (`when_git = true`, `if_command = docker`).

### [ ] Safety is pattern-based, not a sandbox
The guard knows the common catastrophes, not every one.

**Fix:** confirmations stay the backstop; add an audit log, a `--sandbox` mode
(bubblewrap/firejail when installed) and per-rule risk overrides.

### Hard limits
Deterministic matching will never understand everything a model can. That's the
trade-off: fast, offline, predictable, private. The `hook` setting is the door for
adding a model when you want one.

## Nice to have

- [ ] shell completions (bash, zsh, fish)
- [ ] `tumi learn`: "no, i meant X" saves a rule for next time
- [ ] plugin protocol: `tumi-*` executables on `PATH`
- [ ] `tumi rules <name>` shows slots and examples for one rule
- [ ] clipboard, notification and media helpers
- [ ] stable `--json` schema
- [ ] benchmark corpus for match accuracy
- [ ] man page, `.deb`, AUR package
- [ ] fish shell support
- [ ] optional Ollama bridge (off by default)
