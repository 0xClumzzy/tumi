//! Small helpers for the machine tumi runs on. Everything uses the standard
//! library only, so the binary stays dependency-free and portable.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// The package manager family we detected for this distro.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    Apk,
}

impl PackageManager {
    /// Detect the package manager from `/etc/os-release`, falling back to
    /// which binaries exist on `PATH`.
    pub fn detect() -> Self {
        let os_release = fs::read_to_string("/etc/os-release").unwrap_or_default();
        let lower = os_release.to_ascii_lowercase();
        let id_line = lower
            .lines()
            .find(|l| l.starts_with("id=") || l.starts_with("id_like="))
            .unwrap_or("");

        if id_line.contains("debian")
            || id_line.contains("ubuntu")
            || id_line.contains("mint")
            || id_line.contains("pop")
            || id_line.contains("kali")
            || lower.contains("id=debian")
        {
            return PackageManager::Apt;
        }
        if id_line.contains("fedora") || id_line.contains("rhel") || id_line.contains("centos") {
            return PackageManager::Dnf;
        }
        if id_line.contains("arch") || id_line.contains("manjaro") || id_line.contains("endeavour")
        {
            return PackageManager::Pacman;
        }
        if id_line.contains("suse") {
            return PackageManager::Zypper;
        }
        if id_line.contains("alpine") {
            return PackageManager::Apk;
        }

        // Fall back to whichever binary is actually present.
        if has_command("apt-get") {
            PackageManager::Apt
        } else if has_command("dnf") {
            PackageManager::Dnf
        } else if has_command("pacman") {
            PackageManager::Pacman
        } else if has_command("zypper") {
            PackageManager::Zypper
        } else if has_command("apk") {
            PackageManager::Apk
        } else {
            PackageManager::Apt
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            PackageManager::Apt => "apt",
            PackageManager::Dnf => "dnf",
            PackageManager::Pacman => "pacman",
            PackageManager::Zypper => "zypper",
            PackageManager::Apk => "apk",
        }
    }

    pub fn install(self, packages: &[String]) -> String {
        let list = packages.join(" ");
        match self {
            PackageManager::Apt => format!("sudo apt-get install -y {list}"),
            PackageManager::Dnf => format!("sudo dnf install -y {list}"),
            PackageManager::Pacman => format!("sudo pacman -S --noconfirm {list}"),
            PackageManager::Zypper => format!("sudo zypper install -y {list}"),
            PackageManager::Apk => format!("sudo apk add {list}"),
        }
    }

    pub fn remove(self, packages: &[String]) -> String {
        let list = packages.join(" ");
        match self {
            PackageManager::Apt => format!("sudo apt-get remove -y {list}"),
            PackageManager::Dnf => format!("sudo dnf remove -y {list}"),
            PackageManager::Pacman => format!("sudo pacman -Rns --noconfirm {list}"),
            PackageManager::Zypper => format!("sudo zypper remove -y {list}"),
            PackageManager::Apk => format!("sudo apk del {list}"),
        }
    }

    pub fn update_all(self) -> String {
        match self {
            PackageManager::Apt => "sudo apt-get update && sudo apt-get upgrade -y".into(),
            PackageManager::Dnf => "sudo dnf upgrade -y".into(),
            PackageManager::Pacman => "sudo pacman -Syu --noconfirm".into(),
            PackageManager::Zypper => "sudo zypper update -y".into(),
            PackageManager::Apk => "sudo apk upgrade".into(),
        }
    }

    pub fn search(self, query: &str) -> String {
        let q = crate::util::shq(query);
        match self {
            PackageManager::Apt => format!("apt-cache search {q}"),
            PackageManager::Dnf => format!("dnf search {q}"),
            PackageManager::Pacman => format!("pacman -Ss {q}"),
            PackageManager::Zypper => format!("zypper search {q}"),
            PackageManager::Apk => format!("apk search {q}"),
        }
    }

    pub fn info(self, package: &str) -> String {
        let p = crate::util::shq(package);
        match self {
            PackageManager::Apt => format!("apt-cache show {p}"),
            PackageManager::Dnf => format!("dnf info {p}"),
            PackageManager::Pacman => format!("pacman -Si {p}"),
            PackageManager::Zypper => format!("zypper info {p}"),
            PackageManager::Apk => format!("apk info {p}"),
        }
    }

    pub fn list_installed(self) -> String {
        match self {
            PackageManager::Apt => "apt list --installed".into(),
            PackageManager::Dnf => "dnf list installed".into(),
            PackageManager::Pacman => "pacman -Q".into(),
            PackageManager::Zypper => "zypper packages --installed-only".into(),
            PackageManager::Apk => "apk list --installed".into(),
        }
    }

    pub fn clean(self) -> String {
        match self {
            PackageManager::Apt => "sudo apt-get autoremove -y && sudo apt-get clean".into(),
            PackageManager::Dnf => "sudo dnf autoremove -y".into(),
            PackageManager::Pacman => "sudo pacman -Sc --noconfirm".into(),
            PackageManager::Zypper => "sudo zypper clean -a".into(),
            PackageManager::Apk => "sudo apk cache clean".into(),
        }
    }
}

/// Home directory from `$HOME`.
pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Current working directory.
pub fn cwd() -> PathBuf {
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Is `cmd` somewhere on `PATH`?
pub fn has_command(cmd: &str) -> bool {
    if cmd.contains('/') {
        return Path::new(cmd).exists();
    }
    match env::var_os("PATH") {
        Some(paths) => env::split_paths(&paths).any(|dir| {
            let candidate = dir.join(cmd);
            candidate.is_file()
        }),
        None => false,
    }
}

/// The user's shell, preferring bash when available.
pub fn shell() -> String {
    if let Some(s) = env::var_os("SHELL") {
        let s = s.to_string_lossy().to_string();
        if s.ends_with("bash") || s.ends_with("zsh") || s.ends_with("sh") {
            return s;
        }
    }
    if has_command("bash") {
        "bash".into()
    } else {
        "sh".into()
    }
}

/// Can we move deleted files to the trash instead of shredding them?
pub fn trash_available() -> bool {
    has_command("gio") || has_command("trash-put")
}

/// The command that moves `path` to the trash.
pub fn trash_command(path: &str) -> String {
    if has_command("trash-put") {
        format!("trash-put -- {path}")
    } else {
        format!("gio trash -- {path}")
    }
}

// ── environment awareness ──────────────────────────────────────────────────

/// What kind of display session we are in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Session {
    Wayland,
    X11,
    Tty,
}

impl Session {
    pub fn name(self) -> &'static str {
        match self {
            Session::Wayland => "wayland",
            Session::X11 => "x11",
            Session::Tty => "tty",
        }
    }
}

pub fn session() -> Session {
    if env::var_os("WAYLAND_DISPLAY").is_some() {
        Session::Wayland
    } else if env::var_os("DISPLAY").is_some() {
        Session::X11
    } else {
        Session::Tty
    }
}

/// Lowercased desktop name, e.g. "kde", "gnome" or "sway".
pub fn desktop() -> String {
    env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| env::var("XDG_SESSION_DESKTOP"))
        .or_else(|_| env::var("DESKTOP_SESSION"))
        .map(|d| d.to_lowercase())
        .unwrap_or_default()
}

pub fn shell_name() -> String {
    env::var("SHELL")
        .ok()
        .and_then(|s| s.rsplit('/').next().map(|x| x.to_string()))
        .unwrap_or_else(|| "sh".into())
}

/// Pretty distro name from `/etc/os-release`.
pub fn os_name() -> String {
    let text = fs::read_to_string("/etc/os-release").unwrap_or_default();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("PRETTY_NAME=") {
            return name.trim_matches('"').to_string();
        }
    }
    "Linux".into()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjectKind {
    Rust,
    Node,
    Python,
    Go,
    Ruby,
    Java,
    Php,
    CMake,
    Make,
}

impl ProjectKind {
    pub fn name(self) -> &'static str {
        match self {
            ProjectKind::Rust => "Rust",
            ProjectKind::Node => "Node",
            ProjectKind::Python => "Python",
            ProjectKind::Go => "Go",
            ProjectKind::Ruby => "Ruby",
            ProjectKind::Java => "Java",
            ProjectKind::Php => "PHP",
            ProjectKind::CMake => "CMake",
            ProjectKind::Make => "Make",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub kind: ProjectKind,
    pub root: PathBuf,
}

const PROJECT_MARKERS: &[(&str, ProjectKind)] = &[
    ("Cargo.toml", ProjectKind::Rust),
    ("package.json", ProjectKind::Node),
    ("pyproject.toml", ProjectKind::Python),
    ("setup.py", ProjectKind::Python),
    ("requirements.txt", ProjectKind::Python),
    ("go.mod", ProjectKind::Go),
    ("Gemfile", ProjectKind::Ruby),
    ("pom.xml", ProjectKind::Java),
    ("build.gradle", ProjectKind::Java),
    ("build.gradle.kts", ProjectKind::Java),
    ("composer.json", ProjectKind::Php),
    ("CMakeLists.txt", ProjectKind::CMake),
    ("Makefile", ProjectKind::Make),
];

/// Walk up from `start` until a known project marker is found.
pub fn detect_project(start: &Path) -> Option<Project> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        for (marker, kind) in PROJECT_MARKERS {
            if d.join(marker).exists() {
                return Some(Project {
                    kind: *kind,
                    root: d.to_path_buf(),
                });
            }
        }
        dir = d.parent();
    }
    None
}

/// Find a docker compose file above `start`.
pub fn detect_compose(start: &Path) -> Option<PathBuf> {
    const NAMES: &[&str] = &[
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yml",
        "compose.yaml",
    ];
    let mut dir = Some(start);
    while let Some(d) = dir {
        for name in NAMES {
            let candidate = d.join(name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
        dir = d.parent();
    }
    None
}

/// Current git branch, read straight from `.git/HEAD` (no subprocess).
pub fn git_branch(start: &Path) -> Option<String> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        let dot_git = d.join(".git");
        let git_dir = if dot_git.is_dir() {
            Some(dot_git)
        } else if dot_git.is_file() {
            fs::read_to_string(&dot_git).ok().and_then(|text| {
                let path = text.trim().strip_prefix("gitdir:")?.trim().to_string();
                Some(if Path::new(&path).is_absolute() {
                    PathBuf::from(path)
                } else {
                    d.join(path)
                })
            })
        } else {
            None
        };
        if let Some(git_dir) = git_dir {
            let head = fs::read_to_string(git_dir.join("HEAD")).ok()?;
            let head = head.trim();
            if let Some(branch) = head.strip_prefix("ref: refs/heads/") {
                return Some(branch.to_string());
            }
            return Some(head.chars().take(7).collect());
        }
        dir = d.parent();
    }
    None
}

/// First command from the list that exists on PATH.
pub fn first_available(candidates: &[&'static str]) -> Option<&'static str> {
    candidates.iter().copied().find(|c| has_command(c))
}

/// Best screenshot tool for this session and desktop.
pub fn screenshot_tool(session: Session, desktop: &str) -> Option<&'static str> {
    let candidates: &[&'static str] = match (session, desktop) {
        (Session::Wayland, d)
            if d.contains("sway") || d.contains("hyprland") || d.contains("wlroots") =>
        {
            &["grim", "gnome-screenshot", "spectacle"]
        }
        (Session::Wayland, d) if d.contains("kde") => &["spectacle", "grim", "gnome-screenshot"],
        (Session::Wayland, _) => &["gnome-screenshot", "grim", "spectacle"],
        (Session::X11, d) if d.contains("kde") => {
            &["spectacle", "scrot", "maim", "gnome-screenshot"]
        }
        (Session::X11, _) => &["scrot", "maim", "gnome-screenshot", "spectacle"],
        (Session::Tty, _) => &[],
    };
    first_available(candidates)
}

pub fn audio_tool() -> Option<&'static str> {
    first_available(&["wpctl", "pactl", "amixer"])
}

pub fn clipboard_tool(session: Session) -> Option<&'static str> {
    match session {
        Session::Wayland => first_available(&["wl-copy", "xclip", "xsel"]),
        _ => first_available(&["xclip", "xsel", "wl-copy"]),
    }
}

/// Where we keep config and history.
pub fn config_dir() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"))
        .join("tumi")
}

pub fn data_dir() -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".local/share"))
        .join("tumi")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("tumi-sysinfo-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn project_detection_walks_up() {
        let dir = temp("project");
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::write(dir.join("Cargo.toml"), "[package]").unwrap();
        let project = detect_project(&dir.join("a/b")).unwrap();
        assert_eq!(project.kind, ProjectKind::Rust);
        assert_eq!(project.root, dir);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn git_branch_reads_head() {
        let dir = temp("branch");
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(git_branch(&dir), Some("main".to_string()));
        fs::write(dir.join(".git/HEAD"), "abc123456789\n").unwrap();
        assert_eq!(git_branch(&dir), Some("abc1234".to_string()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn compose_file_is_found() {
        let dir = temp("compose");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("compose.yml"), "services: {}").unwrap();
        assert_eq!(
            detect_compose(&dir.join("sub")),
            Some(dir.join("compose.yml"))
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn session_names() {
        assert_eq!(Session::Wayland.name(), "wayland");
        assert_eq!(Session::X11.name(), "x11");
        assert_eq!(Session::Tty.name(), "tty");
    }

    #[test]
    fn screenshot_preference_follows_desktop() {
        // Only checks that the function is callable and returns a known tool
        // when one exists; the exact result depends on what is installed.
        let tool = screenshot_tool(Session::Tty, "kde");
        assert_eq!(tool, None);
    }
}
