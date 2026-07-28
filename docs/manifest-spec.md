# Manifest Specification v1

The TUI Store manifest is a TOML file that describes a CLI/TUI app and how to install it. It's used by the `tui-store publish` command.

---

## Example

```toml
name = "ripgrep"
version = "14.1.0"
summary = "Recursively search directories for a regex pattern"
description = """
ripgrep (rg) is a line-oriented search tool that recursively searches
your current directory for a regex pattern. It's built on top of Rust's
regex engine to provide blazing-fast performance.
"""
homepage = "https://github.com/BurntSushi/ripgrep"
repository = "https://github.com/BurntSushi/ripgrep"
author = "Andrew Gallant <andrew@burntsushi.net>"
license = "MIT"
language = "Rust"
platforms = ["linux", "macos", "windows"]
keywords = ["search", "grep", "regex", "productivity"]
categories = ["Text Tools", "Developer Tools"]

icon = "https://raw.githubusercontent.com/BurntSushi/ripgrep/master/logo.png"
screenshots = [
  "https://raw.githubusercontent.com/BurntSushi/ripgrep/master/screenshots/demo.gif"
]

[install]
cargo = "cargo install ripgrep"
brew = "brew install ripgrep"
apt = "sudo apt-get install -y ripgrep"
pacman = "sudo pacman -S ripgrep"
dnf = "sudo dnf install -y ripgrep"
```

---

## Fields

### Required

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | App name (lowercase, no spaces, 1–64 chars) |
| `version` | string | Semantic version |
| `summary` | string | One-line description (max 120 chars) |
| `description` | string | Full description (Markdown, max 5000 chars) |
| `homepage` | string | Project homepage URL |
| `author` | string | Author name and optional email |
| `license` | string | SPDX license identifier (e.g. MIT, Apache-2.0, GPL-3.0) |

### Optional

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `repository` | string | — | Source code repository URL |
| `language` | string | — | Primary programming language |
| `platforms` | array | `["linux", "macos"]` | Supported platforms |
| `keywords` | array | `[]` | Search keywords |
| `categories` | array | `[]` | Category names (must match known categories) |
| `icon` | string | — | URL to app icon (PNG, 256x256+) |
| `screenshots` | array | `[]` | URLs to screenshots/GIFs |
| `deprecated` | bool | `false` | Mark app as deprecated |
| `replaced_by` | string | — | If deprecated, recommended replacement |

### Install Commands (`[install]`)

A map of package manager keys to install commands. At least one is required.

| Key | Manager |
|-----|---------|
| `cargo` | `cargo install` |
| `brew` | Homebrew |
| `apt` | Debian/Ubuntu APT |
| `pacman` | Arch Linux Pacman |
| `aur` | Arch User Repository (via `yay`/`paru`) |
| `dnf` | Fedora DNF |
| `pip` | Python pip |
| `npm` | Node.js npm |
| `go` | `go install` |
| `snap` | Snapcraft |
| `flatpak` | Flatpak |
| `winget` | Windows Winget |
| `scoop` | Windows Scoop |
| `choco` | Chocolatey |
| `source` | Build from source instructions |
| `script` | Arbitrary install script (URL) |

---

## Validation Rules

- `name` must be unique across the catalog.
- `version` must be a valid semver string.
- `license` must be an [SPDX identifier](https://spdx.org/licenses/).
- `homepage` and `repository` must be valid, reachable URLs (checked by CI).
- `install` section must have at least one entry.
- `categories` values must match the [known category list](#categories).

## Categories

```
Text Tools
Developer Tools
System Utilities
File Management
Network & HTTP
Cloud & DevOps
Database
Media & Graphics
Terminal Emulators
Shell Enhancements
Productivity
Security
Monitoring & Logging
Editors
Version Control
Container Tools
Automation
Gaming
Finance
Science & Math
```

---

## CI/CD Integration

Create `.github/workflows/publish.yml` in your repo:

```yaml
name: Publish to TUI Store
on:
  release:
    types: [published]
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Publish
        run: |
          curl -sSf https://tui-store.dev/install.sh | sh
          tui-store login --token ${{ secrets.TUI_STORE_TOKEN }}
          tui-store publish manifest.toml
```
