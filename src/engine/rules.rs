//! The built-in rule catalog.
//!
//! Each rule has alternative patterns and a builder that turns captured slots
//! into a shell command plus a one-line explanation. Rules are tried in order,
//! so specific phrasings come before generic ones.

use super::{Built, Captures, MatchCtx, RuleDef};
use crate::safety::Risk;
use crate::sysinfo::{has_command, trash_available, trash_command, ProjectKind};
use crate::util::{join_and, shq};

macro_rules! rule {
    ($name:literal, $risk:expr, $build:ident, [$($pat:literal),+ $(,)?]) => {
        RuleDef { name: $name, patterns: &[$($pat),+], risk: $risk, build: $build }
    };
}

pub static RULES: &[RuleDef] = &[
    // ── packages ───────────────────────────────────────────────────────────
    rule!(
        "install_flatpak",
        Risk::Confirm,
        build_install_flatpak,
        ["install {apps} with flatpak", "flatpak install {apps}",]
    ),
    rule!(
        "install_snap",
        Risk::Confirm,
        build_install_snap,
        ["install {apps} with snap", "snap install {apps}",]
    ),
    rule!(
        "download_url",
        Risk::Confirm,
        build_download_url,
        ["download {url}", "wget {url}", "curl {url}",]
    ),
    rule!(
        "install",
        Risk::Confirm,
        build_install,
        [
            "install {apps}",
            "reinstall {apps}",
            "setup {apps}",
            "grab {apps}",
            "get {apps}",
            "fetch {apps}",
            "add {apps}",
        ]
    ),
    rule!(
        "delete_path",
        Risk::Confirm,
        build_delete_path,
        [
            "delete {strictpath:path}",
            "remove {strictpath:path}",
            "erase {strictpath:path}",
            "trash {strictpath:path}",
            "rm {strictpath:path}",
            "shred {strictpath:path}",
            "delete file {strictpath:path}",
            "remove file {strictpath:path}",
            "trash file {strictpath:path}",
        ]
    ),
    rule!(
        "remove_app",
        Risk::Confirm,
        build_remove_app,
        [
            "remove {apps}",
            "uninstall {apps}",
            "purge {apps}",
            "delete {apps}",
        ]
    ),
    rule!(
        "update_all",
        Risk::Confirm,
        build_update_all,
        [
            "update everything",
            "update all",
            "update all packages",
            "upgrade everything",
            "upgrade all",
            "update system",
            "patch everything",
            "patch system",
            "update packages",
            "upgrade packages",
            "refresh packages",
            "update all software",
        ]
    ),
    rule!(
        "update_pkg",
        Risk::Confirm,
        build_update_pkg,
        ["update {apps}", "upgrade {apps}",]
    ),
    rule!(
        "search_pkg",
        Risk::Safe,
        build_search_pkg,
        [
            "search for {query} package",
            "search package {query}",
            "find a package called {query}",
            "is there a package called {query}",
            "search packages for {query}",
            "do i have a package called {query}",
            "is {query} in the repos",
        ]
    ),
    rule!(
        "pkg_info",
        Risk::Safe,
        build_pkg_info,
        [
            "info about {apps}",
            "package info {apps}",
            "what is {apps} package",
            "tell me about {apps}",
        ]
    ),
    rule!(
        "list_pkgs",
        Risk::Safe,
        build_list_pkgs,
        [
            "list installed packages",
            "installed packages",
            "what packages are installed",
            "show installed packages",
            "what is installed",
            "list packages",
            "show packages",
        ]
    ),
    rule!(
        "clean_pkgs",
        Risk::Confirm,
        build_clean_pkgs,
        [
            "clean package cache",
            "clean packages",
            "remove old packages",
            "autoremove",
            "clean up packages",
            "clean old packages",
            "remove leftover packages",
        ]
    ),
    // ── processes ──────────────────────────────────────────────────────────
    rule!(
        "mem_hogs",
        Risk::Safe,
        build_mem_hogs,
        [
            "what is using memory",
            "what is using ram",
            "memory usage",
            "ram usage",
            "top memory",
            "memory hogs",
            "show memory hogs",
            "biggest memory users",
            "why is computer slow",
            "what is slowing down computer",
            "computer is slow",
            "why is everything slow",
            "everything is slow",
            "what is using all memory",
            "memory is full",
            "out of memory",
        ]
    ),
    rule!(
        "cpu_hogs",
        Risk::Safe,
        build_cpu_hogs,
        [
            "what is using cpu",
            "cpu usage",
            "top cpu",
            "cpu hogs",
            "show cpu hogs",
            "biggest cpu users",
            "why is cpu hot",
            "what is using all cpu",
            "computer is hot",
            "fan is loud",
            "why is fan loud",
            "cpu is at 100",
        ]
    ),
    rule!(
        "list_procs",
        Risk::Safe,
        build_list_procs,
        [
            "list processes",
            "show processes",
            "running processes",
            "what is running",
            "ps",
            "proc",
            "processes",
            "tasks",
            "top",
            "htop",
            "monitor",
        ]
    ),
    rule!(
        "port_user",
        Risk::Safe,
        build_port_user,
        [
            "what is on port {port}",
            "who is using port {port}",
            "using port {port}",
            "check port {port}",
            "what is listening on port {port}",
            "what is using port {port}",
            "who is on port {port}",
            "is port {port} open",
            "is anything on port {port}",
            "what is running on port {port}",
        ]
    ),
    rule!(
        "kill_app",
        Risk::Confirm,
        build_kill_app,
        [
            "kill {apps}",
            "close {apps}",
            "quit {apps}",
            "end {apps}",
            "stop {apps}",
            "kill process {apps}",
            "kill {apps} process",
            "terminate {apps}",
            "force kill {apps}",
            "force close {apps}",
        ]
    ),
    rule!(
        "restart_app",
        Risk::Confirm,
        build_restart_app,
        ["restart {apps}", "relaunch {apps}",]
    ),
    rule!(
        "app_running",
        Risk::Safe,
        build_app_running,
        [
            "is {apps} running",
            "is {apps} open",
            "check if {apps} is running",
        ]
    ),
    // ── disk ───────────────────────────────────────────────────────────────
    rule!(
        "disk_free",
        Risk::Safe,
        build_disk_free,
        [
            "disk space",
            "free space",
            "how much space",
            "how much space is left",
            "disk usage",
            "is disk full",
            "storage left",
            "space left",
            "df",
            "disk",
            "storage",
            "how full is disk",
            "how much disk space",
            "do i have space",
            "check disk space",
        ]
    ),
    rule!(
        "big_dirs",
        Risk::Safe,
        build_big_dirs,
        [
            "what is using space",
            "what is using disk space",
            "biggest folders",
            "disk hogs",
            "where is space going",
            "what is taking up space",
            "what is using much space",
            "where did space go",
            "what is using all disk",
        ]
    ),
    rule!(
        "dir_size",
        Risk::Safe,
        build_dir_size,
        [
            "how big is {path}",
            "size of {path}",
            "folder size {path}",
            "how much space does {path} take",
            "what is the size of {path}",
        ]
    ),
    rule!(
        "big_files",
        Risk::Safe,
        build_big_files,
        [
            "biggest files",
            "largest files",
            "big files",
            "large files",
            "find big files",
            "find large files",
            "big files in {path}",
            "largest files in {path}",
            "biggest files in {path}",
            "show big files",
            "show biggest files",
            "show big files in {path}",
            "show biggest files in {path}",
            "what files are big",
            "find biggest files",
            "find biggest files in {path}",
            "what are the biggest files",
            "what are the largest files",
        ]
    ),
    rule!(
        "clean_temp",
        Risk::Confirm,
        build_clean_temp,
        [
            "clean temp files",
            "clean temp",
            "clear cache",
            "clean cache",
            "clean junk",
            "clean space",
            "clean disk",
            "clean disk space",
            "clear temp",
            "clear junk",
            "remove junk",
            "clean cache files",
        ]
    ),
    rule!(
        "empty_trash",
        Risk::Confirm,
        build_empty_trash,
        [
            "empty trash",
            "empty bin",
            "empty the trash",
            "clear trash",
            "clear the trash",
            "take out the trash",
            "empty trash can",
        ]
    ),
    // ── finding files ─────────────────────────────────────────────────────
    rule!(
        "find_big_ext",
        Risk::Safe,
        build_find_big_ext,
        [
            "find {ext} bigger than {size}",
            "find {ext} bigger than {size} in {path}",
            "find {ext} files bigger than {size}",
            "find {ext} files bigger than {size} in {path}",
            "find {ext} larger than {size}",
            "find {ext} larger than {size} in {path}",
            "find big {ext} files",
            "find big {ext} files in {path}",
        ]
    ),
    rule!(
        "find_ext",
        Risk::Safe,
        build_find_ext,
        [
            "find {ext}",
            "find {ext} files",
            "find {ext} in {path}",
            "find {ext} files in {path}",
            "where are {ext} files",
            "where are {ext}",
            "show {ext} files",
            "list {ext} files",
            "locate {ext}",
            "search {ext} files",
            "search for {ext} files",
            "do i have any {ext} files",
            "any {ext} files",
            "what {ext} files do i have",
            "find all {ext} files",
        ]
    ),
    rule!(
        "find_old",
        Risk::Safe,
        build_find_old,
        [
            "files older than {duration}",
            "find files older than {duration}",
            "find files older than {duration} in {path}",
            "old files",
            "old files in {path}",
            "find old files",
            "find old files in {path}",
            "what files are old",
            "show old files",
        ]
    ),
    rule!(
        "delete_old",
        Risk::Dangerous,
        build_delete_old,
        [
            "delete files older than {duration}",
            "delete files older than {duration} in {path}",
            "remove files older than {duration} in {path}",
            "delete old files",
            "delete old files in {path}",
            "remove old files in {path}",
        ]
    ),
    rule!(
        "which_app",
        Risk::Safe,
        build_which_app,
        [
            "where is {apps}",
            "which {apps}",
            "is {apps} installed",
            "do i have {apps}",
            "what is {apps}",
        ]
    ),
    rule!(
        "find_name",
        Risk::Safe,
        build_find_name,
        [
            "find file named {query}",
            "find files named {query}",
            "find file called {query}",
            "where is {query}",
            "where are {query}",
            "locate {query}",
            "find {query}",
            "where did i put {query}",
            "do i have a file called {query}",
            "search for file {query}",
            "find the file {query}",
        ]
    ),
    rule!(
        "list_dir",
        Risk::Safe,
        build_list_dir,
        [
            "what is in {strictpath:path}",
            "list {strictpath:path}",
            "show {strictpath:path}",
            "ls {strictpath:path}",
            "what is inside {strictpath:path}",
            "inside of {strictpath:path}",
        ]
    ),
    rule!(
        "tree",
        Risk::Safe,
        build_tree,
        [
            "tree {path}",
            "folder tree {path}",
            "show folder tree {path}",
            "show tree {path}",
        ]
    ),
    rule!(
        "recent_files",
        Risk::Safe,
        build_recent_files,
        [
            "recent files",
            "recent files in {path}",
            "files changed today",
            "what changed today",
            "files from yesterday",
            "what changed recently",
            "show recent files",
            "latest files",
        ]
    ),
    rule!(
        "count_files",
        Risk::Safe,
        build_count_files,
        [
            "how many files in {path}",
            "count files in {path}",
            "count files",
            "how many files are in {path}",
            "number of files in {path}",
        ]
    ),
    rule!(
        "file_info",
        Risk::Safe,
        build_file_info,
        [
            "info about {path}",
            "file info {path}",
            "what is {strictpath:path}",
            "stat {path}",
            "what kind of file is {path}",
            "file type {path}",
        ]
    ),
    rule!(
        "permissions",
        Risk::Safe,
        build_permissions,
        [
            "permissions of {path}",
            "what permissions does {path} have",
            "who owns {path}",
            "what are the permissions of {path}",
            "who can access {path}",
        ]
    ),
    // ── project aware ─────────────────────────────────────────────────────
    rule!(
        "project_test",
        Risk::Safe,
        build_project_test,
        [
            "run tests",
            "run the tests",
            "test the project",
            "test project",
            "tests",
            "test suite",
        ]
    ),
    rule!(
        "project_build",
        Risk::Safe,
        build_project_build,
        [
            "build",
            "build project",
            "build the project",
            "compile",
            "compile project",
            "build it",
            "compile it",
        ]
    ),
    rule!(
        "project_dev",
        Risk::Safe,
        build_project_dev,
        [
            "run app",
            "run the app",
            "start app",
            "start the app",
            "dev server",
            "start dev server",
            "run the server",
            "start the server",
            "run it",
            "start it",
            "dev",
        ]
    ),
    rule!(
        "project_deps",
        Risk::Confirm,
        build_project_deps,
        [
            "install dependencies",
            "install deps",
            "fetch dependencies",
            "update dependencies",
            "get dependencies",
            "download dependencies",
            "install project dependencies",
        ]
    ),
    rule!(
        "project_lint",
        Risk::Safe,
        build_project_lint,
        [
            "lint",
            "run linter",
            "lint code",
            "lint the code",
            "check my code",
        ]
    ),
    rule!(
        "project_format",
        Risk::Safe,
        build_project_format,
        ["format", "format code", "format the code", "format my code",]
    ),
    rule!(
        "git_current_branch",
        Risk::Safe,
        build_git_current_branch,
        [
            "what branch am i on",
            "current branch",
            "git branch name",
            "which branch",
        ]
    ),
    rule!(
        "compose_up",
        Risk::Confirm,
        build_compose_up,
        [
            "start the containers",
            "docker compose up",
            "bring up the containers",
        ]
    ),
    rule!(
        "compose_down",
        Risk::Confirm,
        build_compose_down,
        [
            "stop the containers",
            "docker compose down",
            "take down the containers",
        ]
    ),
    // ── opening things ────────────────────────────────────────────────────
    rule!(
        "open_url",
        Risk::Safe,
        build_open_url,
        ["open {url}", "browse {url}",]
    ),
    rule!(
        "open_path",
        Risk::Safe,
        build_open_path,
        [
            "open {strictpath:path}",
            "view {strictpath:path}",
            "play {strictpath:path}",
        ]
    ),
    rule!(
        "edit_file",
        Risk::Safe,
        build_edit_file,
        ["edit {path}", "edit file {path}",]
    ),
    rule!(
        "open_app",
        Risk::Safe,
        build_open_app,
        ["open {apps}", "launch {apps}", "start {apps}", "run {apps}",]
    ),
    rule!(
        "cat_file",
        Risk::Safe,
        build_cat_file,
        [
            "cat {path}",
            "read {path}",
            "print {path}",
            "show contents of {path}",
            "show me contents of {path}",
            "contents of {path}",
        ]
    ),
    rule!(
        "tail_lines",
        Risk::Safe,
        build_tail_lines,
        [
            "last {number} lines of {path}",
            "last {number?} lines of {path}",
            "tail {path}",
            "show end of {path}",
        ]
    ),
    rule!(
        "head_lines",
        Risk::Safe,
        build_head_lines,
        [
            "first {number} lines of {path}",
            "first {number?} lines of {path}",
            "head {path}",
            "show start of {path}",
        ]
    ),
    rule!(
        "follow_log",
        Risk::Safe,
        build_follow_log,
        ["follow {path}", "watch {path}", "live logs of {path}",]
    ),
    rule!(
        "grep_file",
        Risk::Safe,
        build_grep_file,
        [
            "search for {query} in {path}",
            "search {query} in {path}",
            "find {query} in {path}",
            "grep {query} in {path}",
            "look for {query} in {path}",
            "search {path} for {query}",
            "where is {query} in {path}",
            "grep {query} {path}",
        ]
    ),
    rule!(
        "count_lines",
        Risk::Safe,
        build_count_lines,
        [
            "how many lines in {path}",
            "count lines in {path}",
            "line count {path}",
            "wc {path}",
            "how many lines does {path} have",
            "lines in {path}",
        ]
    ),
    rule!(
        "uniq_lines",
        Risk::Safe,
        build_uniq_lines,
        [
            "unique lines in {path}",
            "remove duplicates from {path}",
            "duplicates in {path}",
            "sort {path}",
        ]
    ),
    // ── archives & files ──────────────────────────────────────────────────
    rule!(
        "extract",
        Risk::Safe,
        build_extract,
        [
            "extract {path}",
            "unzip {path}",
            "untar {path}",
            "decompress {path}",
            "unpack {path}",
        ]
    ),
    rule!(
        "archive",
        Risk::Safe,
        build_archive,
        [
            "zip {path}",
            "compress {path}",
            "archive {path}",
            "tar {path}",
            "make zip of {path}",
            "compress folder {path}",
        ]
    ),
    rule!(
        "chmod_exec",
        Risk::Safe,
        build_chmod_exec,
        [
            "make {path} executable",
            "chmod +x {path}",
            "make {path} runnable",
        ]
    ),
    rule!(
        "checksum",
        Risk::Safe,
        build_checksum,
        [
            "checksum {path}",
            "sha256 {path}",
            "hash {path}",
            "md5 {path}",
        ]
    ),
    rule!(
        "diff_files",
        Risk::Safe,
        build_diff_files,
        [
            "compare {path:src} and {path:dst}",
            "diff {path:src} {path:dst}",
            "difference between {path:src} and {path:dst}",
        ]
    ),
    rule!(
        "move_path",
        Risk::Confirm,
        build_move_path,
        [
            "move {path:src} to {path:dst}",
            "mv {path:src} {path:dst}",
            "move {path:src} into {path:dst}",
            "put {path:src} in {path:dst}",
        ]
    ),
    rule!(
        "copy_path",
        Risk::Confirm,
        build_copy_path,
        [
            "copy {path:src} to {path:dst}",
            "cp {path:src} {path:dst}",
            "copy {path:src} into {path:dst}",
            "duplicate {path:src} to {path:dst}",
            "backup {path:src} to {path:dst}",
        ]
    ),
    rule!(
        "rename_path",
        Risk::Confirm,
        build_rename_path,
        [
            "rename {path:src} to {text:name}",
            "rename {path:src} {text:name}",
            "rename {path:src} as {text:name}",
        ]
    ),
    rule!(
        "mkdir",
        Risk::Safe,
        build_mkdir,
        [
            "make folder called {text:name}",
            "create folder called {text:name}",
            "make directory {text:name}",
            "mkdir {path}",
            "create folder named {text:name}",
            "new folder {text:name}",
            "make folder {text:name}",
        ]
    ),
    // ── network ────────────────────────────────────────────────────────────
    rule!(
        "online",
        Risk::Safe,
        build_online,
        [
            "am i online",
            "is the internet working",
            "check internet",
            "check connection",
            "do i have internet",
            "internet status",
            "online",
            "internet",
            "connection",
            "ping",
            "am i connected",
            "no internet",
            "is internet down",
            "internet not working",
        ]
    ),
    rule!(
        "local_ip",
        Risk::Safe,
        build_local_ip,
        [
            "local ip",
            "what is local ip",
            "my local ip",
            "ip on this network",
            "network",
            "net",
            "network info",
            "what is my local ip",
            "show local ip",
        ]
    ),
    rule!(
        "public_ip",
        Risk::Safe,
        build_public_ip,
        [
            "what is my ip",
            "what is ip",
            "public ip",
            "what is public ip",
            "ip address",
            "ip",
            "show my ip",
            "show ip",
            "my ip",
            "what is my ip address",
        ]
    ),
    rule!(
        "wifi_list",
        Risk::Safe,
        build_wifi_list,
        [
            "wifi networks",
            "wifi list",
            "list wifi",
            "nearby wifi",
            "available wifi",
        ]
    ),
    rule!(
        "wifi_status",
        Risk::Safe,
        build_wifi_status,
        [
            "wifi status",
            "am i on wifi",
            "what network am i on",
            "is wifi on",
            "wifi",
            "what wifi am i on",
            "which wifi am i on",
            "am i connected to wifi",
        ]
    ),
    rule!(
        "wifi_restart",
        Risk::Confirm,
        build_wifi_restart,
        [
            "restart wifi",
            "fix wifi",
            "reconnect wifi",
            "wifi not working",
        ]
    ),
    rule!(
        "wifi_off",
        Risk::Confirm,
        build_wifi_off,
        ["stop wifi", "disable wifi", "wifi off", "kill wifi",]
    ),
    rule!(
        "wifi_on",
        Risk::Confirm,
        build_wifi_on,
        ["start wifi", "enable wifi", "wifi on",]
    ),
    rule!(
        "ports",
        Risk::Safe,
        build_ports,
        [
            "open ports",
            "listening ports",
            "what is listening",
            "ports",
            "listening",
        ]
    ),
    rule!(
        "ping_host",
        Risk::Safe,
        build_ping_host,
        ["ping {host}", "is {host} up", "can i reach {host}",]
    ),
    rule!(
        "dns_lookup",
        Risk::Safe,
        build_dns_lookup,
        [
            "lookup {host}",
            "dns {host}",
            "what is the ip of {host}",
            "resolve {host}",
            "nslookup {host}",
            "what is the address of {host}",
        ]
    ),
    rule!(
        "speed_test",
        Risk::Safe,
        build_speed_test,
        [
            "test my speed",
            "speed test",
            "is my internet fast",
            "how fast is my internet",
            "internet speed",
            "test internet speed",
            "why is internet slow",
        ]
    ),
    // ── power & session ───────────────────────────────────────────────────
    rule!(
        "shutdown_in",
        Risk::Dangerous,
        build_shutdown_in,
        [
            "shutdown in {duration}",
            "shut down in {duration}",
            "power off in {duration}",
            "restart in {duration}",
            "reboot in {duration}",
        ]
    ),
    rule!(
        "cancel_shutdown",
        Risk::Safe,
        build_cancel_shutdown,
        [
            "cancel shutdown",
            "cancel the shutdown",
            "never mind shutdown",
        ]
    ),
    rule!(
        "shutdown",
        Risk::Dangerous,
        build_shutdown,
        [
            "shutdown",
            "shutdown computer",
            "power off computer",
            "stop computer",
            "turn off computer",
        ]
    ),
    rule!(
        "reboot",
        Risk::Dangerous,
        build_reboot,
        [
            "reboot",
            "restart computer",
            "restart the computer",
            "reboot computer",
        ]
    ),
    rule!(
        "suspend",
        Risk::Confirm,
        build_suspend,
        [
            "suspend",
            "sleep",
            "put computer to sleep",
            "suspend computer",
        ]
    ),
    rule!(
        "lock_screen",
        Risk::Safe,
        build_lock_screen,
        ["lock screen", "lock computer", "lock",]
    ),
    rule!(
        "logout",
        Risk::Dangerous,
        build_logout,
        ["logout", "log out", "sign out",]
    ),
    // ── system info ───────────────────────────────────────────────────────
    rule!(
        "battery",
        Risk::Safe,
        build_battery,
        [
            "battery",
            "battery level",
            "how much battery",
            "battery status",
            "bat",
            "charge",
            "charge level",
            "charging",
        ]
    ),
    rule!(
        "about",
        Risk::Safe,
        build_about,
        [
            "about computer",
            "system info",
            "computer info",
            "specs",
            "my specs",
            "what are my specs",
            "os version",
            "about",
            "sysinfo",
            "info",
            "hardware",
            "what os am i on",
            "what distro am i on",
            "which distro",
            "distro",
            "what am i running",
            "system",
        ]
    ),
    rule!(
        "cpu_info",
        Risk::Safe,
        build_cpu_info,
        [
            "cpu info",
            "what cpu do i have",
            "processor info",
            "cpu",
            "processor",
            "how many cores",
            "how many cpus",
            "what is my cpu",
            "cpu cores",
        ]
    ),
    rule!(
        "gpu_info",
        Risk::Safe,
        build_gpu_info,
        ["gpu info", "what gpu do i have", "graphics card",]
    ),
    rule!(
        "temperature",
        Risk::Safe,
        build_temperature,
        [
            "temperature",
            "cpu temperature",
            "how hot is it",
            "temp",
            "thermal",
            "how hot is my cpu",
            "cpu temp",
            "is it overheating",
            "overheating",
        ]
    ),
    rule!(
        "uptime",
        Risk::Safe,
        build_uptime,
        [
            "uptime",
            "how long has this been on",
            "how long has this been running",
            "how long up",
        ]
    ),
    rule!(
        "datetime",
        Risk::Safe,
        build_datetime,
        [
            "what time is it",
            "time",
            "date",
            "what is the date",
            "what day is it",
            "todays date",
            "current time",
        ]
    ),
    rule!(
        "whoami",
        Risk::Safe,
        build_whoami,
        [
            "who am i",
            "whoami",
            "what is my username",
            "what user am i",
            "am i root",
            "what is my user",
        ]
    ),
    rule!(
        "memory_total",
        Risk::Safe,
        build_memory_total,
        [
            "how much ram do i have",
            "ram info",
            "memory info",
            "free memory",
            "mem",
            "memory",
            "ram",
            "how much memory do i have",
            "total ram",
        ]
    ),
    rule!(
        "kernel_version",
        Risk::Safe,
        build_kernel_version,
        [
            "kernel version",
            "what kernel",
            "what version of linux am i on",
            "uname",
            "linux version",
        ]
    ),
    rule!(
        "hostname",
        Risk::Safe,
        build_hostname,
        [
            "hostname",
            "what is my hostname",
            "what is my computer called",
            "machine name",
        ]
    ),
    rule!(
        "mounted_drives",
        Risk::Safe,
        build_mounted_drives,
        [
            "mounted drives",
            "list drives",
            "list disks",
            "what drives do i have",
            "show disks",
            "my drives",
        ]
    ),
    rule!(
        "who_logged_in",
        Risk::Safe,
        build_who_logged_in,
        [
            "who is logged in",
            "logged in users",
            "who",
            "users",
            "logged",
        ]
    ),
    rule!(
        "env_path",
        Risk::Safe,
        build_env_path,
        ["show path", "what is path", "echo path", "what is my path",]
    ),
    rule!(
        "shell_info",
        Risk::Safe,
        build_shell_info,
        [
            "what shell am i using",
            "what is my shell",
            "which shell",
            "my shell",
            "shell",
        ]
    ),
    // ── services ──────────────────────────────────────────────────────────
    rule!(
        "svc_status",
        Risk::Safe,
        build_svc_status,
        [
            "status of {service} service",
            "service {service} status",
            "{service} service status",
            "is {service} service running",
            "systemctl status {service}",
        ]
    ),
    rule!(
        "svc_restart",
        Risk::Confirm,
        build_svc_restart,
        [
            "restart {service} service",
            "restart service {service}",
            "systemctl restart {service}",
        ]
    ),
    rule!(
        "svc_start",
        Risk::Confirm,
        build_svc_start,
        [
            "start {service} service",
            "start service {service}",
            "systemctl start {service}",
        ]
    ),
    rule!(
        "svc_stop",
        Risk::Confirm,
        build_svc_stop,
        [
            "stop {service} service",
            "stop service {service}",
            "systemctl stop {service}",
        ]
    ),
    rule!(
        "svc_enable",
        Risk::Confirm,
        build_svc_enable,
        ["enable {service} service", "systemctl enable {service}",]
    ),
    rule!(
        "svc_disable",
        Risk::Confirm,
        build_svc_disable,
        ["disable {service} service", "systemctl disable {service}",]
    ),
    rule!(
        "failed_services",
        Risk::Safe,
        build_failed_services,
        ["failed services", "what is broken", "what is failing",]
    ),
    rule!(
        "list_services",
        Risk::Safe,
        build_list_services,
        ["services", "daemons", "running services",]
    ),
    rule!(
        "system_logs",
        Risk::Safe,
        build_system_logs,
        [
            "logs",
            "journal",
            "syslog",
            "system logs",
            "show logs",
            "recent logs",
            "error logs",
        ]
    ),
    rule!(
        "journal",
        Risk::Safe,
        build_journal,
        [
            "logs for {service}",
            "errors in {service}",
            "journal {service}",
        ]
    ),
    // ── media & ui ────────────────────────────────────────────────────────
    rule!(
        "volume_up",
        Risk::Safe,
        build_volume_up,
        ["volume up", "louder", "increase volume",]
    ),
    rule!(
        "volume_down",
        Risk::Safe,
        build_volume_down,
        ["volume down", "quieter", "lower volume",]
    ),
    rule!(
        "mute",
        Risk::Safe,
        build_mute,
        ["mute", "unmute", "toggle mute",]
    ),
    rule!(
        "brightness_up",
        Risk::Safe,
        build_brightness_up,
        ["brightness up", "brighter",]
    ),
    rule!(
        "brightness_down",
        Risk::Safe,
        build_brightness_down,
        ["brightness down", "dimmer",]
    ),
    rule!(
        "screenshot",
        Risk::Safe,
        build_screenshot,
        ["screenshot", "take a screenshot",]
    ),
    // ── git ──────────────────────────────────────────────────────────────
    rule!(
        "git_status",
        Risk::Safe,
        build_git_status,
        [
            "git status",
            "status of repo",
            "git changes",
            "what changed in git",
            "what is the git status",
            "uncommitted changes",
            "any changes",
        ]
    ),
    rule!(
        "git_pull",
        Risk::Safe,
        build_git_pull,
        [
            "git pull",
            "pull code",
            "pull changes",
            "update repo",
            "pull the latest changes",
            "pull latest",
            "get the latest",
            "sync repo",
        ]
    ),
    rule!(
        "git_push_code",
        Risk::Confirm,
        build_git_push_code,
        ["push code", "commit and push", "ship it", "save code",]
    ),
    rule!(
        "git_push",
        Risk::Confirm,
        build_git_push,
        [
            "git push",
            "push changes",
            "push",
            "push to remote",
            "upload changes",
        ]
    ),
    rule!(
        "git_commit",
        Risk::Confirm,
        build_git_commit,
        [
            "commit changes",
            "save changes",
            "git commit",
            "commit {query}",
            "commit",
            "make a commit",
            "commit with message {query}",
        ]
    ),
    rule!(
        "git_log",
        Risk::Safe,
        build_git_log,
        ["git log", "recent commits", "commit history",]
    ),
    rule!(
        "git_diff",
        Risk::Safe,
        build_git_diff,
        ["git diff", "show changes", "what did i change",]
    ),
    rule!(
        "git_branches",
        Risk::Safe,
        build_git_branches,
        [
            "git branches",
            "list branches",
            "branch list",
            "what branches do i have",
            "show branches",
            "branches",
        ]
    ),
    rule!(
        "git_stash",
        Risk::Confirm,
        build_git_stash,
        ["stash changes", "git stash",]
    ),
    rule!(
        "git_undo",
        Risk::Confirm,
        build_git_undo,
        ["undo last commit", "undo my last commit", "git undo",]
    ),
    rule!(
        "git_add",
        Risk::Safe,
        build_git_add,
        ["git add all", "add all changes",]
    ),
    rule!(
        "git_init",
        Risk::Safe,
        build_git_init,
        ["git init", "init repo", "init a repo",]
    ),
    rule!(
        "git_clone",
        Risk::Confirm,
        build_git_clone,
        ["clone {url}", "git clone {url}",]
    ),
    // ── docker & misc ────────────────────────────────────────────────────
    rule!(
        "docker_containers",
        Risk::Safe,
        build_docker_containers,
        [
            "docker containers",
            "list containers",
            "show containers",
            "what containers are running",
            "running containers",
        ]
    ),
    rule!(
        "docker_images",
        Risk::Safe,
        build_docker_images,
        ["docker images", "list docker images",]
    ),
    rule!(
        "docker_prune",
        Risk::Dangerous,
        build_docker_prune,
        ["docker prune", "clean docker", "docker cleanup",]
    ),
    rule!(
        "docker_logs",
        Risk::Safe,
        build_docker_logs,
        ["docker logs {query}", "logs of container {query}",]
    ),
    rule!(
        "cron_list",
        Risk::Safe,
        build_cron_list,
        ["list cron jobs", "cron jobs", "show crontab",]
    ),
    // ── code generation ─────────────────────────────────────────────────
    rule!(
        "codegen",
        Risk::Safe,
        build_codegen,
        [
            "make {lang} script",
            "write {lang} script",
            "create {lang} script",
            "make {lang} program",
            "write {lang} program",
            "generate {lang} code",
            "make {lang} script that {query}",
            "write {lang} script that {query}",
            "create {lang} script that {query}",
            "make {lang} program that {query}",
        ]
    ),
];

// ── capture helpers ─────────────────────────────────────────────────────────

fn text(caps: &Captures, name: &str) -> Option<String> {
    caps.get(name)
        .and_then(|v| v.as_text().map(|s| s.to_string()))
}

fn path(caps: &Captures, name: &str) -> Option<String> {
    caps.get(name)
        .and_then(|v| v.as_path().map(|s| s.to_string()))
}

fn apps(caps: &Captures, name: &str) -> Option<Vec<String>> {
    caps.get(name)
        .and_then(|v| v.as_words().map(|w| w.to_vec()))
}

fn exts(caps: &Captures, name: &str) -> Option<Vec<String>> {
    caps.get(name).and_then(|v| v.as_exts().map(|e| e.to_vec()))
}

fn number(caps: &Captures, name: &str) -> Option<u64> {
    caps.get(name).and_then(|v| v.as_number())
}

fn size(caps: &Captures, name: &str) -> Option<u64> {
    caps.get(name).and_then(|v| v.as_size())
}

fn duration(caps: &Captures, name: &str) -> Option<u64> {
    caps.get(name).and_then(|v| v.as_duration())
}

fn url(caps: &Captures, name: &str) -> Option<String> {
    caps.get(name)
        .and_then(|v| v.as_url().map(|s| s.to_string()))
}

fn port(caps: &Captures, name: &str) -> Option<u16> {
    caps.get(name).and_then(|v| v.as_port())
}

fn lang(caps: &Captures, name: &str) -> Option<String> {
    caps.get(name)
        .and_then(|v| v.as_lang().map(|s| s.to_string()))
}

fn host(caps: &Captures, name: &str) -> Option<String> {
    text(caps, name)
}

fn service(caps: &Captures, name: &str) -> Option<String> {
    text(caps, name)
}

fn path_or(caps: &Captures, name: &str, default: &str) -> String {
    path(caps, name).unwrap_or_else(|| default.to_string())
}

fn done(command: impl Into<String>, explanation: impl Into<String>) -> Option<Built> {
    Some(Built {
        command: command.into(),
        explanation: explanation.into(),
        risk: None,
    })
}

fn pkg_list(apps: &[String]) -> Vec<String> {
    apps.iter().map(|a| shq(a)).collect()
}

// ── packages ───────────────────────────────────────────────────────────────

fn build_install_flatpak(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    done(
        format!("flatpak install -y flathub {}", pkg_list(&apps).join(" ")),
        format!("Installs {} with Flatpak.", join_and(&apps)),
    )
}

fn build_install_snap(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let _ = ctx;
    let apps = apps(caps, "apps")?;
    done(
        format!("sudo snap install {}", pkg_list(&apps).join(" ")),
        format!("Installs {} with Snap.", join_and(&apps)),
    )
}

fn build_install(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    done(
        ctx.env.distro.install(&pkg_list(&apps)),
        format!("Installs {}.", join_and(&apps)),
    )
}

fn build_remove_app(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    done(
        ctx.env.distro.remove(&pkg_list(&apps)),
        format!("Uninstalls {}.", join_and(&apps)),
    )
}

fn build_update_all(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        ctx.env.distro.update_all(),
        "Updates every installed package.",
    )
}

fn build_update_pkg(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    done(
        ctx.env.distro.install(&pkg_list(&apps)),
        format!("Updates {}.", join_and(&apps)),
    )
}

fn build_search_pkg(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let query = text(caps, "query")?;
    done(
        ctx.env.distro.search(&query),
        format!("Searches the package index for “{query}”."),
    )
}

fn build_pkg_info(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    let first = apps.first()?;
    done(
        ctx.env.distro.info(first),
        format!("Shows package details for {first}."),
    )
}

fn build_list_pkgs(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(ctx.env.distro.list_installed(), "Lists installed packages.")
}

fn build_clean_pkgs(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        ctx.env.distro.clean(),
        "Removes leftover packages and clears the package cache.",
    )
}

// ── processes ──────────────────────────────────────────────────────────────

fn build_mem_hogs(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "ps aux --sort=-%mem | awk 'NR==1 || (NR>1 && NR<=11)'",
        "Lists the programs using the most memory.",
    )
}

fn build_cpu_hogs(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "ps aux --sort=-%cpu | awk 'NR==1 || (NR>1 && NR<=11)'",
        "Lists the programs using the most CPU.",
    )
}

fn build_list_procs(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("ps aux --sort=-%cpu | head -30", "Lists running processes.")
}

fn build_port_user(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = port(caps, "port")?;
    done(
        format!("ss -tulpn 2>/dev/null | grep -E ':{p}\\b' || sudo lsof -i :{p}"),
        format!("Shows what is listening on port {p}."),
    )
}

fn build_kill_app(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    let cmds: Vec<String> = apps
        .iter()
        .map(|a| {
            if a.contains(' ') {
                format!("pkill -f {}", shq(a))
            } else {
                format!("pkill -x {}", shq(a))
            }
        })
        .collect();
    done(
        cmds.join("; "),
        format!("Closes {}, the same as clicking its X.", join_and(&apps)),
    )
}

fn build_restart_app(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    let cmds: Vec<String> = apps
        .iter()
        .map(|a| {
            let bin = a.split_whitespace().next().unwrap_or(a);
            if a.contains(' ') {
                format!(
                    "pkill -f {0} 2>/dev/null; sleep 1; setsid {1} >/dev/null 2>&1 &",
                    shq(a),
                    shq(bin)
                )
            } else {
                format!(
                    "pkill -x {0} 2>/dev/null; sleep 1; setsid {0} >/dev/null 2>&1 &",
                    shq(a)
                )
            }
        })
        .collect();
    done(cmds.join("; "), format!("Restarts {}.", join_and(&apps)))
}

fn build_app_running(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    let pattern = apps.join("|");
    done(
        format!(
            "pgrep -a -f -- {} || echo {}",
            shq(&pattern),
            shq("not running")
        ),
        format!("Checks whether {} is running.", join_and(&apps)),
    )
}

// ── disk ───────────────────────────────────────────────────────────────────

fn build_disk_free(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "df -h --exclude-type=tmpfs --exclude-type=devtmpfs",
        "Shows free space on each mounted disk.",
    )
}

fn build_big_dirs(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let home = ctx.env.home.display();
    done(
        format!("du -h --max-depth=1 {home} 2>/dev/null | sort -rh | head -15"),
        "Shows which folders in your home take the most space.",
    )
}

fn build_dir_size(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("du -sh -- {}", shq(&p)),
        format!("Shows how much space {p} takes."),
    )
}

fn build_big_files(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path").unwrap_or_else(|| ctx.env.home.display().to_string());
    done(
        format!(
            "find {} -xdev -type f -printf '%s\\t%p\\n' 2>/dev/null | sort -rn | head -20 | numfmt --field=1 --to=iec",
            shq(&p)
        ),
        format!("Lists the 20 biggest files under {p}."),
    )
}

fn build_clean_temp(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "rm -rf ~/.cache/* 2>/dev/null",
        "Clears your user cache; apps rebuild it as needed.",
    )
}

fn build_empty_trash(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let cmd = if crate::sysinfo::has_command("gio") {
        "gio trash --empty".to_string()
    } else {
        "rm -rf ~/.local/share/Trash/files/* ~/.local/share/Trash/info/* 2>/dev/null".to_string()
    };
    done(cmd, "Empties the trash.")
}

// ── finding files ──────────────────────────────────────────────────────────

fn find_size(bytes: u64) -> String {
    let mib = 1024 * 1024;
    if bytes >= 1024 * mib {
        format!("{}G", bytes.div_ceil(1024 * mib))
    } else if bytes >= mib {
        format!("{}M", bytes.div_ceil(mib))
    } else {
        format!("{}k", bytes.div_ceil(1024).max(1))
    }
}

fn find_expr(
    p: &str,
    exts: &[String],
    size: Option<u64>,
    older_days: Option<u64>,
    delete: bool,
) -> String {
    let names: Vec<String> = exts
        .iter()
        .map(|e| format!("-iname {}", shq(&format!("*.{e}"))))
        .collect();
    let name_part = if names.len() == 1 {
        names[0].clone()
    } else {
        format!("\\( {} \\)", names.join(" -o "))
    };
    let mut cmd = format!(
        "find {} -type f {} -not -path {}",
        shq(p),
        name_part,
        shq("*/.*")
    );
    if let Some(s) = size {
        cmd.push_str(&format!(" -size +{}", find_size(s)));
    }
    if let Some(d) = older_days {
        cmd.push_str(&format!(" -mtime +{d}"));
    }
    cmd.push_str(" 2>/dev/null");
    if delete {
        cmd.push_str(" -delete");
    } else {
        cmd.push_str(" | head -200");
    }
    cmd
}

fn build_find_big_ext(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let exts = exts(caps, "ext")?;
    let s = size(caps, "size")?;
    let p = path_or(caps, "path", ".");
    let readable = exts.join(", ");
    done(
        find_expr(&p, &exts, Some(s), None, false),
        format!(
            "Finds {readable} files over {} in {p}.",
            crate::util::format_bytes(s)
        ),
    )
}

fn build_find_ext(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let exts = exts(caps, "ext")?;
    let p = path_or(caps, "path", ".");
    let readable = exts.join(", ");
    done(
        find_expr(&p, &exts, None, None, false),
        format!("Finds {readable} files under {p} (hidden files skipped)."),
    )
}

fn days_from_minutes(minutes: u64) -> u64 {
    (minutes / 1440).max(1)
}

fn build_find_old(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let d = days_from_minutes(duration(caps, "duration").unwrap_or(30 * 1440));
    let p = path_or(caps, "path", ".");
    done(
        format!(
            "find {0} -type f -mtime +{1} -not -path {2} 2>/dev/null | head -200",
            shq(&p),
            d,
            shq("*/.*")
        ),
        format!("Lists files in {p} not modified in the last {d} day(s)."),
    )
}

fn build_delete_old(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let d = days_from_minutes(duration(caps, "duration").unwrap_or(30 * 1440));
    let p = path_or(caps, "path", ".");
    done(
        format!(
            "find {0} -type f -mtime +{1} -not -path {2} -delete",
            shq(&p),
            d,
            shq("*/.*")
        ),
        format!("Permanently deletes files in {p} not modified in the last {d} day(s)."),
    )
}

fn build_which_app(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    let cmds: Vec<String> = apps
        .iter()
        .map(|a| {
            format!(
                "command -v {} || echo {}",
                shq(a),
                shq(&format!("{a} not found"))
            )
        })
        .collect();
    done(
        cmds.join("; "),
        format!("Checks whether {} is installed.", join_and(&apps)),
    )
}

fn build_find_name(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let q = text(caps, "query")?;
    done(
        format!(
            "find . -iname {} -not -path {} 2>/dev/null | head -100",
            shq(&format!("*{q}*")),
            shq("*/.*")
        ),
        format!("Searches this folder for files named like “{q}”."),
    )
}

fn build_list_dir(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("ls -lah -- {}", shq(&p)),
        format!("Lists what is in {p}."),
    )
}

fn build_tree(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!(
            "command -v tree >/dev/null && tree -L 2 {} || find {} -maxdepth 2 | sort",
            shq(&p),
            shq(&p)
        ),
        format!("Shows the folder tree of {p}."),
    )
}

fn build_recent_files(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path_or(caps, "path", ".");
    let days = if ctx.raw.to_lowercase().contains("yesterday") {
        2
    } else {
        1
    };
    done(
        format!(
            "find {0} -type f -mtime -{1} -not -path {2} -printf '%TY-%Tm-%Td %TH:%TM  %p\\n' 2>/dev/null | sort -r | head -40",
            shq(&p),
            days,
            shq("*/.*")
        ),
        format!("Lists files under {p} changed in the last day."),
    )
}

fn build_count_files(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path_or(caps, "path", ".");
    done(
        format!(
            "find {} -type f -not -path {} 2>/dev/null | wc -l",
            shq(&p),
            shq("*/.*")
        ),
        format!("Counts files under {p}."),
    )
}

fn build_file_info(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!(
            "stat --printf='%n\\n  size: %s bytes\\n  modified: %y\\n  permissions: %A\\n' -- {} && file -- {}",
            shq(&p),
            shq(&p)
        ),
        format!("Shows details about {p}."),
    )
}

fn build_permissions(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("stat -c '%A %U:%G %n' -- {}", shq(&p)),
        format!("Shows permissions and owner of {p}."),
    )
}

// ── project aware ─────────────────────────────────────────────────────────

fn project<'a>(ctx: &'a MatchCtx) -> Option<&'a crate::sysinfo::Project> {
    ctx.env.project.as_ref()
}

fn node_runner(root: &std::path::Path) -> &'static str {
    if root.join("pnpm-lock.yaml").exists() {
        "pnpm"
    } else if root.join("yarn.lock").exists() {
        "yarn"
    } else if root.join("bun.lockb").exists() || root.join("bun.lock").exists() {
        "bun"
    } else {
        "npm"
    }
}

fn build_project_test(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let project = project(ctx)?;
    let root = &project.root;
    let command = match project.kind {
        ProjectKind::Rust => "cargo test".to_string(),
        ProjectKind::Node => format!("{} test", node_runner(root)),
        ProjectKind::Python => {
            if root.join("pytest.ini").exists()
                || root.join("tests").exists()
                || root.join("conftest.py").exists()
            {
                "pytest".to_string()
            } else {
                "python -m unittest".to_string()
            }
        }
        ProjectKind::Go => "go test ./...".to_string(),
        ProjectKind::Ruby => {
            if root.join("spec").exists() {
                "bundle exec rspec".to_string()
            } else {
                "bundle exec rake test".to_string()
            }
        }
        ProjectKind::Java => {
            if root.join("gradlew").exists() {
                "./gradlew test".to_string()
            } else {
                "mvn test".to_string()
            }
        }
        ProjectKind::Php => "composer test".to_string(),
        ProjectKind::CMake => "ctest --output-on-failure".to_string(),
        ProjectKind::Make => "make test".to_string(),
    };
    done(
        command,
        format!("Runs the tests for this {} project.", project.kind.name()),
    )
}

fn build_project_build(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let project = project(ctx)?;
    let root = &project.root;
    let command = match project.kind {
        ProjectKind::Rust => "cargo build".to_string(),
        ProjectKind::Node => format!("{} run build", node_runner(root)),
        ProjectKind::Python => {
            if root.join("pyproject.toml").exists() {
                "python -m build".to_string()
            } else {
                "python -m compileall -q .".to_string()
            }
        }
        ProjectKind::Go => "go build ./...".to_string(),
        ProjectKind::Ruby => "bundle exec rake".to_string(),
        ProjectKind::Java => {
            if root.join("gradlew").exists() {
                "./gradlew build".to_string()
            } else {
                "mvn package".to_string()
            }
        }
        ProjectKind::Php => "composer install".to_string(),
        ProjectKind::CMake => "cmake -S . -B build && cmake --build build".to_string(),
        ProjectKind::Make => "make".to_string(),
    };
    done(
        command,
        format!("Builds this {} project.", project.kind.name()),
    )
}

fn build_project_dev(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let project = project(ctx)?;
    let root = &project.root;
    let command = match project.kind {
        ProjectKind::Rust => "cargo run".to_string(),
        ProjectKind::Node => format!("{} run dev", node_runner(root)),
        ProjectKind::Python => {
            if root.join("manage.py").exists() {
                "python manage.py runserver".to_string()
            } else if root.join("main.py").exists() {
                "python main.py".to_string()
            } else {
                "python -m http.server 8000".to_string()
            }
        }
        ProjectKind::Go => "go run .".to_string(),
        ProjectKind::Ruby => {
            if root.join("bin/rails").exists() {
                "bin/rails server".to_string()
            } else {
                "ruby app.rb".to_string()
            }
        }
        ProjectKind::Java => {
            if root.join("gradlew").exists() {
                "./gradlew bootRun".to_string()
            } else {
                "mvn spring-boot:run".to_string()
            }
        }
        ProjectKind::Php => "php -S localhost:8000".to_string(),
        ProjectKind::CMake | ProjectKind::Make => return None,
    };
    done(
        command,
        format!("Starts this {} project.", project.kind.name()),
    )
}

fn build_project_deps(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let project = project(ctx)?;
    let root = &project.root;
    let command = match project.kind {
        ProjectKind::Rust => "cargo fetch".to_string(),
        ProjectKind::Node => format!("{} install", node_runner(root)),
        ProjectKind::Python => {
            if root.join("requirements.txt").exists() {
                "pip install -r requirements.txt".to_string()
            } else {
                "pip install -e .".to_string()
            }
        }
        ProjectKind::Go => "go mod download".to_string(),
        ProjectKind::Ruby => "bundle install".to_string(),
        ProjectKind::Java => {
            if root.join("gradlew").exists() {
                "./gradlew dependencies".to_string()
            } else {
                "mvn dependency:resolve".to_string()
            }
        }
        ProjectKind::Php => "composer install".to_string(),
        ProjectKind::CMake | ProjectKind::Make => return None,
    };
    done(
        command,
        format!(
            "Installs the dependencies of this {} project.",
            project.kind.name()
        ),
    )
}

fn build_project_lint(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let project = project(ctx)?;
    let root = &project.root;
    let command = match project.kind {
        ProjectKind::Rust => "cargo clippy --all-targets".to_string(),
        ProjectKind::Node => format!("{} run lint", node_runner(root)),
        ProjectKind::Python => {
            if has_command("ruff") {
                "ruff check .".to_string()
            } else {
                "python -m flake8 .".to_string()
            }
        }
        ProjectKind::Go => "go vet ./...".to_string(),
        ProjectKind::Ruby => "bundle exec rubocop".to_string(),
        ProjectKind::Php => "vendor/bin/phpcs".to_string(),
        ProjectKind::Java | ProjectKind::CMake | ProjectKind::Make => return None,
    };
    done(
        command,
        format!("Lints this {} project.", project.kind.name()),
    )
}

fn build_project_format(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let project = project(ctx)?;
    let root = &project.root;
    let command = match project.kind {
        ProjectKind::Rust => "cargo fmt".to_string(),
        ProjectKind::Node => format!("{} run format", node_runner(root)),
        ProjectKind::Python => {
            if has_command("ruff") {
                "ruff format .".to_string()
            } else {
                "black .".to_string()
            }
        }
        ProjectKind::Go => "gofmt -w .".to_string(),
        ProjectKind::Ruby => "bundle exec rubocop -A".to_string(),
        _ => return None,
    };
    done(
        command,
        format!("Formats this {} project.", project.kind.name()),
    )
}

fn build_git_current_branch(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let explanation = match &ctx.env.git_branch {
        Some(branch) => format!("Shows the current branch (right now: {branch})."),
        None => "Shows the current git branch.".to_string(),
    };
    done("git branch --show-current", explanation)
}

fn build_compose_up(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let Some(file) = ctx.env.compose.as_ref() else {
        return done(
            "echo 'no docker compose file found here'",
            "No compose file in this folder or its parents.",
        );
    };
    let file_text = file.display().to_string();
    done(
        format!("docker compose -f {} up -d", shq(&file_text)),
        format!("Starts the containers from {file_text}."),
    )
}

fn build_compose_down(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let Some(file) = ctx.env.compose.as_ref() else {
        return done(
            "echo 'no docker compose file found here'",
            "No compose file in this folder or its parents.",
        );
    };
    let file_text = file.display().to_string();
    done(
        format!("docker compose -f {} down", shq(&file_text)),
        format!("Stops the containers from {file_text}."),
    )
}

// ── opening things ─────────────────────────────────────────────────────────

fn build_open_url(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let u = url(caps, "url")?;
    let opener = std::env::var("BROWSER")
        .ok()
        .filter(|b| !b.trim().is_empty())
        .unwrap_or_else(|| "xdg-open".to_string());
    let _ = ctx;
    done(
        format!("{opener} {}", shq(&u)),
        format!("Opens {u} in your browser."),
    )
}

fn build_open_path(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("xdg-open {}", shq(&p)),
        format!("Opens {p} with its default app."),
    )
}

fn build_edit_file(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("\"${{EDITOR:-nano}}\" {}", shq(&p)),
        format!("Opens {p} in your editor."),
    )
}

fn build_open_app(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let apps = apps(caps, "apps")?;
    let cmds: Vec<String> = apps
        .iter()
        .map(|a| {
            let bin = a.split_whitespace().next().unwrap_or(a);
            format!("setsid {} >/dev/null 2>&1 &", shq(bin))
        })
        .collect();
    done(cmds.join("; "), format!("Opens {}.", join_and(&apps)))
}

fn build_cat_file(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("cat -- {}", shq(&p)),
        format!("Prints the contents of {p}."),
    )
}

fn build_tail_lines(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let n = number(caps, "number").unwrap_or(20);
    let p = path(caps, "path")?;
    done(
        format!("tail -n {n} -- {}", shq(&p)),
        format!("Shows the last {n} lines of {p}."),
    )
}

fn build_head_lines(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let n = number(caps, "number").unwrap_or(20);
    let p = path(caps, "path")?;
    done(
        format!("head -n {n} -- {}", shq(&p)),
        format!("Shows the first {n} lines of {p}."),
    )
}

fn build_follow_log(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("tail -f -- {}", shq(&p)),
        format!("Follows {p} as it grows (Ctrl-C to stop)."),
    )
}

fn build_grep_file(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let q = text(caps, "query")?;
    let p = path(caps, "path")?;
    done(
        format!("grep -rn --color=auto -- {} {}", shq(&q), shq(&p)),
        format!("Searches for “{q}” inside {p}."),
    )
}

fn build_count_lines(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("wc -l -- {}", shq(&p)),
        format!("Counts the lines in {p}."),
    )
}

fn build_uniq_lines(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    let raw = ctx.raw.to_lowercase();
    let cmd = if raw.contains("duplicate") {
        format!("sort -- {} | uniq -d", shq(&p))
    } else {
        format!("sort -u -- {}", shq(&p))
    };
    done(cmd, format!("Sorts {p} and removes duplicate lines."))
}

// ── archives & files ──────────────────────────────────────────────────────

fn build_extract(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    let q = shq(&p);
    let lower = p.to_lowercase();
    let cmd = if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        format!("tar -xzf {q}")
    } else if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        format!("tar -xJf {q}")
    } else if lower.ends_with(".tar.bz2") {
        format!("tar -xjf {q}")
    } else if lower.ends_with(".tar") {
        format!("tar -xf {q}")
    } else if lower.ends_with(".zip") {
        format!("unzip -o {q}")
    } else if lower.ends_with(".gz") {
        format!("gunzip -k {q}")
    } else if lower.ends_with(".xz") {
        format!("unxz -k {q}")
    } else if lower.ends_with(".bz2") {
        format!("bunzip2 -k {q}")
    } else if lower.ends_with(".7z") {
        format!("7z x {q}")
    } else if lower.ends_with(".rar") {
        format!("unrar x {q}")
    } else {
        format!("tar -xf {q}")
    };
    done(cmd, format!("Extracts {p} here."))
}

fn build_archive(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    let stem = std::path::Path::new(&p)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "archive".into());
    let stem = stem.trim_end_matches('/');
    done(
        format!("zip -r {}.zip {}", shq(stem), shq(&p)),
        format!("Compresses {p} into {stem}.zip."),
    )
}

fn build_chmod_exec(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    done(
        format!("chmod +x -- {}", shq(&p)),
        format!("Makes {p} executable."),
    )
}

fn build_checksum(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    let algo = if ctx.raw.to_lowercase().contains("md5") {
        "md5sum"
    } else {
        "sha256sum"
    };
    done(
        format!("{algo} -- {}", shq(&p)),
        format!("Computes the {algo} of {p}."),
    )
}

fn build_diff_files(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let src = path(caps, "src")?;
    let dst = path(caps, "dst")?;
    done(
        format!("diff -u -- {} {}", shq(&src), shq(&dst)),
        format!("Shows the differences between {src} and {dst}."),
    )
}

fn build_move_path(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let src = path(caps, "src")?;
    let dst = path(caps, "dst")?;
    done(
        format!("mv -- {} {}", shq(&src), shq(&dst)),
        format!("Moves {src} to {dst}."),
    )
}

fn build_copy_path(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let src = path(caps, "src")?;
    let dst = path(caps, "dst")?;
    done(
        format!("cp -r -- {} {}", shq(&src), shq(&dst)),
        format!("Copies {src} to {dst}."),
    )
}

fn build_rename_path(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let src = path(caps, "src")?;
    let name = text(caps, "name")?;
    done(
        format!("mv -- {} {}", shq(&src), shq(&name)),
        format!("Renames {src} to {name}."),
    )
}

fn build_mkdir(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    if let Some(name) = text(caps, "name") {
        done(
            format!("mkdir -p -- {}", shq(&name)),
            format!("Creates the folder {name}."),
        )
    } else if let Some(p) = path(caps, "path") {
        done(
            format!("mkdir -p -- {}", shq(&p)),
            format!("Creates the folder {p}."),
        )
    } else {
        None
    }
}

fn build_delete_path(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let p = path(caps, "path")?;
    if ctx.env.trash && trash_available() {
        done(trash_command(&shq(&p)), format!("Moves {p} to the trash."))
    } else {
        done(
            format!("rm -rf -- {}", shq(&p)),
            format!("Permanently deletes {p}."),
        )
    }
}

// ── network ────────────────────────────────────────────────────────────────

fn build_online(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "ping -c 3 -W 2 1.1.1.1",
        "Checks whether the internet answers.",
    )
}

fn build_local_ip(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "ip -brief address show scope global 2>/dev/null || hostname -I",
        "Shows this machine's address on the local network.",
    )
}

fn build_public_ip(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "curl -s --max-time 8 https://ifconfig.me; echo",
        "Asks ifconfig.me for your public IP address.",
    )
}

fn build_wifi_list(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "nmcli device wifi list 2>/dev/null || echo 'nmcli not found (is NetworkManager installed?)'",
        "Lists nearby wifi networks.",
    )
}

fn build_wifi_status(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "nmcli -t -f active,ssid,signal dev wifi 2>/dev/null | grep '^yes' || iwgetid -r 2>/dev/null || echo 'wifi is off'",
        "Shows the wifi network you are on.",
    )
}

fn build_wifi_off(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "command -v nmcli >/dev/null && nmcli radio wifi off || rfkill block wifi",
        "Turns wifi off.",
    )
}

fn build_wifi_on(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "command -v nmcli >/dev/null && nmcli radio wifi on || rfkill unblock wifi",
        "Turns wifi back on.",
    )
}

fn build_wifi_restart(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "command -v nmcli >/dev/null && (nmcli radio wifi off && sleep 2 && nmcli radio wifi on) || (rfkill block wifi && sleep 2 && rfkill unblock wifi)",
        "Restarts wifi by switching it off and on.",
    )
}

fn build_ports(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "ss -tulpn",
        "Lists every open port and the program using it.",
    )
}

fn build_ping_host(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let h = host(caps, "host")?;
    done(
        format!("ping -c 4 {}", shq(&h)),
        format!("Pings {h} four times."),
    )
}

fn build_dns_lookup(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let h = host(caps, "host")?;
    done(
        format!(
            "dig +short {} 2>/dev/null || getent hosts {}",
            shq(&h),
            shq(&h)
        ),
        format!("Looks up the address of {h}."),
    )
}

fn build_speed_test(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "curl -o /dev/null -s -w 'download: %{speed_download} B/s  (%{time_total}s)\\n' 'https://speed.cloudflare.com/__down?bytes=10000000'",
        "Downloads 10 MB from Cloudflare to measure your speed.",
    )
}

fn build_download_url(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let u = url(caps, "url")?;
    done(
        format!(
            "command -v wget >/dev/null && wget -c -- {} || curl -LO -- {}",
            shq(&u),
            shq(&u)
        ),
        format!("Downloads {u} into this folder."),
    )
}

// ── power & session ───────────────────────────────────────────────────────

fn build_shutdown_in(ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let minutes = duration(caps, "duration")?;
    let restart = {
        let raw = ctx.raw.to_lowercase();
        raw.contains("restart") || raw.contains("reboot")
    };
    let flag = if restart { "-r" } else { "-h" };
    done(
        format!("shutdown {flag} +{minutes}"),
        format!(
            "{} in {minutes} minute(s). Use `shutdown -c` to cancel.",
            if restart {
                "Restarts the computer"
            } else {
                "Shuts the computer down"
            }
        ),
    )
}

fn build_cancel_shutdown(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("shutdown -c", "Cancels a scheduled shutdown or restart.")
}

fn build_shutdown(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("systemctl poweroff", "Shuts the computer down.")
}

fn build_reboot(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("systemctl reboot", "Restarts the computer.")
}

fn build_suspend(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("systemctl suspend", "Puts the computer to sleep.")
}

fn build_lock_screen(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "loginctl lock-session 2>/dev/null || xdg-screensaver lock",
        "Locks the screen.",
    )
}

fn build_logout(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "gnome-session-quit --logout --no-prompt 2>/dev/null || loginctl terminate-session \"$XDG_SESSION_ID\"",
        "Logs you out of this session.",
    )
}

// ── system info ───────────────────────────────────────────────────────────

fn build_battery(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "upower -i \"$(upower -e | grep -m1 BAT)\" 2>/dev/null | grep -E 'state|percentage|time to empty' || cat /sys/class/power_supply/BAT*/capacity",
        "Shows the battery level.",
    )
}

fn build_about(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "if command -v fastfetch >/dev/null 2>&1; then fastfetch; elif command -v neofetch >/dev/null 2>&1; then neofetch; else uname -a; echo; grep PRETTY_NAME /etc/os-release; echo; lscpu | grep -E 'Model name|CPU\\(s\\)|Architecture'; echo; free -h; fi",
        "Shows what this computer is.",
    )
}

fn build_cpu_info(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("lscpu", "Shows processor details.")
}

fn build_gpu_info(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "lspci | grep -Ei 'vga|3d|display'",
        "Shows the graphics card.",
    )
}

fn build_temperature(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "sensors 2>/dev/null | grep -E 'Core|Package|temp1' || cat /sys/class/thermal/thermal_zone*/temp 2>/dev/null",
        "Shows the current temperatures.",
    )
}

fn build_uptime(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "uptime -p 2>/dev/null || uptime",
        "Shows how long this machine has been on.",
    )
}

fn build_datetime(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("date", "Shows the current date and time.")
}

fn build_whoami(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("whoami; hostname", "Shows your user name and host.")
}

fn build_memory_total(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "free -h",
        "Shows how much memory you have and how much is free.",
    )
}

fn build_kernel_version(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("uname -r", "Shows the running kernel version.")
}

fn build_hostname(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("hostname", "Shows this machine's name.")
}

fn build_mounted_drives(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "lsblk -f",
        "Lists disks, their filesystems and mount points.",
    )
}

fn build_who_logged_in(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("who", "Lists users logged in right now.")
}

fn build_env_path(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "echo \"$PATH\"",
        "Shows the directories searched for commands.",
    )
}

fn build_shell_info(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "echo \"$SHELL\"; \"$SHELL\" --version 2>/dev/null | head -1",
        "Shows your login shell and its version.",
    )
}

// ── services ──────────────────────────────────────────────────────────────

fn build_svc_status(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let s = service(caps, "service")?;
    done(
        format!("systemctl status {} --no-pager -l", shq(&s)),
        format!("Shows the status of {s}."),
    )
}

fn build_svc_restart(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let s = service(caps, "service")?;
    done(
        format!("sudo systemctl restart {}", shq(&s)),
        format!("Restarts the {s} service."),
    )
}

fn build_svc_start(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let s = service(caps, "service")?;
    done(
        format!("sudo systemctl start {}", shq(&s)),
        format!("Starts the {s} service."),
    )
}

fn build_svc_stop(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let s = service(caps, "service")?;
    done(
        format!("sudo systemctl stop {}", shq(&s)),
        format!("Stops the {s} service."),
    )
}

fn build_svc_enable(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let s = service(caps, "service")?;
    done(
        format!("sudo systemctl enable --now {}", shq(&s)),
        format!("Starts {s} now and at every boot."),
    )
}

fn build_svc_disable(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let s = service(caps, "service")?;
    done(
        format!("sudo systemctl disable --now {}", shq(&s)),
        format!("Stops {s} and keeps it off at boot."),
    )
}

fn build_failed_services(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "systemctl --failed --no-pager",
        "Lists services that failed to start.",
    )
}

fn build_list_services(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "systemctl list-units --type=service --state=running --no-pager 2>/dev/null || service --status-all 2>/dev/null",
        "Lists running services.",
    )
}

fn build_system_logs(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "journalctl -n 50 --no-pager 2>/dev/null || tail -50 /var/log/syslog 2>/dev/null",
        "Shows the most recent system log lines.",
    )
}

fn build_journal(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let s = service(caps, "service")?;
    done(
        format!("journalctl -u {} -n 100 --no-pager -e", shq(&s)),
        format!("Shows recent log lines for {s}."),
    )
}

// ── media & ui ────────────────────────────────────────────────────────────

fn build_volume_up(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "pactl set-sink-volume @DEFAULT_SINK@ +5% 2>/dev/null || amixer -q sset Master 5%+",
        "Turns the volume up a little.",
    )
}

fn build_volume_down(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "pactl set-sink-volume @DEFAULT_SINK@ -5% 2>/dev/null || amixer -q sset Master 5%-",
        "Turns the volume down a little.",
    )
}

fn build_mute(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "pactl set-sink-mute @DEFAULT_SINK@ toggle 2>/dev/null || amixer -q sset Master toggle",
        "Toggles mute.",
    )
}

fn build_brightness_up(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "command -v brightnessctl >/dev/null && brightnessctl set 10%+ || xdotool key XF86MonBrightnessUp",
        "Turns the screen brightness up.",
    )
}

fn build_brightness_down(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "command -v brightnessctl >/dev/null && brightnessctl set 10%- || xdotool key XF86MonBrightnessDown",
        "Turns the screen brightness down.",
    )
}

fn build_screenshot(ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    let tool = crate::sysinfo::screenshot_tool(ctx.env.session, &ctx.env.desktop);
    let command = match tool {
        Some(tool) => {
            let invoke = match tool {
                "grim" => "grim \"$f\"",
                "spectacle" => "spectacle -b -o \"$f\"",
                "gnome-screenshot" => "gnome-screenshot -f \"$f\"",
                "scrot" => "scrot \"$f\"",
                "maim" => "maim \"$f\"",
                _ => "echo 'no screenshot tool found'",
            };
            format!("mkdir -p ~/Pictures; f=~/Pictures/screenshot-$(date +%F-%H%M%S).png; {invoke}")
        }
        None => "echo 'no screenshot tool found'".to_string(),
    };
    done(command, "Takes a screenshot and saves it in ~/Pictures.")
}

// ── git ───────────────────────────────────────────────────────────────────

fn build_git_status(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "git status -sb",
        "Shows what changed in this git repository.",
    )
}

fn build_git_pull(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "git pull --rebase",
        "Pulls the latest changes for this repository.",
    )
}

fn build_git_push(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("git push", "Pushes your commits to the remote.")
}

fn build_git_push_code(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "git add -A && git commit -m \"update\" && git push",
        "Stages everything, commits it and pushes.",
    )
}

fn build_git_commit(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let msg = text(caps, "query").unwrap_or_else(|| "update".into());
    done(
        format!("git add -A && git commit -m {}", shq(&msg)),
        format!("Commits all changes with the message “{msg}”."),
    )
}

fn build_git_log(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "git log --oneline --graph -20",
        "Shows the last 20 commits.",
    )
}

fn build_git_diff(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("git diff", "Shows your uncommitted changes.")
}

fn build_git_branches(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("git branch -a", "Lists local and remote branches.")
}

fn build_git_stash(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("git stash", "Stashes your uncommitted changes.")
}

fn build_git_undo(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done(
        "git reset --soft HEAD~1",
        "Undoes the last commit but keeps the changes.",
    )
}

fn build_git_add(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("git add -A", "Stages all changes.")
}

fn build_git_init(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("git init", "Creates a new git repository here.")
}

fn build_git_clone(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let u = url(caps, "url")?;
    done(format!("git clone {}", shq(&u)), format!("Clones {u}."))
}

// ── docker & misc ────────────────────────────────────────────────────────

fn build_docker_containers(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("docker ps -a", "Lists docker containers.")
}

fn build_docker_images(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("docker images", "Lists docker images.")
}

fn build_docker_prune(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("docker system prune -af", "Removes unused docker data.")
}

fn build_docker_logs(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let c = text(caps, "query")?;
    done(
        format!("docker logs --tail 100 {}", shq(&c)),
        format!("Shows the last 100 log lines of container {c}."),
    )
}

fn build_cron_list(_ctx: &MatchCtx, _caps: &Captures) -> Option<Built> {
    done("crontab -l", "Lists your scheduled cron jobs.")
}

// ── code generation ──────────────────────────────────────────────────────

const PY_TEMPLATE: &str = "#!/usr/bin/env python3\n\"\"\"Starter script generated by tumi.\"\"\"\n\n\ndef main() -> None:\n    print(\"hello from tumi\")\n\n\nif __name__ == \"__main__\":\n    main();";

const BASH_TEMPLATE: &str = "#!/usr/bin/env bash\nset -euo pipefail\n\nmain() {\n  echo \"hello from tumi\"\n}\n\nmain \"$@\";";

const JS_TEMPLATE: &str = "#!/usr/bin/env node\n// Starter script generated by tumi.\nfunction main() {\n  console.log(\"hello from tumi\");\n}\n\nmain();";

const RUST_TEMPLATE: &str =
    "// Starter program generated by tumi.\nfn main() {\n    println!(\"hello from tumi\");\n}";

const GO_TEMPLATE: &str = "// Starter program generated by tumi.\npackage main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"hello from tumi\")\n}";

fn build_codegen(_ctx: &MatchCtx, caps: &Captures) -> Option<Built> {
    let language = lang(caps, "lang")?;
    let query = text(caps, "query").unwrap_or_default();
    let (ext, template, comment) = match language.as_str() {
        "python" => ("py", PY_TEMPLATE, "#"),
        "bash" => ("sh", BASH_TEMPLATE, "#"),
        "javascript" => ("js", JS_TEMPLATE, "//"),
        "rust" => ("rs", RUST_TEMPLATE, "//"),
        "go" => ("go", GO_TEMPLATE, "//"),
        _ => return None,
    };
    let file = format!("script.{ext}");
    let todo = if query.is_empty() {
        String::new()
    } else {
        format!("{comment} TODO: {query}\n")
    };
    done(
        format!("cat > {file} <<'TUMI_EOF'\n{todo}{template}\nTUMI_EOF\nchmod +x {file}"),
        format!("Writes a starter {language} script to {file}."),
    )
}

#[cfg(test)]
mod tests {
    use crate::engine::{resolve, Env};

    fn env() -> Env {
        Env::fake()
    }

    fn cmd(request: &str) -> String {
        resolve(request, &env())
            .map(|m| m.command)
            .unwrap_or_default()
    }

    #[test]
    fn installs_with_slang() {
        let c = cmd("yo pls grab vlc and gimp");
        assert!(c.contains("apt-get install"), "{c}");
        assert!(c.contains("vlc") && c.contains("gimp"), "{c}");
    }

    #[test]
    fn finds_pdfs_by_size() {
        let c = cmd("find pdfs bigger than 5mb in downloads");
        assert!(c.contains("find /home/sam/Downloads"), "{c}");
        assert!(c.contains("*.pdf"), "{c}");
        assert!(c.contains("-size +5M"), "{c}");
    }

    #[test]
    fn tails_lines() {
        let c = cmd("last 20 lines of log.txt");
        assert!(c.contains("tail -n 20"), "{c}");
    }

    #[test]
    fn deletes_a_path() {
        let c = cmd("delete notes.txt");
        assert!(c.contains("notes.txt"), "{c}");
        assert!(
            c.contains("gio trash") || c.contains("trash-put") || c.contains("rm -rf"),
            "{c}"
        );
    }

    #[test]
    fn kills_apps() {
        let c = cmd("kill firefox");
        assert!(c.contains("pkill"), "{c}");
    }

    #[test]
    fn generates_code() {
        let c = cmd("make a python script");
        assert!(c.contains("script.py"), "{c}");
        assert!(c.contains("TUMI_EOF"), "{c}");
    }

    #[test]
    fn restarts_services() {
        let c = cmd("restart the ssh service");
        assert!(c.contains("systemctl restart"), "{c}");
        assert!(c.contains("sshd"), "{c}");
    }

    #[test]
    fn natural_phrasings_still_match() {
        for (request, expected) in [
            ("my laptop is slow", "ps aux"),
            ("why is everything lagging", "ps aux"),
            ("what is eating all my memory", "ps aux"),
            ("is port 8080 open", ":8080"),
            ("what is listening on port 8080", ":8080"),
            ("how full is my disk", "df -h"),
            ("what is taking up so much space", "du -h"),
            ("what files are big", "find"),
            ("find the biggest files in downloads", "/home/sam/Downloads"),
            ("do i have any pdf files", "*.pdf"),
            ("where did i put notes.txt", "notes.txt"),
            ("search log.txt for error", "grep"),
            ("how many lines does log.txt have", "wc -l"),
            ("copy notes.txt into documents", "cp"),
            ("create a directory named stuff", "mkdir"),
            ("show my ip", "curl"),
            ("what wifi am i on", "wifi"),
            ("what is my shell", "$SHELL"),
            ("rename notes.txt as todo.txt", "mv"),
            ("delete the file notes.txt", "notes.txt"),
            ("commit this", "git commit"),
            ("pull the latest changes", "git pull"),
            ("what branches do i have", "git branch"),
            ("is firefox running", "pgrep"),
        ] {
            let c = cmd(request);
            assert!(!c.is_empty(), "no match for: {request}");
            assert!(c.contains(expected), "{request}: expected {expected} in {c}");
        }
    }
}
