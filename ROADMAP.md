# Roadmap

## Current Status

**MVP complete.** 12 providers, full-text search, install/update/uninstall, favorites, history, security scanner, version rollback, terminal screenshot support, async install with timeout, config system, and CLI mode.

## Completed

### Search & Discovery
- [x] Full-text search via SQLite FTS5
- [x] Category filtering with per-category counts
- [x] Recent searches (deduplicated, capped)
- [x] Search with keyboard shortcuts (arrow keys, vim bindings, home/end)

### App Pages
- [x] Rich detail view (metadata, description, README)
- [x] Rating display (format_rating)
- [x] Screenshot URLs display
- [x] Version display

### Install / Update / Uninstall
- [x] Async install with live output streaming
- [x] Auto-detected package manager
- [x] Timeout (300s)
- [x] Batch update all installed packages (real update commands via provider shims)
- [x] Uninstall from detail and installed views
- [x] Status tracking (installed vs available)

### Provider Support
- [x] Homebrew
- [x] APT
- [x] Pacman
- [x] DNF
- [x] Snap
- [x] Flatpak
- [x] Cargo
- [x] pip (pip3 fallback)
- [x] npm
- [x] Go
- [x] Winget
- [x] Chocolatey
- [x] Configurable provider priority

### Favorites & History
- [x] Toggle favorite (search, detail, installed)
- [x] Favorites view with navigation
- [x] Install history with success/failure tracking
- [x] SQLite persistence

### Version Rollback
- [x] Version recording on every install
- [x] Version history display in detail view

### Security
- [x] built-in advisory list (10 known vulnerabilities)
- [x] ⚠ badges in search results (whole-token matching)
- [x] Red advisory banner in detail view
- [x] `validate_cmd` — rejects separators, redirection, globbing, expansion, quotes
- [x] `validate_path` — traversal/tilde rejection
- [x] Input length limits
- [x] `--dry-run` — prints the exact command without executing
- [x] SQLite WAL mode + busy timeout for concurrent writes
- [x] Shell-free execution: validated commands are tokenized and spawned directly
- [x] Cross-platform provider detection (no `which` dependency; Windows `.cmd` shims)

### Install / Uninstall correctness
- [x] Uninstall uses the *uninstall* command (derived per provider, or explicit `[uninstall]` in manifests)
- [x] `[uninstall]` manifest table support (explicit overrides derived)

### CLI
- [x] `search`, `install`, `uninstall`, `update`, `list-installed`
- [x] `--dry-run` on `install` / `uninstall` / `update`
- [x] `doctor` — environment + provider diagnostics
- [x] `publish`, `init` — manifest workflow
- [x] `sync` — cache refresh
- [x] `help` — keybinding reference

### Testing
- [x] 60 unit tests (cache, models, providers, manifests, validation)
- [x] Clean clippy (`cargo clippy --all-targets -- -D warnings`) + format

### Configuration
- [x] TOML config file with environment overrides
- [x] `provider_order` — provider priority

### Developer Publishing
- [x] Manifest scaffolding (`tui-store init`)
- [x] Manifest validation (`tui-store publish`)
- [x] Path and command safety checks

## In Progress

- [x] Terminal screenshot rendering via chafa/kitty/URL fallback (TUI suspends while drawing)
- [ ] Expand built-in advisory database or integrate OSV.dev API

## Planned

### Short-term
- [ ] Ratings & reviews (1–5 stars + text)
- [ ] More comprehensive screenshot support (multiple images, GIFs)
- [ ] Per-app version rollback (install specific old version)
- [ ] Configurable cache path and timeouts

### Medium-term
- [ ] Backend API (Rust/Axum) for sharing catalogs
- [ ] PostgreSQL + FTS5 for server-side search
- [ ] User accounts with GitHub OAuth
- [ ] Verification badges for trusted developers
- [ ] Download analytics and page views
- [ ] Windows Terminal image protocol support

### Long-term
- [ ] Plugin system for third-party provider taps
- [ ] Companion web UI for mobile browsing
- [ ] Recommendation engine based on install patterns
- [ ] Package signing and trust delegation
