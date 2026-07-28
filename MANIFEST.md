# App Manifest Specification

Developers publish apps by submitting a manifest file via the CLI:

```bash
tuistore publish mytool.toml
```

## Format (TOML)

```toml
name = "mytool"
version = "1.2.0"
summary = "Do cool stuff in terminal"
description = "A longer description of what this tool does and why it's useful."
homepage = "https://example.com/mytool"
repository = "https://github.com/user/mytool"
author = "Alice <alice@example.com>"
license = "MIT"

categories = ["Productivity", "Utilities"]
keywords = ["git", "cli", "productivity"]
platforms = ["linux", "macos", "windows"]

[install]
apt-get = "apt-get install -y mytool"
brew = "brew install mytool"
cargo = "cargo install mytool"
pip = "pip3 install mytool"
npm = "npm install -g mytool"
pacman = "pacman -S mytool"

[images]
icon = "https://example.com/icon.png"
screenshots = ["https://example.com/ss1.png", "https://example.com/ss2.gif"]

[signing]
# SHA256 of the release binary (optional but recommended for verified badge)
checksum = "sha256:abc123..."
# GPG key fingerprint
gpg_key = "ABCD1234..."

dependencies = ["fzf", "ripgrep"]
```

## Fields

| Field | Required | Description |
|-------|----------|-------------|
| `name` | yes | App name (slug, lowercase, no spaces) |
| `version` | yes | Semver version string |
| `summary` | yes | One-line description (<80 chars) |
| `description` | no | Full description (Markdown) |
| `homepage` | yes | Project homepage URL |
| `repository` | no | Source code URL |
| `author` | yes | Author name + email |
| `license` | yes | SPDX license identifier |
| `categories` | no | List of categories |
| `keywords` | no | Search keywords |
| `platforms` | no | Supported platforms |
| `install.*` | no | Per-manager install commands |
| `images.*` | no | Icon and screenshot URLs |
| `signing.*` | no | Checksum/GPG for verification |
| `dependencies` | no | List of other apps in the store this depends on |

## Validation

On publish, the backend runs:
- Manifest parses correctly
- All required fields present
- Homepage/repository URLs are reachable
- License is a valid SPDX identifier
- No name conflicts with existing apps
- Checksum (if provided) is valid format
- New authors' submissions enter "pending review" queue
