# TUI Store

**A keyboard-first TUI marketplace for CLI/TUI tools — discover, rate, install, and update terminal software from one place.**

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.70%2B-blue)](https://www.rust-lang.org)
[![PRs Welcome](https://img.shields.io/badge/PRs-welcome-brightgreen)](CONTRIBUTING.md)

## Quick Start

```bash
git clone https://github.com/Rohithdgrr/TUI-STORE
cd TUI-STORE
cargo build --release
./target/release/tui-store
```

## Features

| Feature | Description |
|---------|-------------|
| **Fuzzy Search** | Full-text search via SQLite FTS5 — matches name, summary, description, keywords |
| **Category Filter** | Press `c` to filter by category with per-category counts |
| **Rich App Pages** | Description, author, license, version, rating, screenshots, README |
| **One-Key Install** | Auto-detects the best available package manager for your OS |
| **Multi-Provider** | 12 providers: Homebrew, APT, Pacman, DNF, Snap, Flatpak, Cargo, pip, npm, Go, Winget, Chocolatey |
| **Favorites** | `f` toggles favorite; `F` opens favorites view |
| **Install History** | `h` shows install/uninstall timeline |
| **Version Rollback** | Records every install version; `v` shows history |
| **Security Scanner** | Built-in advisory check — ⚠ badges for vulnerable packages |
| **Terminal Screenshots** | `S` renders images via chafa/kitty/URL fallback |
| **Favorites & History** | SQLite-persisted favorites and install history with 100-entry retention |
| **Batch Update** | `u` updates all installed packages across managers |
| **Async Install** | Non-blocking install with live output stream |
| **Recent Searches** | Last 20 searches saved, deduplicated |
| **Config Priority** | `provider_order` in config to prefer certain package managers |
| **Offline Cache** | Local SQLite catalog — works without network |
| **Developer CLI** | `tui-store publish` with manifest validation |
| **Security** | `validate_cmd` + `validate_path` guards; shell-free command execution; `--dry-run` shows the exact command before anything executes; 300s timeout |
| **Safe Uninstall** | Uninstall runs a derived per-provider uninstall command (or the manifest's `[uninstall]` table) — never the install command |
| **Cross-Platform** | No `which`/bash dependency: providers are found on PATH (Windows `.cmd` shims included) and commands run without a shell |
| **Environment Doctor** | `tui-store doctor` reports config/cache paths and probes every provider with its version |

## Keybindings

| Key | Context | Action |
|-----|---------|--------|
| `/` | Search | Focus search input |
| `Esc` / `q` | Any | Back / Quit |
| `Enter` | Search | Open app detail |
| `i` | Search / Detail | Install |
| `x` | Detail / Installed | Uninstall |
| `f` | Search / Detail / Installed | Toggle favorite |
| `F` | Search | Open favorites view |
| `h` | Search | Open install history |
| `v` | Detail | Show version history |
| `S` | Detail | Show screenshot |
| `c` | Search | Toggle category filter |
| `s` | Search | Show installed list |
| `u` | Search | Update all installed |
| `?` | Any | Toggle help |

## Provider Support

All 12 providers are implemented and detected at runtime:

| Provider | Detection |
|----------|-----------|
| Homebrew | `which brew` |
| APT | `which apt-get` |
| Pacman | `which pacman` |
| DNF | `which dnf` |
| Snap | `which snap` |
| Flatpak | `which flatpak` |
| Cargo | `which cargo` |
| pip | `which pip3` / `which pip` |
| npm | `which npm` |
| Go | `which go` |
| Winget | `which winget` |
| Chocolatey | `which choco` |

Provider probing runs once at startup. The first available provider matching the app's install commands is used.

## Architecture

```
┌────────────────────────────────────┐
│          TUI Store                 │
│                                    │
│  ┌────────┐  ┌────────┐           │
│  │ Search  │  │  Detail │           │
│  │ Screen  │  │  Page   │           │
│  └────┬───┘  └───┬────┘           │
│       │           │                │
│  ┌────┴───────────┴────┐          │
│  │     Event Loop       │          │
│  │ crossterm + ratatui │          │
│  └──────────┬──────────┘          │
│             │                      │
│  ┌──────────▼──────────┐          │
│  │  Local SQLite Cache  │          │
│  │  (apps, favorites,   │          │
│  │   history, versions, │          │
│  │   recent searches)   │          │
│  └──────────┬──────────┘          │
│             │                      │
│  ┌──────────▼──────────┐          │
│  │   Provider Shims     │          │
│  │ brew/apt/pacman/…   │          │
│  └─────────────────────┘          │
└────────────────────────────────────┘
```

No remote backend yet — the current version is a standalone TUI client with local data caching.

## CLI Mode

Every TUI action has a CLI equivalent. Install/uninstall/update accept `--dry-run`, which prints the exact command that would run without executing it:

```bash
tui-store search <query>        # search the catalog
tui-store install <name>        # install by app id
tui-store install <name> --dry-run   # show the exact command, run nothing
tui-store uninstall <name>      # uninstall
tui-store uninstall <name> --dry-run # show the uninstall command, run nothing
tui-store update <name>         # update single app
tui-store update --all          # update all installed
tui-store list-installed        # show installed apps
tui-store publish <path>        # publish a manifest
tui-store init <name>           # scaffold a manifest
tui-store sync                  # sync catalog data
tui-store doctor                # diagnose config, cache, and providers
tui-store help                  # keybinding reference
```

```bash
$ tui-store install bat --dry-run
Would install bat via cargo: $ cargo install bat
```

## Building

```bash
cargo build --release
cargo test                       # 68 tests
cargo clippy --all-targets -- -D warnings
```

## Project Structure

```
src/
  main.rs          — TUI event loop + rendering
  cache.rs         — SQLite cache (apps, favorites, history, versions)
  config.rs        — Config loading with environment overrides
  data.rs          — Seed data for demo/testing
  manifest.rs      — Manifest parsing and validation
  models.rs        — Shared types + security advisories
  providers.rs     — 12 provider adapters + detection
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
