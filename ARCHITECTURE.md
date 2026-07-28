# Architecture

## Design Goals

- **Instant startup** — sub-50ms to interactive
- **Small binary** — target < 5MB compressed
- **Low memory** — cache on disk, not in RAM
- **Zero unnecessary dependencies** — every crate must justify its weight

## Client (Rust TUI)

```
┌──────────────────────────────────────┐
│          TUI Store Client            │
│                                      │
│  ┌────────┐  ┌────────┐  ┌────────┐ │
│  │ Search  │  │ App    │  │Install │ │
│  │ Screen  │  │ Page   │  │ Queue  │ │
│  └────┬───┘  └───┬────┘  └───┬────┘ │
│       │           │           │       │
│  ┌────┴───────────┴───────────┴────┐ │
│  │         Event Loop              │ │
│  │  (crossterm input, ratatui      │ │
│  │   render at 60fps)              │ │
│  └───────────────┬─────────────────┘ │
│                  │                    │
│  ┌───────────────┴─────────────────┐ │
│  │         Local Cache (SQLite)    │ │
│  │  - Compressed index from CDN   │ │
│  │  - Offline browsing            │ │
│  └───────────────┬─────────────────┘ │
│                  │                    │
│  ┌───────────────┴─────────────────┐ │
│  │      Installer Shim            │ │
│  │  Spawns: brew/apt/pacman/cargo │ │
│  │  Handles sudo prompts in-pane  │ │
│  └────────────────────────────────┘ │
└──────────────────┬───────────────────┘
                   │ HTTP (JSON)
┌──────────────────▼───────────────────┐
│            Backend                    │
│                                      │
│  ┌────────┐  ┌────────┐  ┌────────┐ │
│  │  API   │  │  Auth  │  │Search  │ │
│  │ Layer  │  │Service │  │(FTS5)  │ │
│  └────┬───┘  └───┬────┘  └───┬────┘ │
│       │           │           │       │
│  ┌────┴───────────┴───────────┴────┐ │
│  │        PostgreSQL               │ │
│  │  (apps, users, reviews)         │ │
│  └────────────────────────────────┘ │
│                                      │
│  ┌────────────────────────────────┐  │
│  │      CDN (compressed dumps,    │  │
│  │       screenshots, metadata)   │  │
│  └────────────────────────────────┘  │
└──────────────────────────────────────┘
```

### Rendering Pipeline

Threading: render thread + input thread. No lock contention. Event loop polls input at 60fps, re-renders only on change.

### TUI Toolkit

- **ratatui** (tui-rs fork) — lightweight, no GPU, no canvas
- **crossterm** — cross-platform terminal control, no ncurses dependency
- **syntect** — syntax highlighting for code snippets in app pages

### Provider Adapters

Each package manager is a trait implementation. Available adapters are probed at runtime (`which brew`). No static linking to package managers.

```rust
trait Provider {
    fn name(&self) -> &str;
    fn search(&self, q: &str) -> Result<Vec<Package>>;
    fn install(&self, pkg: &str) -> Result<()>;
    fn uninstall(&self, pkg: &str) -> Result<()>;
    fn update(&self, pkg: &str) -> Result<()>;
    fn list_installed(&self) -> Result<Vec<String>>;
}
```

### Performance Budget

| Operation | Target |
|-----------|--------|
| Startup to interactive | < 50ms |
| Search query | < 100ms |
| App page load (cached) | < 20ms |
| Index sync (full) | < 5s over 10Mbps |
| Binary size | < 5MB compressed |
| Memory (idle) | < 20MB |
| Memory (browsing) | < 50MB |

### CLI vs TUI

Same binary. `tui-store` with no args launches TUI. Subcommands (`search`, `install`, `update`, `publish`) run in CLI mode. No separate code paths — the TUI is a view layer over the same command engine.

## Backend API

```
GET    /api/v1/apps              — search/list
GET    /api/v1/apps/:id          — detail
POST   /api/v1/apps              — publish (auth)
PUT    /api/v1/apps/:id          — update (auth)
DELETE /api/v1/apps/:id          — remove (admin)
GET    /api/v1/apps/:id/reviews  — reviews
POST   /api/v1/apps/:id/reviews  — submit review (auth)
GET    /api/v1/categories        — categories
```

Search uses PostgreSQL `tsvector` on the server, SQLite FTS5 in the client cache. No separate search engine dependency.

## Data Model

```
USER (id, username, email, role)
  │
  │ publishes
  ▼
APP (id, name, slug, summary, description, homepage, license,
     icon_url, verified, featured, created_at)
  │
  ├── CATEGORY (many-to-many via app_categories)
  ├── VERSION (version, changelog, checksum)
  ├── REVIEW (user_id, rating 1-5, body, moderated)
  ├── INSTALL (user_id, version, platform)
  └── PROVIDER (name, install_command, package_name)
```

## Security

- Trust delegated to native package managers (GPG, checksums, official repos)
- Manifest signing via GPG for verified badges
- No sandbox — assumes open-source trust model
- Automated CI validation on publish (manifest format, reachable URLs, license compliance)
