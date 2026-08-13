use crate::models::App;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;

#[derive(Debug, Deserialize)]
struct Manifest {
    name: String,
    version: String,
    summary: String,
    description: Option<String>,
    homepage: String,
    repository: Option<String>,
    author: String,
    license: String,
    categories: Option<Vec<String>>,
    keywords: Option<Vec<String>>,
    platforms: Option<Vec<String>>,
    install: Option<HashMap<String, String>>,
    uninstall: Option<HashMap<String, String>>,
    icon: Option<String>,
    screenshots: Option<Vec<String>>,
    #[allow(dead_code)]
    dependencies: Option<Vec<String>>,
}

#[derive(Debug)]
pub struct ValidatedManifest {
    pub app: App,
    pub version: String,
    #[allow(dead_code)]
    pub checksum: Option<String>,
}

/// Categories recognized by the TUI (must match the category list in run_tui).
const VALID_CATEGORIES: &[&str] = &[
    "AI/ML", "Cloud Tools", "Creative", "Coding", "DevOps", "Editors",
    "Education", "Entertainment", "File Management", "Finance", "Fun",
    "Gaming", "Media", "Networking", "Productivity", "Security", "Social",
    "System Monitoring", "Text Processing", "Utilities", "Version Control",
];

/// A permissive but real list of common SPDX identifiers accepted by `publish`.
const SPDX_LICENSES: &[&str] = &[
    "MIT", "MIT-0", "Apache-2.0", "GPL-2.0", "GPL-2.0-or-later", "GPL-3.0",
    "GPL-3.0-or-later", "LGPL-2.1", "LGPL-2.1-or-later", "LGPL-3.0",
    "AGPL-3.0", "AGPL-3.0-or-later", "MPL-2.0", "BSD-2-Clause",
    "BSD-3-Clause", "ISC", "Unlicense", "CC0-1.0", "Zlib", "BSL-1.0",
    "0BSD", "WTFPL", "EPL-2.0", "EUPL-1.2", "OFL-1.1", "Artistic-2.0",
];

/// Best-effort homepage reachability check (HTTP HEAD). Publish works offline;
/// this is a warning surfaced by the CLI, not a hard failure.
pub fn check_homepage(url: &str) -> Result<()> {
    let _resp = ureq::head(url)
        .timeout(std::time::Duration::from_secs(5))
        .call()?;
    Ok(())
}

pub fn parse(path: &str) -> Result<ValidatedManifest> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path))?;
    let m: Manifest = toml::from_str(&content)
        .with_context(|| format!("invalid manifest in {}", path))?;

    validate(&m)?;

    let install_commands = m.install.unwrap_or_default();
    // Explicit [uninstall] entries win; anything else is derived from the install command.
    let mut uninstall_commands: HashMap<String, String> = install_commands
        .iter()
        .filter_map(|(k, v)| crate::models::derive_uninstall_command(k, v).map(|u| (k.clone(), u)))
        .collect();
    if let Some(explicit) = m.uninstall {
        uninstall_commands.extend(explicit);
    }
    let categories = m.categories.unwrap_or_default();
    let platforms = m.platforms.unwrap_or_default();

    let v = m.version.clone();
    Ok(ValidatedManifest {
        version: v.clone(),
        checksum: None,
        app: App {
            id: m.name.clone(),
            name: m.name,
            summary: m.summary,
            description: m.description.unwrap_or_default(),
            homepage: m.homepage,
            repository: m.repository,
            author: m.author,
            license: m.license,
            categories,
            keywords: m.keywords.unwrap_or_default(),
            platforms,
            rating: 0.0,
            review_count: 0,
            verified: false,
            install_commands,
            uninstall_commands,
            icon_url: m.icon,
            screenshots: m.screenshots.unwrap_or_default(),
            version: v,
        },
    })
}

pub fn generate_template(name: &str) -> String {
    format!(
        r#"name = "{}"
version = "0.1.0"
summary = "A short description of your tool"
description = "A longer description of what your tool does."
homepage = "https://example.com/{}"
author = "Your Name <email@example.com>"
license = "MIT"

categories = ["Utilities"]
keywords = ["cli", "tool"]
platforms = ["linux", "macos", "windows"]

[install]
# Add install commands for each package manager
# brew = "brew install {}"
# cargo = "cargo install {}"

[uninstall]
# Optional — if omitted, the store derives uninstall from the install command
# brew = "brew uninstall {}"
"#,
        name, name, name, name, name
    )
}

fn validate(m: &Manifest) -> Result<()> {
    if m.name.is_empty() {
        anyhow::bail!("name is required");
    }
    if m.name.len() > 64 {
        anyhow::bail!("name must be 64 characters or fewer");
    }
    if !m.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        anyhow::bail!("name must be lowercase alphanumeric + hyphens");
    }
    if m.summary.is_empty() {
        anyhow::bail!("summary is required");
    }
    if m.summary.len() > 120 {
        anyhow::bail!("summary must be 120 characters or fewer");
    }
    if let Some(d) = &m.description {
        if d.len() > 5000 {
            anyhow::bail!("description must be 5000 characters or fewer");
        }
    }
    if m.homepage.is_empty() {
        anyhow::bail!("homepage is required");
    }
    if m.install.as_ref().map(|i| i.is_empty()).unwrap_or(true) {
        anyhow::bail!("at least one [install] entry is required");
    }
    if let Some(keys) = &m.keywords {
        if keys.len() > 10 {
            anyhow::bail!("max 10 keywords allowed");
        }
    }
    if !SPDX_LICENSES.iter().any(|l| l.eq_ignore_ascii_case(&m.license)) {
        anyhow::bail!("license '{}' is not a recognized SPDX identifier", m.license);
    }
    if let Some(cats) = &m.categories {
        for cat in cats {
            if !VALID_CATEGORIES.contains(&cat.as_str()) {
                anyhow::bail!("invalid category '{}': must be one of {:?}", cat, VALID_CATEGORIES);
            }
        }
    }
    // semver parse
    if semver_check(&m.version).is_err() {
        anyhow::bail!("version '{}' is not valid semver", m.version);
    }
    Ok(())
}

fn semver_check(v: &str) -> Result<()> {
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() != 3 {
        anyhow::bail!("expected major.minor.patch");
    }
    for p in &parts {
        p.parse::<u32>()
            .map_err(|_| anyhow::anyhow!("invalid version component '{}'", p))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_temp(tag: &str, content: &str) -> String {
        let path = std::env::temp_dir().join(format!("tui-store-test-{}-{}.toml", tag, std::process::id()));
        std::fs::write(&path, content).unwrap();
        path.to_string_lossy().to_string()
    }

    fn demo_manifest(extra: &str) -> String {
        format!(
            r#"name = "demo"
version = "1.0.0"
summary = "Demo tool"
homepage = "https://example.com/demo"
author = "A <a@example.com>"
license = "MIT"

[install]
cargo = "cargo install demo"
brew = "brew install demo"
{}"#,
            extra
        )
    }

    #[test]
    fn parse_fills_derived_uninstall_commands() {
        let path = write_temp("derived", &demo_manifest(""));
        let v = parse(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(v.app.uninstall_commands.get("cargo").unwrap(), "cargo uninstall demo");
        assert_eq!(v.app.uninstall_commands.get("brew").unwrap(), "brew uninstall demo");
    }

    #[test]
    fn explicit_uninstall_overrides_derived() {
        let extra = "\n[uninstall]\ncargo = \"cargo uninstall --force demo\"\n";
        let path = write_temp("explicit", &demo_manifest(extra));
        let v = parse(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(v.app.uninstall_commands.get("cargo").unwrap(), "cargo uninstall --force demo");
        assert_eq!(v.app.uninstall_commands.get("brew").unwrap(), "brew uninstall demo");
    }

    #[test]
    fn go_manifest_has_no_uninstall_command() {
        let manifest = r#"name = "demo"
version = "1.0.0"
summary = "Demo tool"
homepage = "https://example.com/demo"
author = "A <a@example.com>"
license = "MIT"

[install]
go = "go install github.com/user/demo@latest"
"#;
        let path = write_temp("go", manifest);
        let v = parse(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(v.app.uninstall_commands.is_empty());
    }

    #[test]
    fn manifest_without_install_is_rejected() {
        let manifest = r#"name = "demo"
version = "1.0.0"
summary = "Demo tool"
homepage = "https://example.com/demo"
author = "A <a@example.com>"
license = "MIT"
"#;
        let path = write_temp("noinstall", manifest);
        let res = parse(&path);
        let _ = std::fs::remove_file(&path);
        assert!(res.is_err());
    }

    #[test]
    fn manifest_with_unknown_license_is_rejected() {
        let manifest = r#"name = "demo"
version = "1.0.0"
summary = "Demo tool"
homepage = "https://example.com/demo"
author = "A <a@example.com>"
license = "Not-A-License"

[install]
cargo = "cargo install demo"
"#;
        let path = write_temp("badlicense", manifest);
        let res = parse(&path);
        let _ = std::fs::remove_file(&path);
        assert!(res.is_err());
    }

    #[test]
    fn manifest_with_invalid_category_is_rejected() {
        let manifest = r#"name = "demo"
version = "1.0.0"
summary = "Demo tool"
homepage = "https://example.com/demo"
author = "A <a@example.com>"
license = "MIT"
categories = ["Not A Real Category"]

[install]
cargo = "cargo install demo"
"#;
        let path = write_temp("badcat", manifest);
        let res = parse(&path);
        let _ = std::fs::remove_file(&path);
        assert!(res.is_err());
    }
}
