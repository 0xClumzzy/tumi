# tumi

Your terminal, in plain English....and a lil bit of slang.

Say what you want. tumi shows the command, explains it in one line, and asks before
anything risky. No AI, no network, just yo shell. Same words in, same command out.
<img width="1109" height="200" alt="image" src="https://github.com/user-attachments/assets/b564d386-2a57-4fab-9dfb-155709bc70fc" />
EG:
```sh
$ tumi whats eating my ram
  → ps aux --sort=-%mem | awk 'NR==1 || (NR>1 && NR<=11)'
    Lists the programs using the most memory.
```

## Install

One line:

```sh
curl -fsSL https://raw.githubusercontent.com/kalshux/tumi/main/install.sh | bash
```

Or from a checkout:

```sh
cargo install --path .
```

Tab completion:

```sh
tumi completions bash > /etc/bash_completion.d/tumi   # bash
tumi completions zsh  > ~/.zfunc/_tumi                # zsh
tumi completions fish > ~/.config/fish/completions/tumi.fish  # fish
```

## Try it

```sh
tumi install vlc and gimp
tumi find pdfs bigger than 5mb in downloads
tumi yeet node_modules
tumi last 20 lines of log.txt
tumi restart the ssh service
```

Slang, typos and filler words are fine: `yo pls grab firefox rn` works.

## What it can do

Short version: most of the boring stuff.

- **packages** - install, remove, update all, search, clean
- **processes** - ram/cpu hogs, ports, kill
- **disk** - free space, big files, folder sizes, cache, trash
- **files** - find, list, move, copy, rename, zip, extract
- **text** - tail, head, grep, count, sort/uniq, diff
- **network** - online check, ip, wifi, ports, ping, dns, speed test
- **power** - shutdown/reboot (now or later), suspend, lock
- **system** - battery, specs, temps, uptime, services, logs
- **git** - status, pull, push, commit, log, stash, undo
- **projects** - tests, build, dev server, deps, lint, format (auto-detects the stack)
- **extras** - docker, cron, starter scripts (python, bash, js, rust, go)

`tumi rules` lists everything.

## Commands

```sh
tumi <request>              # work it out and run it
tumi explain <command>      # what does this command do?
tumi fix                    # suggest a fix for the last failure
tumi env                    # what tumi sees about this machine
tumi history [N]            # past requests (--clear to wipe)
tumi again                  # repeat the last one
tumi rules                  # everything it understands
tumi rules <name>           # details for one rule
tumi rules add "deploy {app}" "./deploy.sh {app}"   # your own rule
tumi alias add gs "git status"                       # your own alias
tumi completions <shell>    # bash/zsh/fish completion script
tumi config [--path|--edit]  # settings
tumi                        # interactive mode
```

Flags: `-n` dry run · `-y` skip asking · `-j` JSON · `-q` quiet · `-f` force ·
`-l <lang>` language.

Exit codes: `0` fine · `3` needs `-y` · `4` no match · `5` refused by the safety guard.

## Config

Lives at `~/.config/tumi/config`.

```toml
confirm = true     # ask before risky stuff
trash = true       # delete to trash when possible
include = ~/.zshrc # read my aliases/functions from here
rc = ~/.config/bash/aliases.sh

[alias]
ll = ls -la

[rule]
match = deploy the site
run = ./deploy.sh
risk = confirm
```

- `tumi config --import FILE` merges settings from an older config
- `tumi config --import-shell` reads your shell aliases/functions
- `tumi config --link` keeps the config inside your dotfiles
- `tumi config --check` finds broken rules, missing files, duplicates
- drop extra rules in `~/.config/tumi/rules.d/*.conf`

## Safety

Read-only commands just run. Changing ones ask. Destructive ones ask louder.
The guard refuses `/`, your home, system dirs, raw disk writes and fork bombs.
`--force` skips warnings, never refusals. Deletes go to the trash when possible.

## Dev

```sh
cargo test
cargo build --release
```
Adding your own rules? [docs/RULES.md](docs/RULES.md) has the pattern syntax.

## More

Guides: [usage](docs/GUIDE.md) · [adding rules](docs/RULES.md) · [development](docs/DEV.md)

[ROADMAP.md](ROADMAP.md) - what's next · [LICENSE](LICENSE) - MIT
*Yours Faithfully*- ***0xClumzZy***
