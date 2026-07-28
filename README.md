# TUI Store

**A keyboard-first marketplace for CLI/TUI apps — discover, rate, install, and update terminal tools from one place.**

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.70%2B-blue)](https://www.rust-lang.org)
[![PRs Welcome](https://img.shields.io/badge/PRs-welcome-brightgreen)](CONTRIBUTING.md)

---

## Why

Terminal-based utilities are flourishing, but discoverability and installation remain fragmented. Developers rely on GitHub, "awesome" lists, and package managers (apt/brew/pip) to find new tools. There's no unified place to browse, rate, compare, and install CLI/TUI apps across ecosystems.

TUI Store bridges that gap — a cross-platform, keyboard-driven marketplace that works like an app store, but for your terminal.

## Vision

A Rust-powered TUI + CLI that unifies discovery and installation of CLI/TUI tools across all package managers. Users search by name, category, or tags; browse curated lists; view rich app pages with descriptions, screenshots, ratings, and reviews; and install or update software with a single keystroke — regardless of the underlying packaging system. Developers get accounts, a CLI publish workflow, verification badges, and download analytics.

## Features

| Feature | Description |
|---------|-------------|
| **Fuzzy Search** | Full-text search across names, descriptions, tags — filtered by category, language, or provider |
| **Rich App Pages** | Description, homepage, author, license, screenshots/GIFs, version history, dependencies |
| **One-Key Install** | Auto-detects OS & package manager — runs the correct install command |
| **Multi-Provider** | Homebrew, APT, Pacman/AUR, Cargo, pip, npm, `go install`, Snap, Flatpak |
| **Ratings & Reviews** | 1–5 star ratings and text reviews — social proof for CLI tools |
| **Verification Badges** | "Verified" and "Official" badges for trusted developers |
| **Developer CLI** | `tui-store publish` with manifest files, CI/CD integration |
| **Offline Cache** | Local metadata index via SQLite for offline browsing |
| **Bulk Update** | Update all installed tools across managers in one command |
| **Analytics** | Download counts, page views, developer dashboards |

## Quick Start

```bash
# Install via cargo (once available)
cargo install tui-store

# Launch the TUI
tui-store

# Or use CLI directly
tui-store search fzf
tui-store install ripgrep
tui-store update --all
```

### Building from source

```bash
git clone https://github.com/your-org/tui-store
cd tui-store
cargo build --release
./target/release/tui-store
```

## Screenshots

*(Coming soon — TUI mockups in `assets/`)*

## Ecosystem / Provider Support

| Provider  | Status |
|-----------|--------|
| Homebrew  | ✅ Done |
| APT       | ✅ Done |
| Pacman/AUR| ✅ Done |
| Cargo     | ✅ Done |
| pip/PyPI  | 🔄 In Progress |
| npm       | 📋 Planned |
| Go install| 📋 Planned |
| Snap      | 📋 Planned |
| Flatpak   | 📋 Planned |

## Architecture (at a glance)

```
┌─────────────┐     REST/GraphQL     ┌──────────────────┐
│  TUI Client  │ ◄─────────────────► │   Backend API    │
│  (Rust TUI)  │                     │   (Rust/Axum)    │
│              │                     │                  │
│  ┌─────────┐ │                     │  ┌────────────┐  │
│  │ Install │ │                     │  │ PostgreSQL │  │
│  │  Shims  │ │                     │  │ + Search   │  │
│  └────┬────┘ │                     │  └────────────┘  │
│       │      │                     └──────────────────┘
│  ┌────▼────┐ │                            │
│  │  Local  │ │                     ┌──────▼──────┐
│  │  Cache  │ │                     │  CDN / S3   │
│  └─────────┘ │                     │ (assets)    │
└──────┬───────┘                     └─────────────┘
       │
       ▼
brew / apt / pacman / cargo / pip / npm / go
```

See [ARCHITECTURE.md](ARCHITECTURE.md) for the full technical design.

## For Developers

Publishing an app is a CLI workflow:

```bash
tui-store login              # Authenticate with GitHub OAuth
tui-store init myapp         # Generate manifest template (TOML)
# Edit myapp.toml with metadata and install commands
tui-store publish myapp.toml # Submit to the catalog
```

Your app gets a detail page with ratings, reviews, install analytics, and (optionally) a verified badge. Integrate publishing into your CI/CD:

```yaml
# .github/workflows/publish.yml
on:
  release:
    types: [published]
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - run: tui-store publish app.toml
        env:
          TUI_STORE_TOKEN: ${{ secrets.TUI_STORE_TOKEN }}
```

See [MANIFEST_SPEC.md](MANIFEST_SPEC.md) for the full manifest format.

## Roadmap

| Phase | Timeline | Highlights |
|-------|----------|------------|
| **0 — Research & MVP** | Months 1–3 | Requirements, team, basic TUI shell, 2–3 package systems |
| **1 — Core Features** | Months 4–9 | Search across ecosystems, install/update/uninstall, backend API |
| **2 — Community** | Months 10–12 | User accounts, developer publish, reviews, badges |
| **3 — Polish & Scale** | Months 13–15 | Screenshots, offline cache, remaining managers, analytics |
| **4 — Launch** | Months 16–17 | v1.0 release, marketing, documentation |

See [ROADMAP.md](ROADMAP.md) for details.

## Contributing

We welcome contributions! See [CONTRIBUTING.md](CONTRIBUTING.md) to get started.

## License

MIT — see [LICENSE](LICENSE).

## Related Projects

- [tuistore](https://github.com/gheat/tuistore) — Python TUI, one-key install for ~800 apps
- [Termux App Store](https://github.com/termux/termux-app) — Android TUI package manager
- [Plaza](https://github.com/plaza-app/plaza) — Cross-distro TUI package manager
- [TRX](https://github.com/trx-rs/trx) — Rust TUI search across brew/pacman/apt
- [fex](https://github.com/fex-tui/fex) — Multi-provider TUI frontend
