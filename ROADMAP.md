# Roadmap

Phased development plan from MVP to v1.0 launch and beyond.

## Timeline

```
Jul  Aug  Sep  Oct  Nov  Dec  Jan  Feb  Mar  Apr  May  Jun  Jul  Aug  Sep  Oct
2026 2026 2026 2026 2026 2026 2027 2027 2027 2027 2027 2027 2027 2027 2027 2027
├──── Phase 0 ────┤
     ├────────── Phase 1 ──────────┤
               ├──── Phase 2 ────┤
                         ├──── Phase 3 ────┤
                                   ├── Phase 4 ──┤
                                                        ├─── Expansion ────┤
```

## Phase 0 — Research & MVP (Months 1–3)

**Goal: Validate the concept and build a working prototype.**

- [ ] Finalize requirements through community surveys (Reddit, HN, GitHub Discussions)
- [ ] Build core team: 2 Rust devs, 1 backend dev, 1 designer
- [ ] Scaffold Rust TUI shell with ratatui + crossterm
- [ ] Implement 2–3 package provider adapters (e.g., Homebrew, APT, Cargo)
- [ ] Basic search UI with local filtering
- [ ] One-key install/uninstall MVP
- [ ] Set up backend scaffold with database schema
- [ ] Define manifest schema (TOML)
- [ ] Write ADRs for key architectural decisions

**Deliverable:** Demo video of installing a tool via TUI with a hardcoded app list.

## Phase 1 — Core Features (Months 4–9)

**Goal: Build the primary user experience.**

- [ ] Fuzzy search across catalog with category/tag filtering
- [ ] Rich app detail pages (description, metadata, install commands)
- [ ] Full install/update/uninstall lifecycle across all implemented providers
- [ ] Backend API: search, app CRUD, categories
- [ ] PostgreSQL with full-text search (tsvector)
- [ ] Local SQLite cache for offline browsing
- [ ] Provider detection and auto-selection based on OS
- [ ] Install queue with progress display and sudo handling

**Deliverable:** Private alpha — invited users can search and install real apps.

## Phase 2 — Community & Content (Months 10–12)

**Goal: Enable the developer ecosystem.**

- [ ] User accounts with GitHub OAuth
- [ ] Developer CLI: `tui-store login/init/publish/update`
- [ ] Manifest validation on publish (CI checks)
- [ ] Reviews and ratings (1–5 stars + text)
- [ ] Categories system and curated collections
- [ ] Verification badges for trusted developers
- [ ] App submission moderation queue
- [ ] Developer dashboard with app management

**Deliverable:** First third-party developers can publish apps. Public beta.

## Phase 3 — Polish & Scale (Months 13–15)

**Goal: Production readiness and expanded ecosystem.**

- [ ] Screenshot/GIF support in app pages (image rendering in TUI)
- [ ] Remaining package providers: pip, npm, Go, Snap, Flatpak
- [ ] Analytics pipeline: page views, installs, developer stats
- [ ] Optimize search performance (indexing, caching)
- [ ] Error handling polish (network failures, provider errors)
- [ ] Automated testing with Docker for each provider
- [ ] Documentation: user guide, developer guide, FAQ
- [ ] Accessibility pass (screen reader support, color contrast)

**Deliverable:** Release candidate — feature-complete for v1.0.

## Phase 4 — Launch (Months 16–17)

**Goal: Public v1.0 release.**

- [ ] v1.0 release tag
- [ ] Marketing: blog posts, HN/Reddit posts, conference talks
- [ ] Website with project documentation
- [ ] Package submission to cargo (crates.io)
- [ ] Community onboarding guide
- [ ] Performance benchmarking and optimization

**Deliverable:** `cargo install tui-store` works. First 100 apps in catalog.

## Expansion (Post-v1.0)

- **Monetization:** Donation/sponsorship buttons, premium developer accounts, paid apps with Stripe integration
- **Windows support:** Native Windows (not just WSL) via Scoop/Winget providers
- **Plugin system:** Extensible provider framework for third-party taps
- **Mobile/web:** Companion web UI for browsing on phone
- **Recommendations engine:** ML-based "you might also like" based on install patterns
- **Social features:** Follow developers, activity feed, app collections

## Current Status

**Phase 0** — Research and MVP in progress. See [project board](https://github.com/your-org/tui-store/projects) for current tasks.
