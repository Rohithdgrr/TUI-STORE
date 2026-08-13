# Architecture

## Design Goals

- **Instant startup** — sub-50ms to interactive
- **Small binary** — minimal dependencies
- **Low memory** — cache on disk (SQLite), not in RAM
- **Zero unnecessary dependencies** — every crate must justify its weight

## Current Architecture

Standalone TUI client with local SQLite cache and provider shims. No remote backend.

```
┌──────────────────────────────────────────┐
│              Event Loop                   │
│  crossterm input → ratatui render 60fps  │
│                                           │
│  ┌──────────┐  ┌──────────┐  ┌────────┐  │
│  │  Search   │  │  Detail  │  │ Help / │  │
│  │  Screen   │  │  Page    │  │ Favorites│  │
│  └─────┬────┘  └────┬─────┘  │ History│  │
│        │             │        └───┬────┘  │
│  ┌─────┴─────────────┴────────────┴──┐    │
│  │          TuiState                  │    │
│  │  (results, installed, favorites,  │    │
│  │   history, detail, cache handle)  │    │
│  └─────────────┬────────────────────┘    │
│                │                          │
│  ┌─────────────▼────────────────────┐    │
│  │         Cache (SQLite)            │    │
│  │  ┌─────────┐ ┌───────────────┐  │    │
│  │  │  apps   │ │ install_history│  │    │
│  │  │  apps_fts│ │ favorites    │  │    │
│  │  │  versions│ │ recent_      │  │    │
│  │  │         │ │  searches    │  │    │
│  │  └─────────┘ └───────────────┘  │    │
│  └─────────────┬────────────────────┘    │
│                │                          │
│  ┌─────────────▼────────────────────┐    │
│  │       Provider Shims              │    │
│  │  brew │ apt │ pacman │ dnf │ …   │    │
│  │  Spawns subprocess, pipes output │    │
│  │  Timeout for reliability          │    │
│  └──────────────────────────────────┘    │
└──────────────────────────────────────────┘
```

## Key Components

### `main.rs` — Event Loop + Rendering

- **Input**: crossterm event polling (non-blocking)
- **Render**: ratatui Frame, ~60fps, incremental re-render on state change only
- **State**: `TuiState` struct holds all UI state (search results, selected indices, modes, etc.)
- **Modes**: `Search`, `Detail`, `Confirm`, `Progress`, `Installed`, `Favorites`, `History`, `Help`

### `cache.rs` — SQLite Local Cache

Tables:
- `apps` — full app catalog with all metadata (FTS5 indexed via `apps_fts`)
- `versions` — install version history (20 per app, auto-pruned)
- `favorites` — favorited app ids
- `install_history` — install/uninstall actions (100-entry retention)
- `recent_searches` — search queries (20-entry retention)

### `providers.rs` — Provider Adapters

```rust
pub trait Provider {
    fn name(&self) -> &str;
    fn available(&self) -> bool;          // which <name>
    fn install(&self, pkg: &str) -> Result<()>;
    fn uninstall(&self, pkg: &str) -> Result<()>;
    fn update(&self, pkg: &str) -> Result<()>;
    fn list_installed(&self) -> Result<Vec<String>>;
}
```

12 implementations, probed at startup, sorted by configurable priority.

### `models.rs` — Shared Types

- `App` — full app data model (id, name, summary, description, version, screenshots, rating, install_commands, etc.)
- `SecurityAdvisory` — advisory struct for built-in vulnerability scanner
- `known_advisories()` — returns list of 10 known vulnerabilities

### `config.rs` — Configuration

TOML config file at standard location. `provider_order` field controls provider priority. Environment variables override file values.

### `manifest.rs` — Manifest Parser

Validates TOML manifests for publishing. Checks: required fields, SPDX license, path safety, command safety.

## Provider Detection

At startup, `detect_providers()` runs `which <name>` for all 12 providers. Returns sorted list based on:
1. `provider_order` config (if set, providers listed first get priority)
2. Availability (must be installed on the system)

When installing, the first available provider matching the app's `install_commands` is used.

## Security

- `validate_cmd()` — rejects shell metacharacters (separators, redirection, globbing, expansion, quotes)
- `validate_path()` — rejects `..` traversal and `~` expansion
- Commands are tokenized and executed directly (no shell); provider shims use argument arrays
- Timeout (300s) on all provider operations
- Built-in advisory list checked against app names (whole-token match) on search and detail

## Offline Operation

Full catalog search and browsing works offline. Only install/update/uninstall require network (delegated to the native package manager).

## Database Schema

```sql
apps (id, name, summary, description, homepage, author, license,
      categories, keywords, platforms, rating, review_count,
      verified, install_commands, icon_url, screenshots, version,
      installed, installed_version)

apps_fts (VIRTUAL TABLE — FTS5 on name, summary, description, keywords)

favorites (app_id, created_at)
versions (id, app_id, version, installed_at)
install_history (id, app_id, app_name, action, success, details, created_at)
recent_searches (id, query, searched_at)
```
