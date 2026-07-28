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

const VALID_CATEGORIES: &[&str] = &[
    "Cloud Tools", "DevOps", "Editors", "File Management",
    "Media", "Networking", "Productivity", "Security",
    "System Monitoring", "Text Processing", "Utilities", "Version Control",
];

pub fn parse(path: &str) -> Result<ValidatedManifest> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path))?;
    let m: Manifest = toml::from_str(&content)
        .with_context(|| format!("invalid manifest in {}", path))?;

    validate(&m)?;

    let install_commands = m.install.unwrap_or_default();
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
"#,
        name, name, name, name
    )
}

fn validate(m: &Manifest) -> Result<()> {
    if m.name.is_empty() {
        anyhow::bail!("name is required");
    }
    if !m.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        anyhow::bail!("name must be lowercase alphanumeric + hyphens");
    }
    if m.summary.len() > 80 {
        anyhow::bail!("summary must be 80 characters or fewer");
    }
    if m.homepage.is_empty() {
        anyhow::bail!("homepage is required");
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
