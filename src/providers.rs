use anyhow::Result;
use std::process::{Command, Stdio};

pub trait Provider {
    fn name(&self) -> &str;
    fn available(&self) -> bool;
    // Install/list currently run through manifest command strings in the TUI/CLI,
    // but the shims stay for scripted/package-name driven flows.
    #[allow(dead_code)]
    fn install(&self, pkg: &str) -> Result<()>;
    fn uninstall(&self, pkg: &str) -> Result<()>;
    fn update(&self, pkg: &str) -> Result<()>;
    #[allow(dead_code)]
    fn list_installed(&self) -> Result<Vec<String>>;
}

pub struct BrewProvider;

impl Provider for BrewProvider {
    fn name(&self) -> &str { "brew" }

    fn available(&self) -> bool {
        which("brew")
    }

    fn install(&self, pkg: &str) -> Result<()> {
        run("brew", &["install", pkg])
    }

    fn uninstall(&self, pkg: &str) -> Result<()> {
        run("brew", &["uninstall", pkg])
    }

    fn update(&self, pkg: &str) -> Result<()> {
        run("brew", &["upgrade", pkg])
    }

    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("brew").arg("list").output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(stdout.lines().map(|s| s.trim().to_string()).collect())
    }
}

pub struct AptProvider;

impl Provider for AptProvider {
    fn name(&self) -> &str { "apt" }

    fn available(&self) -> bool {
        which("apt-get")
    }

    fn install(&self, pkg: &str) -> Result<()> {
        run("sudo", &["apt-get", "install", "-y", pkg])
    }

    fn uninstall(&self, pkg: &str) -> Result<()> {
        run("sudo", &["apt-get", "remove", "-y", pkg])
    }

    fn update(&self, pkg: &str) -> Result<()> {
        run("sudo", &["apt-get", "install", "--only-upgrade", "-y", pkg])
    }

    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("apt").arg("list").arg("--installed").output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(stdout.lines()
            .skip(1)
            .filter_map(|l| l.split('/').next().map(String::from))
            .collect())
    }
}

pub struct CargoProvider;

impl Provider for CargoProvider {
    fn name(&self) -> &str { "cargo" }

    fn available(&self) -> bool {
        which("cargo")
    }

    fn install(&self, pkg: &str) -> Result<()> {
        run("cargo", &["install", pkg])
    }

    fn uninstall(&self, pkg: &str) -> Result<()> {
        run("cargo", &["uninstall", pkg])
    }

    fn update(&self, pkg: &str) -> Result<()> {
        run("cargo", &["install", "--force", pkg])
    }

    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("cargo").arg("install").arg("--list").output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(stdout.lines()
            .filter_map(|l| l.split_whitespace().next().map(String::from))
            .collect())
    }
}

pub struct PipProvider;

impl PipProvider {
    fn pip_cmd(&self) -> &str {
        if which("pip3") { "pip3" } else { "pip" }
    }
}

impl Provider for PipProvider {
    fn name(&self) -> &str { "pip" }

    fn available(&self) -> bool {
        which("pip3") || which("pip")
    }

    fn install(&self, pkg: &str) -> Result<()> {
        run(self.pip_cmd(), &["install", pkg])
    }

    fn uninstall(&self, pkg: &str) -> Result<()> {
        run(self.pip_cmd(), &["uninstall", "-y", pkg])
    }

    fn update(&self, pkg: &str) -> Result<()> {
        run(self.pip_cmd(), &["install", "--upgrade", pkg])
    }

    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new(self.pip_cmd()).arg("list").arg("--format=columns").output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(stdout.lines().skip(2).filter_map(|l| {
            l.split_whitespace().next().map(String::from)
        }).collect())
    }
}

pub struct NpmProvider;

impl Provider for NpmProvider {
    fn name(&self) -> &str { "npm" }

    fn available(&self) -> bool {
        which("npm")
    }

    fn install(&self, pkg: &str) -> Result<()> {
        run("npm", &["install", "-g", pkg])
    }

    fn uninstall(&self, pkg: &str) -> Result<()> {
        run("npm", &["uninstall", "-g", pkg])
    }

    fn update(&self, pkg: &str) -> Result<()> {
        run("npm", &["update", "-g", pkg])
    }

    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("npm").arg("list").arg("-g").arg("--depth=0").output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(stdout.lines().skip(1).filter_map(|l| {
            l.split_whitespace().next().map(|s| s.trim_end_matches(':').to_string())
        }).collect())
    }
}

pub struct GoProvider;

impl Provider for GoProvider {
    fn name(&self) -> &str { "go" }

    fn available(&self) -> bool {
        which("go")
    }

    fn install(&self, pkg: &str) -> Result<()> {
        run("go", &["install", pkg])
    }

    fn uninstall(&self, _pkg: &str) -> Result<()> {
        // go install has no uninstall; user must rm $GOPATH/bin/<name>
        anyhow::bail!("go does not support uninstall via CLI. Remove the binary manually from $GOPATH/bin")
    }

    fn update(&self, pkg: &str) -> Result<()> {
        // re-installing with @latest updates
        run("go", &["install", &format!("{}@latest", pkg)])
    }

    fn list_installed(&self) -> Result<Vec<String>> {
        // go install --list is not a thing; check $GOPATH/bin or $HOME/go/bin
        let gopath = std::env::var("GOPATH").unwrap_or_else(|_| {
            format!("{}/go", std::env::var("HOME").unwrap_or_default())
        });
        let bin = format!("{}/bin", gopath);
        let mut apps = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&bin) {
            for entry in entries.flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    apps.push(name);
                }
            }
        }
        Ok(apps)
    }
}

pub struct PacmanProvider;

impl Provider for PacmanProvider {
    fn name(&self) -> &str { "pacman" }
    fn available(&self) -> bool { which("pacman") }
    fn install(&self, pkg: &str) -> Result<()> { run("sudo", &["pacman", "-S", "--noconfirm", pkg]) }
    fn uninstall(&self, pkg: &str) -> Result<()> { run("sudo", &["pacman", "-R", "--noconfirm", pkg]) }
    fn update(&self, pkg: &str) -> Result<()> { run("sudo", &["pacman", "-S", "--noconfirm", pkg]) }
    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("pacman").args(["-Q"]).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.split_whitespace().next().map(String::from)).collect())
    }
}

pub struct DnfProvider;

impl Provider for DnfProvider {
    fn name(&self) -> &str { "dnf" }
    fn available(&self) -> bool { which("dnf") }
    fn install(&self, pkg: &str) -> Result<()> { run("sudo", &["dnf", "install", "-y", pkg]) }
    fn uninstall(&self, pkg: &str) -> Result<()> { run("sudo", &["dnf", "remove", "-y", pkg]) }
    fn update(&self, pkg: &str) -> Result<()> { run("sudo", &["dnf", "update", "-y", pkg]) }
    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("dnf").args(["list", "--installed"]).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).lines().skip(1).filter_map(|l| l.split('.').next().map(String::from)).collect())
    }
}

pub struct SnapProvider;

impl Provider for SnapProvider {
    fn name(&self) -> &str { "snap" }
    fn available(&self) -> bool { which("snap") }
    fn install(&self, pkg: &str) -> Result<()> { run("snap", &["install", pkg]) }
    fn uninstall(&self, pkg: &str) -> Result<()> { run("snap", &["remove", pkg]) }
    fn update(&self, pkg: &str) -> Result<()> { run("snap", &["refresh", pkg]) }
    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("snap").args(["list"]).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).lines().skip(1).filter_map(|l| l.split_whitespace().next().map(String::from)).collect())
    }
}

pub struct FlatpakProvider;

impl Provider for FlatpakProvider {
    fn name(&self) -> &str { "flatpak" }
    fn available(&self) -> bool { which("flatpak") }
    fn install(&self, pkg: &str) -> Result<()> { run("flatpak", &["install", "-y", pkg]) }
    fn uninstall(&self, pkg: &str) -> Result<()> { run("flatpak", &["uninstall", "-y", pkg]) }
    fn update(&self, pkg: &str) -> Result<()> { run("flatpak", &["update", "-y", pkg]) }
    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("flatpak").args(["list", "--columns=application"]).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).lines().skip(1).map(|s| s.trim().to_string()).collect())
    }
}

pub struct WingetProvider;

impl Provider for WingetProvider {
    fn name(&self) -> &str { "winget" }
    fn available(&self) -> bool { which("winget") }
    fn install(&self, pkg: &str) -> Result<()> { run("winget", &["install", "--silent", pkg]) }
    fn uninstall(&self, pkg: &str) -> Result<()> { run("winget", &["uninstall", "--silent", pkg]) }
    fn update(&self, pkg: &str) -> Result<()> { run("winget", &["upgrade", "--silent", pkg]) }
    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("winget").args(["list"]).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).lines().skip(2).filter_map(|l| l.split_whitespace().next().map(String::from)).collect())
    }
}

pub struct ChocoProvider;

impl Provider for ChocoProvider {
    fn name(&self) -> &str { "choco" }
    fn available(&self) -> bool { which("choco") }
    fn install(&self, pkg: &str) -> Result<()> { run("choco", &["install", "-y", pkg]) }
    fn uninstall(&self, pkg: &str) -> Result<()> { run("choco", &["uninstall", "-y", pkg]) }
    fn update(&self, pkg: &str) -> Result<()> { run("choco", &["upgrade", "-y", pkg]) }
    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("choco").args(["list"]).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).lines().skip(1).filter_map(|l| l.split_whitespace().next().map(String::from)).collect())
    }
}

pub fn detect_providers(priority: Option<&[String]>) -> Vec<Box<dyn Provider>> {
    let candidates: Vec<Box<dyn Provider>> = vec![
        Box::new(BrewProvider) as Box<dyn Provider>,
        Box::new(AptProvider) as Box<dyn Provider>,
        Box::new(PacmanProvider) as Box<dyn Provider>,
        Box::new(DnfProvider) as Box<dyn Provider>,
        Box::new(SnapProvider) as Box<dyn Provider>,
        Box::new(FlatpakProvider) as Box<dyn Provider>,
        Box::new(CargoProvider) as Box<dyn Provider>,
        Box::new(PipProvider) as Box<dyn Provider>,
        Box::new(NpmProvider) as Box<dyn Provider>,
        Box::new(GoProvider) as Box<dyn Provider>,
        Box::new(WingetProvider) as Box<dyn Provider>,
        Box::new(ChocoProvider) as Box<dyn Provider>,
    ];
    let mut available: Vec<Box<dyn Provider>> = candidates.into_iter().filter(|p| p.available()).collect();
    if let Some(order) = priority {
        available.sort_by(|a, b| {
            let ai = order.iter().position(|s| s == a.name()).unwrap_or(usize::MAX);
            let bi = order.iter().position(|s| s == b.name()).unwrap_or(usize::MAX);
            ai.cmp(&bi)
        });
    }
    available
}

/// Probe every known provider and report availability plus a short version line.
/// Used by `tui-store doctor`.
pub fn doctor_report() -> Vec<(&'static str, bool, Option<String>)> {
    let probes: &[(&str, &[&str])] = &[
        ("brew", &["--version"]),
        ("apt-get", &["--version"]),
        ("pacman", &["--version"]),
        ("dnf", &["--version"]),
        ("snap", &["--version"]),
        ("flatpak", &["--version"]),
        ("cargo", &["--version"]),
        ("pip3", &["--version"]),
        ("npm", &["--version"]),
        ("go", &["version"]),
        ("winget", &["--version"]),
        ("choco", &["--version"]),
    ];
    probes
        .iter()
        .map(|(cmd, args)| {
            let available = which(cmd);
            let version = if available { probe_version(cmd, args) } else { None };
            (*cmd, available, version)
        })
        .collect()
}

/// Best-effort version probe with a 5s cap so doctor never hangs on a slow manager.
fn probe_version(cmd: &str, args: &[&str]) -> Option<String> {
    let (program, prefix) = resolve_program(cmd);
    let child = Command::new(&program)
        .args(&prefix)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let cid = child.id();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        #[cfg(windows)]
        { let _ = Command::new("taskkill").args(["/F", "/T", "/PID", &cid.to_string()]).status(); }
        #[cfg(not(windows))]
        { let _ = Command::new("kill").args(["-9", &cid.to_string()]).status(); }
    });
    let out = child.wait_with_output().ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout.lines().next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Find a command on PATH without depending on the POSIX `which` utility.
/// On Windows, also tries `.exe`/`.cmd`/`.bat`/`.com` extensions from PATHEXT.
pub fn find_on_path(cmd: &str) -> Option<std::path::PathBuf> {
    if cmd.contains('/') || cmd.contains('\\') {
        let p = std::path::PathBuf::from(cmd);
        return p.is_file().then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    #[cfg(windows)]
    {
        // Windows executables carry an extension. Extensionless files on PATH
        // (e.g. Git Bash's `npm` shim) can't be spawned by CreateProcess, so only
        // match .exe/.cmd/.bat/.com — and never the bare name.
        for dir in std::env::split_paths(&path) {
            for ext in ["exe", "cmd", "bat", "com"] {
                let c = dir.join(format!("{}.{}", cmd, ext));
                if c.is_file() {
                    return Some(c);
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(cmd);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
}

/// Resolve a command name to something spawnable on this platform.
///
/// Returns `(program, prefix_args)`. On Windows, `.cmd`/`.bat` shims (npm,
/// winget, choco…) must run through `cmd.exe`, because `std::process::Command`
/// cannot spawn them directly.
pub fn resolve_program(cmd: &str) -> (String, Vec<String>) {
    #[cfg(windows)]
    {
        if let Some(full) = find_on_path(cmd) {
            let path = full.to_string_lossy().to_string();
            let lower = path.to_lowercase();
            if lower.ends_with(".cmd") || lower.ends_with(".bat") {
                // Pass the bare command name to cmd.exe: it resolves .cmd/.bat shims
                // from PATH via PATHEXT natively. Passing an absolute path triggers
                // cmd's quote-stripping and breaks paths with spaces.
                return ("cmd".to_string(), vec!["/C".to_string(), cmd.to_string()]);
            }
            return (path, vec![]);
        }
        (cmd.to_string(), vec![])
    }
    #[cfg(not(windows))]
    {
        (cmd.to_string(), vec![])
    }
}

fn which(cmd: &str) -> bool {
    find_on_path(cmd).is_some()
}

fn run(cmd: &str, args: &[&str]) -> Result<()> {
    let (program, prefix) = resolve_program(cmd);
    let status = Command::new(&program).args(&prefix).args(args).status()?;
    if !status.success() {
        anyhow::bail!("{} failed with exit code {:?}", cmd, status.code());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_providers_with_priority_sorts() {
        let priority = vec!["go".into(), "npm".into(), "pip".into()];
        let providers = detect_providers(Some(&priority));
        let names: Vec<&str> = providers.iter().map(|p| p.name()).collect();
        // only available providers appear; order must match priority for those present
        for pair in names.windows(2) {
            let ai = priority.iter().position(|s| s == pair[0]);
            let bi = priority.iter().position(|s| s == pair[1]);
            if let (Some(a), Some(b)) = (ai, bi) {
                assert!(a <= b, "{} should come before {}", pair[0], pair[1]);
            }
        }
    }

    #[test]
    fn detect_providers_no_priority_does_not_crash() {
        let providers = detect_providers(None);
        let _names: Vec<&str> = providers.iter().map(|p| p.name()).collect();
        assert!(providers.len() < 10); // just verify it returns something sane
    }

    #[test]
    fn pip_provider_pip_cmd_returns_pip_or_pip3() {
        let p = PipProvider;
        let cmd = p.pip_cmd();
        assert!(cmd == "pip" || cmd == "pip3");
    }

    #[test]
    fn go_uninstall_always_bails() {
        let p = GoProvider;
        let result = p.uninstall("anything");
        assert!(result.is_err());
    }

    #[test]
    fn find_on_path_resolves_known_tool() {
        // cargo must be on PATH while tests build; resolves to a real file.
        let found = find_on_path("cargo").or_else(|| find_on_path("sh"));
        assert!(found.is_some(), "expected cargo or sh on PATH");
        assert!(found.unwrap().is_file());
    }

    #[test]
    fn find_on_path_misses_unknown_tool() {
        assert!(find_on_path("definitely-not-a-real-tool-xyz").is_none());
    }
}
