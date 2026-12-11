# tumi: the guide

**Your terminal, in plain English.....and a lil bit of slang.**

tumi takes what you'd say out loud, works out the shell command for it, shows you
the command with a one-line explanation, and asks before anything risky.

It is deterministic on purpose: the same words always give the same command,
nothing you type leaves your machine, and there is no model to hallucinate at
you. When it doesn't understand something it says so and shows you what it does
understand.

---

## Contents

1. [Install](#install)
2. [The basics](#the-basics)
3. [Talking like a human](#talking-like-a-human)
4. [Commands at a glance](#commands-at-a-glance)
5. [Flags and exit codes](#flags-and-exit-codes)
6. [Recipes](#recipes)
7. [Explain any command](#explain-any-command)
8. [When something fails](#when-something-fails)
9. [What tumi knows about this machine](#what-tumi-knows-about-this-machine)
10. [History, repeat, scripting](#history-repeat-scripting)
11. [Configuring tumi](#configuring-tumi)
12. [Adding your own rules and aliases](#adding-your-own-rules-and-aliases)
13. [Interactive mode](#interactive-mode)
14. [Safety](#safety)
15. [How matching works](#how-matching-works)
16. [Honest limits](#honest-limits)
17. [Troubleshooting](#troubleshooting)
18. [Cheatsheet](#cheatsheet)

---

## Install

One line:

```sh
curl -fsSL https://raw.githubusercontent.com/kalshux/tumi/main/install.sh | bash
```

From a checkout:

```sh
cargo install --path .     # or: cargo build --release && ./install.sh
```

Zero crates, Rust 1.74+, Linux.

---

## The basics

Ask for something:

```sh
$ tumi find pdfs bigger than 5mb in downloads
  → find /home/sam/Downloads -type f -iname '*.pdf' -not -path '*/.*' -size +5M 2>/dev/null | head -200
    Finds pdf files over 5.0 MB in /home/sam/Downloads.
```

You get three things: the command, what it does, and a risk marker when it
matters:

```sh
$ tumi install vlc and gimp
  → sudo apt-get install -y vlc gimp
    Installs vlc and gimp.
  ! this changes things
  Run it? [y/N]
```

- **safe** commands (reading, listing, searching) run straight away.
- **changing** commands ask first. Type `y` to run.
- **destructive** commands ask with a louder warning.

Add `-n` to only look, or `-y` to skip the question:

```sh
tumi -n delete old files in downloads   # just show me the command
tumi -y restart wifi                   # don't ask
```

`Ctrl-C` cancels. Answering anything but yes cancels too.

---

## Talking like a human

You don't need to learn "tumi grammar". Before matching, tumi:

- expands contractions: `what's` → `what is`
- maps slang: `yeet` → `delete`, `gimme` → `get`, `spin up` → `start`,
  `peep` → `show`, `hogging` → `using`, `ship it` → `push code`
- drops filler: `please`, `just`, `like`, `the`, `my`, `bro`, `ngl`, `rn`,
  `asap`, `lowkey`…
- forgives small typos: `instal vlc`, `checsum backup.tar.gz`

So all of these are the same request:

```sh
tumi whats eating my ram
tumi what's using all my memory rn
tumi yo bro why is my pc slow pls help
```

```sh
tumi yeet node_modules
tumi get rid of node_modules
tumi delete node_modules
```

Paths can be typed normally, or by their familiar folder name:

```sh
tumi find images in pictures        # → ~/Pictures
tumi biggest files in downloads     # → ~/Downloads
tumi last 20 lines of ~/notes.txt
tumi zip documents                 # → ~/Documents
```

---

## Commands at a glance

| command | what it does |
|---|---|
| `tumi <request>` | work out a command and run it |
| `tumi explain <command>` | break a shell command into its parts |
| `tumi fix` | suggest a fix for the last failure |
| `tumi env` | show what tumi sees about this machine (`doctor` works too) |
| `tumi history [N]` | past requests (`--clear` wipes them) |
| `tumi again` | repeat the last command |
| `tumi rules` | list built-in intents and your own rules |
| `tumi rules add/remove ...` | manage your own rules |
| `tumi alias add/remove ...` | manage your own aliases |
| `tumi config [--path\|--edit\|--check]` | show, edit or check settings |
| `tumi config --import FILE` | merge settings from an older config |
| `tumi config --import-shell [FILES...]` | reuse your shell aliases/functions |
| `tumi config --link [DIR]` | symlink the config into your dotfiles |
| `tumi` | interactive mode |

---

## Flags and exit codes

```
-n, --dry-run     print the command without running it
-y, --yes         run without asking
-f, --force       override safety warnings (never refusals)
-j, --json        print the result as JSON
-q, --quiet       only print the command
    --no-color    plain output
-l, --lang <code> language (en for now)
    --            stop reading flags; everything after is the request
-h, --help        help
-V, --version     version
```

Flags go before the subcommand: `tumi -n install vlc`, `tumi --json env`.

| exit code | meaning |
|---|---|
| `0` | fine |
| `1` | error |
| `2` | bad usage |
| `3` | needs confirmation (no terminal, or JSON mode): rerun with `-y` |
| `4` | request not understood |
| `5` | refused by the safety guard |
| `130` | cancelled at the prompt |

---

## Recipes

### Packages

```sh
tumi install vlc and gimp
tumi get firefox
tumi grab htop
tumi reinstall vlc
tumi install spotify with flatpak
tumi install slack with snap
tumi uninstall gimp
tumi remove vlc
tumi purge wine
tumi update everything
tumi update all packages
tumi update vlc
tumi search for vlc package
tumi find a package called htop
tumi info about vlc
tumi list installed packages
tumi clean package cache
tumi autoremove
tumi download https://example.com/tool.zip
```

The package manager is detected: apt, dnf, pacman, zypper or apk.

### Processes and ports

```sh
tumi whats eating my ram
tumi whats using my memory
tumi top memory
tumi whats eating my cpu
tumi top cpu
tumi why is my computer slow
tumi list processes
tumi show processes
tumi ps
tumi whats on port 8080
tumi who is using port 3000
tumi kill firefox
tumi close chrome
tumi quit discord
tumi restart firefox
tumi relaunch vlc
```

### Disk and space

```sh
tumi how much space
tumi free space
tumi disk usage
tumi is my disk full
tumi df
tumi whats taking up space
tumi biggest folders
tumi disk hogs
tumi where is my space going
tumi biggest files
tumi largest files in downloads
tumi how big is documents
tumi clean temp files
tumi clear cache
tumi clean cache
tumi empty trash
```

### Files and folders

```sh
tumi whats in downloads
tumi list documents
tumi show desktop
tumi tree projects
tumi find pdfs
tumi find images in pictures
tumi find videos in downloads
tumi where are my pdfs
tumi show zip files
tumi find pngs bigger than 2mb
tumi find archives bigger than 100mb in downloads
tumi find files older than 30 days
tumi old files in downloads
tumi delete files older than 60 days in downloads
tumi where is notes.txt
tumi which vlc
tumi is firefox installed
tumi do i have gimp
tumi find files named report
tumi recent files
tumi recent files in documents
tumi files changed today
tumi how many files in pictures
tumi count files
tumi info about notes.txt
tumi permissions of e
tumi who owns install.sh
tumi move notes.txt to backup
tumi copy report.pdf to documents
tumi rename notes.txt to todo.txt
tumi make a folder called projects
tumi mkdir src/new
tumi chmod +x run.sh
tumi checksum backup.tar.gz
tumi md5 file.txt
tumi compare a.txt and b.txt
```

### Text and logs

```sh
tumi last 50 lines of log.txt
tumi last 5 lines of app.log
tumi tail log.txt
tumi first 5 lines of log.txt
tumi head app.log
tumi follow app.log
tumi watch server.log
tumi search for error in app.log
tumi grep todo in notes.txt
tumi count lines in notes.txt
tumi unique lines in notes.txt
tumi remove duplicates from notes.txt
```

### Archives

```sh
tumi extract backup.tar.gz
tumi unzip files.zip
tumi decompress archive.7z
tumi zip documents
tumi compress downloads
```

The extraction command follows the extension: zip, tar, tar.gz, tar.xz,
tar.bz2, gz, xz, bz2, 7z, rar.

### Network

```sh
tumi am i online
tumi check internet
tumi whats my ip
tumi ip address
tumi local ip
tumi network
tumi wifi networks
tumi wifi status
tumi restart wifi
tumi fix wifi
tumi turn off wifi
tumi turn on wifi
tumi open ports
tumi listening ports
tumi ping github.com
tumi is github.com up
tumi lookup github.com
tumi what is the ip of example.com
tumi speed test
tumi download https://example.com/file.zip
```

### Power and session

```sh
tumi shutdown
tumi reboot
tumi restart computer
tumi shutdown in 30 minutes
tumi restart in 1 hour
tumi cancel shutdown
tumi suspend
tumi sleep
tumi lock screen
tumi logout
```

### System info

```sh
tumi battery
tumi system info
tumi specs
tumi cpu info
tumi gpu info
tumi temperature
tumi uptime
tumi what time is it
tumi date
tumi who am i
tumi how much ram do i have
tumi memory info
tumi kernel version
tumi hostname
tumi mounted drives
tumi who is logged in
tumi show path
tumi services
tumi logs
```

### Services

```sh
tumi status of the ssh service
tumi restart the ssh service
tumi start the docker service
tumi stop the bluetooth service
tumi enable the ssh service
tumi disable the docker service
tumi failed services
tumi logs for sshd
```

### Sound, screen, media

```sh
tumi volume up
tumi louder
tumi volume down
tumi mute
tumi brightness up
tumi brightness down
tumi screenshot
tumi take a screenshot
```

The screenshot tool is picked from your session and desktop (grim on
wlroots, spectacle on KDE, gnome-screenshot on GNOME, scrot/maim on X11).

### Git

```sh
tumi git status
tumi git pull
tumi pull changes
tumi git push
tumi push my code
tumi ship it
tumi git commit fix parser
tumi commit changes
tumi git log
tumi recent commits
tumi git diff
tumi what did i change
tumi git branches
tumi stash changes
tumi undo last commit
tumi git add all
tumi git init
tumi clone github.com/user/repo
```

### Projects

When you're inside a project, tumi figures out the stack and runs the right
thing:

```sh
tumi run the tests          # cargo test / npm test / pytest / go test ./... / ...
tumi run tests
tumi build                  # cargo build / npm run build / ...
tumi compile
tumi dev server             # cargo run / npm run dev / ...
tumi run the app
tumi install dependencies   # cargo fetch / npm install / pip install ...
tumi lint                   # cargo clippy / npm run lint / ruff check / ...
tumi format the code        # cargo fmt / npm run format / ...
tumi what branch am i on
```

### Docker and cron

```sh
tumi docker containers
tumi docker images
tumi docker prune
tumi docker logs mycontainer
tumi start the containers   # uses the compose file it found
tumi stop the containers
tumi list cron jobs
```

### Starter code

```sh
tumi make a python script
tumi write a bash script that backs up documents
tumi create a javascript script that fetches a url
tumi make a rust program
tumi write a go program
```

Writes a ready-to-run `script.<ext>` (python, bash, js, rust, go) and makes it
executable.

---

## Explain any command

Before running something you found on the internet, ask:

```sh
$ tumi explain tar -xzf backup.tar.gz
  tar - create or extract archives
    -x                 extract
    -z                 gzip
    -f                 archive file
    backup.tar.gz      archive file
```

It knows the common commands and flags, subcommands (`git status`,
`systemctl restart`), and shell operators (`|`, `&&`, `>`, `2>&1`…).

---

## When something fails

tumi captures the error and exit code of every command it runs. If something
breaks:

```sh
tumi fix
```

```sh
$ tumi fix
  last failure: sudo apt-get install -y vlc
  ! another package manager is still running.
  → ps aux | grep -E '[a]pt|[d]pkg'
```

It recognizes permission problems, missing commands, busy ports, full disks,
package-manager locks, git conflicts, SSH auth failures, broken archives and
out-of-memory kills. In the interactive prompt, `:fix` does the same.

---

## What tumi knows about this machine

```sh
$ tumi env
  tumi 1.0.0

  system
    distro       Arch Linux
    packages     pacman
    shell        zsh
    session      wayland (kde)

  project
    kind         Rust
    root         /home/clumzzy/Projects/tumi
    git branch   main
    compose      -

  tools
    editor       nvim
    browser      -
    trash        yes
    screenshot   grim
    audio        wpctl
    clipboard    wl-copy
```

`tumi --json env` prints the same facts as JSON. This is what makes the
project commands, the screenshot tool, `$EDITOR`/`$BROWSER` and the delete
behavior adapt to your machine.

---

## History, repeat, scripting

```sh
tumi history        # recent requests with their commands
tumi history 50     # last 50
tumi history --clear
tumi again          # rerun the last command
```

History lives in `~/.local/share/tumi/history`. Failed commands keep their
error output there too, which is what `tumi fix` reads.

For scripts, use JSON:

```sh
tumi -n --json install vlc
```

```json
{"input":"install vlc","rule":"install","command":"sudo pacman -S --noconfirm vlc","explanation":"Installs vlc.","risk":"confirm","lang":"en","confidence":1.00,"dry_run":true,"matched":true}
```

A request it doesn't know returns `"matched":false` and exit code `4`.

---

## Configuring tumi

The config lives at `~/.config/tumi/config`.

```toml
# global settings
confirm = true     # ask before risky stuff
explain = true     # show the one-line explanation
simplify = 0       # 0 full, 1/2 fewer words
trash = true       # delete to trash when possible
# color = auto
# hook = ~/.config/tumi/hooks.sh

# reuse your shell files (re-read on every run)
include = ~/.zshrc
rc = ~/.config/bash/aliases.sh
```

| key | values | meaning |
|---|---|---|
| `lang` | `en` | language |
| `confirm` | `yes`/`no` | ask before risky commands |
| `color` | `auto`/`always`/`never` | colored output |
| `explain` | `yes`/`no` | show explanations |
| `simplify` | `0`–`2` | how terse the output is |
| `trash` | `yes`/`no` | delete to trash when available |
| `hook` | path | custom fallback script |
| `include` | path | shell file(s) parsed for aliases/functions (repeatable) |
| `rc` | path | shell file(s) sourced before running (repeatable) |

There is also a `[words]` section for your own dictionary (see below).

Older settings keys are accepted too (`confirm_install`, `confirm_delete`,
`explain`, `simplify`, `trash`…), so an existing config can be merged as-is.

```sh
tumi config --path     # where is it?
tumi config --edit     # open it in $EDITOR
tumi config --check    # validate rules, placeholders, files, duplicates
tumi config --link     # keep it inside your dotfiles repo
```

`--link` moves `~/.config/tumi` into `~/Dotfiles/.config/tumi` and symlinks it
back, so your dotfiles sync keeps it up to date.

### Reusing your shell aliases and functions

```sh
tumi config --import-shell
```

This adds your rc files to `include`/`rc`. Shell aliases and functions are then
available in tumi, re-read on every run (change an alias and tumi sees it next
time). Functions are matched by their first word and get the rest of your
request as arguments:

```sh
tumi gcom fix parser        # calls your gcom function with "fix parser"
```

Built-in rules still win: `tumi rm notes.txt` deletes the file even if `rm` is
aliased.

---

## Adding your own rules and aliases

No source code needed:

```sh
tumi rules add "deploy {app}" "./deploy.sh {app}" --explain "Deploys {app}." --risk confirm
tumi rules remove "deploy {app}"
tumi rules

tumi alias add gs "git status"
tumi alias remove gs
```

- `{name}` captures words from your request and drops them into the command.
- The match has to cover the whole request (after filler words are removed).
- Captured values are shell-quoted in the command.
- `risk` is `safe`, `confirm` or `dangerous`.
- Rules and aliases are saved under `~/.config/tumi/rules.d/`.

Any `~/.config/tumi/rules.d/*.conf` file works as a rule pack:

```toml
[rule]
match = deploy {app}
run = ./deploy.sh {app}
explain = Deploys {app}.
risk = confirm

[alias]
gs = git status
```

### Teach tumi your words

Add slang, abbreviations or words from your own language:

```sh
tumi words add rizz show
tumi words add cup disk
tumi words add chai tea
tumi words                 # list them
tumi words remove cup
```

Or in the config (or a rules.d pack):

```toml
[words]
rizz = show
cup = disk
```

Your words are applied before the built-in slang, so they can override it.
Each word maps to one canonical word; `tumi config --check` flags anything odd.

For a hook (a script that prints a command for anything the rules miss), see
[docs/RULES.md](RULES.md).

---

## Interactive mode

Run `tumi` with no arguments on a terminal:

```
  tumi  your terminal, in plain English
  type a request - :help for commands, :q to quit

> whats eating my ram
  → ps aux --sort=-%mem | awk ...
    Lists the programs using the most memory.
> :history
> :fix
> :lang en
> :q
Bye!
```

Meta commands: `:help`, `:history`, `:fix`, `:clear`, `:lang <code>`, `:q`.

---

## Safety

- Read-only commands run immediately.
- Anything that changes the system asks first.
- `--force` skips warnings, never refusals.
- The guard refuses `/`, your home directory, system directories
  (`/etc`, `/usr`, `/boot`…), raw disk writes, `mkfs` and fork bombs.
- Recursive deletes get an extra warning.
- Deletes go to the trash (`trash-put` / `gio trash`) when available.
- Without a terminal, risky commands don't run: you get exit code `3` and a
  suggestion to rerun with `-y`.

---

## How matching works

1. Your request is normalized: contractions expand, slang maps to canonical
   words, filler drops.
2. Every rule pattern is tried at every starting word.
3. A pattern is a mix of literals (`install|get|grab`), typed slots
   (`{apps}`, `{path}`, `{size}`, `{duration}`…) and free captures (`{app}`).
4. Score = 4 per literal + 3 per slot − 2 per leftover word (+2 for a full
   match). The best score wins; ties go to the more specific, earlier rule.

That's why word order is flexible and extra chatter doesn't hurt.

---

## Honest limits

tumi is a matcher, not a reasoning model:

- it understands what's in its catalog (plus your rules) and nothing more
- one intent per request; no multi-step planning
- no memory between requests
- ambiguous requests pick the best guess instead of asking
- slots are heuristic: odd file names may need `--` or a clearer path
- English only for now (the language seam is ready for Setswana)
- the safety guard is pattern-based, not a sandbox; the confirmation prompt is
  the real backstop

When it can't help, it lists the closest things it knows. `tumi rules` shows
everything; custom rules and hooks are how you teach it more.

---

## Troubleshooting

**"I don't understand that one yet."**
Rephrase using words from `tumi rules`, or add your own rule:
`tumi rules add "my phrasing" "the command"`.

**A risky command won't run in a script.**
No terminal means no prompt: add `-y` (and maybe `--force` for warnings).

**No colors.**
Output isn't a terminal, `NO_COLOR` is set, or `TERM=dumb`. Try `--no-color` to
be explicit.

**My shell alias isn't found.**
`tumi config --import-shell`, then `tumi config --check`. Built-in commands
take priority over shell aliases on purpose.

**A shell function fails.**
Its file must be listed under `rc` (not just `include`), so it gets sourced
before running.

**Wrong package manager.**
It's detected from `/etc/os-release`; use `-n` to inspect the command first.

**Where is my config/history?**
`tumi config --path` and `~/.local/share/tumi/history`.

**Everything at once.**
`tumi env` and `tumi config --check` are the two diagnostic commands.

---

## Cheatsheet

```sh
# look before you leap
tumi -n <request>                    just show the command
tumi explain <command>               what does this do?

# everyday
tumi whats eating my ram             memory hogs
tumi top cpu                         cpu hogs
tumi how much space                  disk space
tumi whats taking up space           biggest folders
tumi find pdfs bigger than 5mb in downloads
tumi last 50 lines of log.txt
tumi search for error in app.log
tumi extract backup.tar.gz
tumi zip documents
tumi am i online
tumi whats my ip
tumi open ports
tumi restart wifi
tumi battery
tumi system info
tumi temperature
tumi screenshot
tumi volume up

# system
tumi install vlc and gimp
tumi update everything
tumi restart the ssh service
tumi failed services
tumi shutdown in 30 minutes
tumi suspend
tumi lock screen

# dev
tumi git status
tumi push my code
tumi run the tests
tumi build
tumi install dependencies
tumi docker containers
tumi make a python script

# manage it
tumi rules add "deploy {app}" "./deploy.sh {app}"
tumi alias add gs "git status"
tumi env
tumi fix
tumi history
tumi again
tumi config --check
```
