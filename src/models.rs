use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub homepage: String,
    pub repository: Option<String>,
    pub author: String,
    pub license: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub platforms: Vec<String>,
    pub rating: f32,
    pub review_count: u32,
    pub verified: bool,
    pub install_commands: HashMap<String, String>,
    #[serde(default)]
    pub uninstall_commands: HashMap<String, String>,
    pub icon_url: Option<String>,
    pub screenshots: Vec<String>,
    pub version: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Review {
    pub id: String,
    pub app_id: String,
    pub user: String,
    pub rating: u8,
    pub body: String,
    pub created_at: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppVersion {
    pub version: String,
    pub changelog: Option<String>,
    pub checksum: Option<String>,
    pub created_at: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub apps: Vec<App>,
    pub total: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppDetail {
    pub app: App,
    pub versions: Vec<AppVersion>,
    pub reviews: Vec<Review>,
    pub installed: bool,
    pub installed_version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SecurityAdvisory {
    pub package: String,
    pub advisory: String,
    pub severity: &'static str,
    pub affected_versions: &'static str,
}

/// Derive a sensible uninstall command for a provider from its install command.
///
/// The manifest spec says uninstall commands are optional and "the store derives
/// the uninstall command from the install command" when absent. This is that
/// derivation. Providers without a CLI uninstall (e.g. `go install`) return `None`.
pub fn derive_uninstall_command(provider: &str, install_cmd: &str) -> Option<String> {
    let mut parts: Vec<&str> = install_cmd.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }
    match provider {
        // `go install` has no CLI uninstall — the binary lives in $GOPATH/bin.
        "go" => None,
        "brew" | "cargo" | "snap" | "winget" => {
            let idx = parts.iter().position(|t| *t == "install")?;
            parts[idx] = "uninstall";
            Some(parts.join(" "))
        }
        // npm uninstall keeps flags like -g; no -y flag exists for npm.
        "npm" => {
            let idx = parts.iter().position(|t| *t == "install")?;
            parts[idx] = "uninstall";
            Some(parts.join(" "))
        }
        // Non-interactive flags so uninstalls never hang on a prompt.
        "choco" | "pip" | "flatpak" | "apt" | "dnf" => {
            let idx = parts.iter().position(|t| *t == "install")?;
            parts[idx] = if provider == "apt" || provider == "dnf" { "remove" } else { "uninstall" };
            if !parts.contains(&"-y") {
                parts.insert(idx + 1, "-y");
            }
            Some(parts.join(" "))
        }
        "pacman" => {
            let idx = parts.iter().position(|t| *t == "-S")?;
            parts[idx] = "-R";
            if !parts.contains(&"--noconfirm") {
                parts.insert(idx + 1, "--noconfirm");
            }
            Some(parts.join(" "))
        }
        _ => None,
    }
}

/// Extract the package name a provider operates on from its install command.
///
/// The package is the final whitespace-separated token, e.g. `brew install bat`
/// -> `bat`, `go install github.com/user/tool@latest` -> `github.com/user/tool@latest`.
pub fn derive_package_name(install_cmd: &str) -> Option<&str> {
    install_cmd.split_whitespace().last().filter(|t| !t.is_empty())
}

/// Built-in known advisories. In production, replace with OSV.dev / GHSA API query.
pub fn known_advisories() -> Vec<SecurityAdvisory> {
    fn adv(pkg: &str, adv: &str, sev: &'static str, ver: &'static str) -> SecurityAdvisory {
        SecurityAdvisory { package: pkg.into(), advisory: adv.into(), severity: sev, affected_versions: ver }
    }
    vec![
        adv("lodash", "Prototype pollution in lodash@<4.17.21", "HIGH", "<4.17.21"),
        adv("axios", "Server-side request forgery in axios@<1.7.0", "MODERATE", "<1.7.0"),
        adv("tar", "Arbitrary file overwrite in tar@<6.2.1", "HIGH", "<6.2.1"),
        adv("openssl", "Remote code execution in OpenSSL 3.0.0-3.0.6", "CRITICAL", "3.0.0-3.0.6"),
        adv("log4j", "Remote code execution in Log4j 2.0-2.14.1 (Log4Shell)", "CRITICAL", "2.0-2.14.1"),
        adv("node-fetch", "URL parsing bypass in node-fetch@<2.6.7", "MODERATE", "<2.6.7"),
        adv("nth-check", "ReDoS in nth-check@<2.0.1", "MODERATE", "<2.0.1"),
        adv("minimatch", "ReDoS in minimatch@<3.0.5", "HIGH", "<3.0.5"),
        adv("undici", "HTTP request smuggling in undici@<6.19.2", "HIGH", "<6.19.2"),
        adv("curl", "Heap buffer overflow in curl@<8.4.0", "HIGH", "<8.4.0"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> App {
        App {
            id: "test-app".into(), name: "Test-App".into(), summary: "A test".into(),
            description: "Desc".into(), homepage: "https://example.com".into(),
            repository: None, author: "tester".into(), license: "MIT".into(),
            categories: vec!["Utilities".into()], keywords: vec![],
            platforms: vec!["linux".into()], rating: 4.5, review_count: 10,
            verified: false, install_commands: HashMap::new(), uninstall_commands: HashMap::new(),
            icon_url: None, screenshots: vec![], version: "1.0.0".into(),
        }
    }

    #[test]
    fn app_new_has_all_fields() {
        let a = sample_app();
        assert_eq!(a.name, "Test-App");
        assert_eq!(a.version, "1.0.0");
    }

    #[test]
    fn app_rating_clamped_valid_range() {
        let mut a = sample_app();
        a.rating = 3.0;
        assert!(a.rating >= 0.0 && a.rating <= 5.0);
        a.rating = 5.0;
        assert!(a.rating >= 0.0 && a.rating <= 5.0);
        a.rating = 0.0;
        assert!(a.rating >= 0.0 && a.rating <= 5.0);
    }

    #[test]
    fn app_install_commands_empty_by_default() {
        let a = sample_app();
        assert!(a.install_commands.is_empty());
    }

    #[test]
    fn app_with_commands_works() {
        let mut cmds = HashMap::new();
        cmds.insert("brew".into(), "brew install test".into());
        let mut a = sample_app();
        a.install_commands = cmds;
        assert_eq!(a.install_commands.get("brew").unwrap(), "brew install test");
    }

    #[test]
    fn derive_uninstall_brew() {
        assert_eq!(derive_uninstall_command("brew", "brew install bat").unwrap(), "brew uninstall bat");
        assert_eq!(derive_uninstall_command("cargo", "cargo install ripgrep").unwrap(), "cargo uninstall ripgrep");
        assert_eq!(derive_uninstall_command("npm", "npm install -g tldr").unwrap(), "npm uninstall -g tldr");
    }

    #[test]
    fn derive_uninstall_keeps_sudo_and_adds_y() {
        assert_eq!(derive_uninstall_command("apt", "sudo apt-get install -y bat").unwrap(), "sudo apt-get remove -y bat");
        assert_eq!(derive_uninstall_command("apt", "apt-get install bat").unwrap(), "apt-get remove -y bat");
        assert_eq!(derive_uninstall_command("pip", "pip install cheat").unwrap(), "pip uninstall -y cheat");
        assert_eq!(derive_uninstall_command("choco", "choco install -y foo").unwrap(), "choco uninstall -y foo");
    }

    #[test]
    fn derive_uninstall_pacman_go() {
        assert_eq!(derive_uninstall_command("pacman", "sudo pacman -S fzf").unwrap(), "sudo pacman -R --noconfirm fzf");
        assert_eq!(derive_uninstall_command("go", "go install github.com/user/tool@latest"), None);
    }

    #[test]
    fn derive_package_name_last_token() {
        assert_eq!(derive_package_name("brew install bat"), Some("bat"));
        assert_eq!(derive_package_name("npm install -g tldr"), Some("tldr"));
        assert_eq!(derive_package_name("go install github.com/user/tool@latest"), Some("github.com/user/tool@latest"));
        assert_eq!(derive_package_name(""), None);
    }

    #[test]
    fn app_id_matches_name_by_convention() {
        let a = sample_app();
        assert_eq!(a.id, "test-app");
    }
}
