use anyhow::Result;
use std::process::Command;

pub trait Provider {
    fn name(&self) -> &str;
    fn available(&self) -> bool;
    fn install(&self, pkg: &str) -> Result<()>;
    fn uninstall(&self, pkg: &str) -> Result<()>;
    fn update(&self, pkg: &str) -> Result<()>;
    fn list_installed(&self) -> Result<Vec<String>>;
}

pub struct BrewProvider;

impl Provider for BrewProvider {
    fn name(&self) -> &str { "homebrew" }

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

pub fn detect_providers(priority: Option<&[String]>) -> Vec<Box<dyn Provider>> {
    let candidates: Vec<Box<dyn Provider>> = vec![
        Box::new(BrewProvider) as Box<dyn Provider>,
        Box::new(AptProvider) as Box<dyn Provider>,
        Box::new(CargoProvider) as Box<dyn Provider>,
        Box::new(PipProvider) as Box<dyn Provider>,
        Box::new(NpmProvider) as Box<dyn Provider>,
        Box::new(GoProvider) as Box<dyn Provider>,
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

fn which(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn run(cmd: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(cmd).args(args).status()?;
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
}
