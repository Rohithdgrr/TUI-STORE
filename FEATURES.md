# Features

## Implemented

### Search & Discovery

**Fuzzy Search** — Real-time filtering as you type via SQLite FTS5. Matches against app name, summary, description, keywords. Press `/` to focus, `Esc` to clear.

**Category Filter** — Press `c` to toggle. Shows per-category counts from current results. Categories: Cloud Tools, DevOps, Editors, File Management, Media, Networking, Productivity, Security, System Monitoring, Text Processing, Utilities, Version Control.

**Recent Searches** — Last 20 searches saved (deduplicated, capped at 10 in quick-list).

### App Detail

Rich detail view with: name, version, rating, review count, license, author, repository, categories, tags, platforms, description, and fetched README. Press `Enter` on any search result.

### Install / Update / Uninstall

- `i` — installs with auto-detected provider
- `x` — uninstalls
- `u` — batch update all installed packages
- Async with live output stream and a 300s command timeout

### Provider Support (12)

| Provider | Status |
|----------|--------|
| Homebrew | ✅ |
| APT | ✅ |
| Pacman | ✅ |
| DNF | ✅ |
| Snap | ✅ |
| Flatpak | ✅ |
| Cargo | ✅ |
| pip | ✅ |
| npm | ✅ |
| Go | ✅ |
| Winget | ✅ |
| Chocolatey | ✅ |

Auto-detected at startup via `which`. Provider priority configurable via `provider_order` in config (environment overrides supported).

### Favorites

`f` toggles favorite on any app (search, detail, installed views). `F` opens favorites view with navigation and unfavorite support. Persisted in SQLite.

### Install History

`h` opens history view. Shows app name, action (install/uninstall), success/failure, timestamp. Last 100 actions retained.

### Version Rollback

Every install records the app version in SQLite. Press `v` in detail view to see version history (version + date). Re-installing records a new entry.

### Security Scanner

Built-in advisory list checks app names against 10 known vulnerabilities (lodash, openssl, log4j, curl, axios, etc.). ⚠ badge in search results. Red banner with severity and affected versions in detail view. Framework extensible to OSV.dev / GHSA API.

### Terminal Screenshots

`S` in detail view renders the first screenshot. Tries `chafa` → `kitty icat` → prints URL. Apps with `screenshots` in their metadata trigger the keybinding hint.

### Batch Update

`u` from search screen updates all installed packages across all available providers. Shows per-app status.

### Configuration

Config file at standard location with:
- `provider_order` — preferred provider sequence
- Environment variable overrides for all fields

### CLI Mode

All TUI actions available as CLI subcommands:

```bash
tui-store search <query>          # search
tui-store install <name>          # install by id
tui-store uninstall <name>        # uninstall
tui-store update <name>|--all     # update
tui-store list-installed          # list installed
tui-store publish <path>          # publish manifest
tui-store init <name>             # scaffold manifest
tui-store sync                    # sync cache
tui-store help                    # keybinding reference
```

### Developer Publishing

- `tui-store init` scaffolds a manifest template
- `tui-store publish` validates and submits (TOML syntax, required fields, SPDX license, path safety checks)
- Manifest supports 12 providers with per-command customization
- SECURITY.md details the trust model

## Keybindings

| Key | Mode | Action |
|-----|------|--------|
| `/` | Search | Focus search input |
| `Esc` / `q` | Any | Back / Quit |
| `?` | Any | Toggle help |
| `Enter` | Search / Favorites | Open detail |
| `↑` / `k` | List views | Move up |
| `↓` / `j` | List views | Move down |
| `PgUp` / `PgDn` | Detail | Scroll faster |
| `g` / `Home` | Search | Top of list |
| `G` / `End` | Search | Bottom of list |
| `i` | Search / Detail | Install |
| `x` | Detail / Installed | Uninstall |
| `u` | Search | Update all |
| `f` | Search / Detail / Installed | Toggle favorite |
| `F` | Search | Favorites view |
| `h` | Search | Install history |
| `v` | Detail | Version history |
| `S` | Detail | Show screenshot |
| `c` | Search | Category filter |
| `s` | Search | Installed list |
| `y` | Confirm | Confirm action |
| `n` | Confirm | Cancel |
| `Tab` | Category picker | Close |

## Planned

- **Ratings & Reviews** — 1–5 star ratings and text reviews
- **Backend API** — REST API with PostgreSQL for sharing catalogs
- **User Accounts** — GitHub OAuth login
- **Verification Badges** — ✅ badges for trusted developers
- **Analytics** — Download counts, page views, developer dashboards
- **More providers** — Additional package managers as requested

## Security

- `validate_cmd` — rejects shell metacharacters (separators, redirection, globbing, expansion, quotes) and long commands
- `validate_path` — rejects `..` traversal and `~` expansion
- 300s command timeout
- `--dry-run` on CLI install/uninstall/update — shows the exact command without executing
- Built-in advisory list for known vulnerable packages (whole-token matching)
