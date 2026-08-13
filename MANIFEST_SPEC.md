# Manifest Specification

App manifests define metadata and install commands for publishing to the TUI Store. Manifests use the TOML format and are validated by `tui-store publish`.

> This document describes the schema that `src/manifest.rs` actually parses and validates. It is the single source of truth.

## File Format

TOML — one manifest per app, typically named `<app-name>.toml`.

## Schema

### Top-Level Fields

| Field         | Type       | Required | Description |
|---------------|------------|----------|-------------|
| `name`        | String     | Yes      | App name (kebab-case, alphanumeric + hyphens, max 64 chars) |
| `version`     | String     | Yes      | Semantic version (`major.minor.patch`) |
| `summary`     | String     | Yes      | One-line description (max 120 chars) |
| `description` | String     | No       | Full description (Markdown, max 5000 chars) |
| `homepage`    | String     | Yes      | Project homepage or repository URL (reachability is warned about, not enforced) |
| `repository`  | String     | No       | Source code repository URL (used to fetch the README in the TUI) |
| `author`      | String     | Yes      | Author name and optional email |
| `license`     | String     | Yes      | SPDX license identifier (validated against a known list) |
| `categories`  | String[]   | No       | Category names from the list below |
| `keywords`    | String[]   | No       | Search keywords (max 10) |
| `platforms`   | String[]   | No       | Supported platforms: `linux`, `macos`, `windows` |
| `icon`        | String     | No       | URL to app icon/screenshot |
| `screenshots` | String[]   | No       | URLs to screenshots (shown with `S` in the TUI) |

### Install Commands (`[install]`)

A table mapping provider names to install commands. **At least one entry is required.**

```toml
[install]
brew = "brew install mytool"
apt = "sudo apt-get install -y mytool"
pacman = "sudo pacman -S mytool"
cargo = "cargo install mytool"
pip = "pip3 install mytool"
npm = "npm install -g mytool"
go = "go install github.com/user/mytool@latest"
snap = "sudo snap install mytool"
flatpak = "flatpak install flathub org.mytool"
dnf = "sudo dnf install -y mytool"
winget = "winget install --silent mytool"
choco = "choco install -y mytool"
```

Commands are validated (no shell metacharacters), tokenized, and executed **without a shell**.

### Uninstall Commands (`[uninstall]`)

Optional — if not specified, the store derives the uninstall command from the install command (`brew install x` → `brew uninstall x`, `apt-get install -y x` → `apt-get remove -y x`, etc.). Explicit entries override the derivation. Providers without a CLI uninstall (`go install`) simply report that.

```toml
[uninstall]
brew = "brew uninstall mytool"
apt = "sudo apt-get remove -y mytool"
```

## Categories

The 21 categories recognized by the store (must match the TUI's category list):

| Category           | Category          | Category        |
|--------------------|-------------------|-----------------|
| AI/ML              | Cloud Tools       | Coding          |
| Creative           | DevOps            | Editors         |
| Education          | Entertainment     | File Management |
| Finance            | Fun               | Gaming          |
| Media              | Networking        | Productivity    |
| Security           | Social            | System Monitoring |
| Text Processing    | Utilities         | Version Control |

## Example

```toml
name = "ripgrep"
version = "14.1.0"
summary = "Recursively search directories for a regex pattern"
description = """
ripgrep (rg) is a line-oriented search tool that recursively searches your
current directory for a regex pattern.
"""
homepage = "https://github.com/BurntSushi/ripgrep"
repository = "https://github.com/BurntSushi/ripgrep"
author = "Andrew Gallant <andrew@example.com>"
license = "MIT"
categories = ["Utilities", "Text Processing"]
keywords = ["search", "regex", "grep", "recursive"]
platforms = ["linux", "macos", "windows"]

[install]
brew = "brew install ripgrep"
apt = "sudo apt-get install -y ripgrep"
cargo = "cargo install ripgrep"
```

## Validation (`tui-store publish`)

1. **Schema** — valid TOML, all required fields present
2. **Name** — kebab-case (alphanumeric + hyphens), max 64 chars
3. **Version** — valid `major.minor.patch` semver
4. **Summary** — required, max 120 chars
5. **Description** — max 5000 chars
6. **License** — recognized SPDX identifier
7. **Install** — at least one `[install]` entry
8. **Keywords** — max 10
9. **Categories** — must be from the list above
10. **Commands** — no shell metacharacters (checked again at install time)
11. **Homepage** — best-effort reachability check (warning only, publishing works offline)

## See Also

- `tui-store init` — generates a template manifest
- `tui-store publish <path>` — validates a manifest
- `src/manifest.rs` — the parser and validator
