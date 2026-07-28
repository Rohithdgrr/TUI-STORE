# Features

Every feature in TUI Store is measured against three criteria: **fast, simple, efficient**. If a feature can't be all three, it doesn't ship.

## Search & Discovery

### Fuzzy Search
Real-time filtering as you type. Matches against app name, summary, description, and keywords. No pagination — results update instantly.

- **Key binding:** `/` to focus search, `Esc` to clear
- **Performance:** < 100ms per query on a catalog of 10,000+ apps
- **Implementation:** SQLite FTS5 locally, PostgreSQL `tsvector` on server

### Category Browser
Press `C` to toggle category filter. Categories: Cloud Tools, DevOps, Editors, File Management, Media, Networking, Productivity, Security, System Monitoring, Text Processing, Utilities, Version Control.

Selected category narrows search results. Press `C` again to clear.

### Trending & Featured
The home screen shows:
- **Trending** — apps with the most installs in the last 7 days
- **Featured** — editor-curated picks (badged with ⭐)
- **Recent** — newly added or updated apps

No infinite scroll. One screen, everything visible.

## App Pages

Each app has a dedicated detail view. Press `Enter` on any search result.

```
╭─ fd ─────────────────────────────────────────────────╮
│ Fast file finder                    ★★★★☆  4.8 (45)  │
│ ───────────────────────────────────────────────────── │
│ A simple, fast, and user-friendly alternative to      │
│ 'find'. Written in Rust.                              │
│                                                       │
│ Author: sharkdp     License: MIT/Apache 2.0           │
│ Repo: github.com/sharkdp/fd                          │
│                                                       │
│ [i] Install  [u] Update  [x] Uninstall  [r] Reviews  │
│                                                       │
│ Installed: ✓ v9.0.0  |  Platform: linux/macos/windows │
╰──────────────────────────────────────────────────────╯
```

Shows: name, summary, rating, description, author, license, repo, install status, and action keys.

No scrolling required — everything fits in the viewport.

## Install / Update / Uninstall

All operations are exactly **one keypress** from the app page.

| Key | Action |
|-----|--------|
| `i` | Install. Auto-detects best package manager for your OS. |
| `u` | Update to latest version. |
| `x` | Uninstall. |

- **Auto-detect:** Probes available managers at startup (`brew`, `apt`, `pacman`, `cargo`, etc.) and picks the first match
- **Sudo handling:** Opens a password prompt inline in the TUI (no terminal switching)
- **Progress:** Shows real-time output from the package manager in a split pane
- **Status tracking:** Marks app as installed with version number after success

### Batch Update

Press `U` from the home screen to update all installed apps:

```
═══ Updating all installed apps ═══
✓ fzf: 0.27.0 → 0.28.0 (brew)
✓ ripgrep: 13.0.0 → 14.0.0 (cargo)
✗ bat: failed (brew update failed, retry?)
─── 2 succeeded, 1 failed ───
```

## Ratings & Reviews

The first CLI store to add social proof.

### Rating
From the app page, press `r` to open reviews. Press `1`–`5` to rate.

### Reviews
- Write a review (plain text, max 500 chars)
- Edit your review (press `e`)
- Flag inappropriate reviews (press `!`)
- Reviews appear sorted: highest-rated first

### Moderation

Admins and trusted reviewers can:
- Hide reviews (they remain in DB, hidden from UI)
- Ban users who repeatedly violate guidelines

## Developer Publishing

### Login

```bash
tuistore login          # OAuth via GitHub
tuistore login --token  # or use an API token
```

### Init

```bash
tuistore init mytool    # generates app.toml template
```

### Publish

```bash
tuistore publish app.toml   # submits + validates
```

Validates: TOML syntax, required fields, SPDX license, reachable homepage, no name conflicts.

New developers' apps go into a **pending review** queue. After 3 approved apps, publishing is auto-approved.

### Update

```bash
tuistore publish app.toml   # same command, detects version change
```

### Verification Badge

Apps from trusted developers show a ✅ badge. Requirements:
- GPG-signed manifest
- Active GitHub account linked
- At least 3 published apps with no moderation flags

## Offline Cache

```bash
tuistore sync   # fetch latest catalog
```

- Compressed SQLite dump from CDN (~2MB for 10,000 apps)
- Full search and browsing work offline
- Auto-syncs every 24 hours (configurable)
- Install/update still require network (delegated to package managers)

## Provider Adapters

| Provider | Status | Detection |
|----------|--------|-----------|
| Homebrew | ✅ | `which brew` |
| APT | ✅ | `which apt-get` |
| Pacman | ✅ | `which pacman` |
| Cargo | ✅ | `which cargo` |
| pip | ✅ | `which pip3` |
| npm | ✅ | `which npm` |
| Go | ✅ | `which go` |
| Snap | ◐ Planned | — |
| Flatpak | ◐ Planned | — |
| Chocolatey | ◐ Planned | — |
| Scoop | ◐ Planned | — |

Each adapter is a single file implementing the `Provider` trait. Probing is done once at startup and cached.

## Cross-Platform

| Platform | Support |
|----------|---------|
| Linux (x86_64, aarch64) | ✅ Full |
| macOS (Intel, Apple Silicon) | ✅ Full |
| Windows (WSL) | ✅ |
| Windows (native, MSVC) | ◐ Planned |
| Termux (Android) | ◐ Planned |

## CLI Mode

Every TUI action has a CLI equivalent:

```bash
tuistore search fzf              # JSON or table output
tuistore install ripgrep         # install and exit
tuistore update --all            # batch update
tuistore uninstall bat           # remove
tuistore list installed          # show installed
tuistore list trending           # show trending
tuistore sync                    # refresh cache
tuistore info fd                 # show app detail
```

CLI mode is ideal for scripting and automation. The TUI is just a view layer over the same engine.

## Performance Budget

| Metric | Target | Measured |
|--------|--------|----------|
| Startup to interactive | < 50ms | — |
| Search response | < 100ms | — |
| App page load (cached) | < 20ms | — |
| Full catalog sync | < 5s (10Mbps) | — |
| Binary size | < 5MB | — |
| Memory (idle) | < 20MB | — |
| Memory (browsing) | < 50MB | — |
| TUI render rate | 60fps | — |

These are hard targets. Regressions are bugs.

## What's Explicitly NOT Included

Features deliberately excluded to keep the project fast and simple:

- **Account profiles / avatars** — login is functional, no social network features
- **Notifications** — no push, no email, no in-app alerts
- **Plugin system** — not until there are 3+ clear use cases
- **Themes / skins** — one dark theme, one light theme, no more
- **Web UI** — TUI only, the web is someone else's project
- **Mobile app** — not the target
- **Desktop notifications** — terminal is the notification
