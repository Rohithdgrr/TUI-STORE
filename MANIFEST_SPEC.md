# Manifest Specification

App manifests define metadata, install commands, and configuration for publishing to the TUI Store. Manifests use the TOML format and are validated on submission.

## File Format

TOML — one manifest per app, typically named `app.toml` or `<app-name>.toml`.

## Schema

### Top-Level Fields

| Field        | Type     | Required | Description |
|--------------|----------|----------|-------------|
| `name`       | String   | Yes      | App name (lowercase, kebab-case, 1–64 chars) |
| `version`    | String   | Yes      | Semantic version (semver) |
| `summary`    | String   | Yes      | One-line description (max 120 chars) |
| `description`| String   | No       | Full description (Markdown, max 5000 chars) |
| `homepage`   | String   | Yes      | Project homepage or repository URL |
| `author`     | String   | Yes      | Author name and optional email |
| `license`    | String   | Yes      | SPDX license identifier (e.g., MIT, Apache-2.0, GPL-3.0) |
| `categories` | String[] | No       | Category slugs (see [Categories](#categories)) |
| `keywords`   | String[] | No       | Search keywords (max 10) |
| `platforms`  | String[] | No       | Supported platforms: `linux`, `macos`, `windows` (default: all) |
| `icon`       | String   | No       | URL or path to app icon/screenshot (PNG, max 2MB) |
| `repository` | String   | No       | Source code repository URL |
| `documentation` | String | No      | Documentation URL |
| `donate`     | String   | No       | Donation/sponsorship URL |

### Install Commands (`[install]`)

A table mapping provider names to install commands. At least one provider is required.

```toml
[install]
brew = "brew install mytool"
apt-get = "sudo apt-get install -y mytool"
pacman = "sudo pacman -S mytool"
cargo = "cargo install mytool"
pip = "pip3 install mytool"
npm = "npm install -g mytool"
go = "go install github.com/user/mytool@latest"
snap = "sudo snap install mytool"
flatpak = "flatpak install flathub org.mytool"
```

Each provider can also specify a different package name than the binary name:

```toml
[install.brew]
command = "brew install mytool"
package = "mytool"

[install.apt]
command = "sudo apt-get install -y mytool"
package = "mytool"
```

### Uninstall Commands (`[uninstall]`)

Optional — if not specified, the store derives the uninstall command from the install command.

```toml
[uninstall]
brew = "brew uninstall mytool"
apt-get = "sudo apt-get remove -y mytool"
```

### Signatures (`[signature]`)

For verified badges, include a GPG signature:

```toml
[signature]
type = "gpg"
key_id = "A1B2C3D4E5F6G7H8"
signature = "-----BEGIN PGP SIGNATURE-----..."
```

### Release Artifacts (`[release]`)

For apps distributing binaries directly (not through a package manager):

```toml
[release]
checksum_sha256 = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
download_url = "https://github.com/user/mytool/releases/download/v1.0.0/mytool-linux-amd64.tar.gz"
```

Platform-specific releases:

```toml
[release.linux]
checksum_sha256 = "..."
download_url = "..."

[release.macos]
checksum_sha256 = "..."
download_url = "..."

[release.windows]
checksum_sha256 = "..."
download_url = "..."
```

## Categories

Available categories:

| Slug              | Description |
|-------------------|-------------|
| `editors`         | Text editors |
| `cloud`           | Cloud/DevOps tools |
| `productivity`    | Productivity utilities |
| `networking`      | Network tools |
| `file-management` | File managers and utilities |
| `system`          | System monitoring and management |
| `development`     | Development tools |
| `media`           | Media/audio/video tools |
| `security`        | Security and encryption |
| `database`        | Database clients |
| `automation`      | Task automation |
| `fun`             | Games and entertainment |

## Example

```toml
name = "ripgrep"
version = "14.1.0"
summary = "Recursively search directories for a regex pattern"
description = """
ripgrep (rg) is a line-oriented search tool that recursively searches your
current directory for a regex pattern. It's built on top of Rust's regex
engine for maximum performance.
"""
homepage = "https://github.com/BurntSushi/ripgrep"
repository = "https://github.com/BurntSushi/ripgrep"
author = "Andrew Gallant <andrew@example.com>"
license = "MIT"
categories = ["development", "productivity"]
keywords = ["search", "regex", "grep", "recursive"]
platforms = ["linux", "macos", "windows"]

[install]
brew = "brew install ripgrep"
apt-get = "sudo apt-get install -y ripgrep"
pacman = "sudo pacman -S ripgrep"
cargo = "cargo install ripgrep"
```

## Validation

On `tui-store publish`, the following checks run:

1. **Schema**: Valid TOML, all required fields present, correct types
2. **Name**: kebab-case, 1–64 chars, no special characters
3. **Version**: Valid semver string
4. **License**: Valid SPDX identifier
5. **Homepage**: Reachable URL (HTTP 200)
6. **Summary**: Max 120 chars
7. **Description**: Max 5000 chars
8. **Platforms**: Must be subset of `[linux, macos, windows]`
9. **Categories**: Must be valid slugs from the categories list
10. **Duplicate check**: Name not already taken (unless updating your own app)
11. **Checksum** (if release artifacts): Valid SHA256 format

## CI/CD Integration

Publish automatically on GitHub releases:

```yaml
# .github/workflows/publish.yml
name: Publish to TUI Store
on:
  release:
    types: [published]
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
      - run: cargo install tui-store-cli
      - run: tui-store publish app.toml
        env:
          TUI_STORE_TOKEN: ${{ secrets.TUI_STORE_TOKEN }}
```

## See Also

- [Developer Onboarding Guide](docs/DEVELOPER_GUIDE.md)
- `tui-store init` — generates a template manifest
- `tui-store publish --help` — CLI reference
