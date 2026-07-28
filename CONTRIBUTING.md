# Contributing

We welcome contributions from everyone. This document outlines the development workflow and standards.

## Getting Started

1. Fork the repository and clone it locally.
2. Install Rust 1.70+ via [rustup](https://rustup.rs).
3. Build the project: `cargo build`
4. Run tests: `cargo test`

## Development Setup

```bash
# Clone your fork
git clone https://github.com/your-username/tui-store.git
cd tui-store

# Build
cargo build

# Run the TUI
cargo run

# Run all tests
cargo test

# Lint
cargo clippy --all-targets --all-features -- -D warnings

# Format
cargo fmt --all --check
```

## Project Structure

```
src/
  client/      — TUI and CLI frontend
    ui/        — ratatui screens (search, detail, install queue)
    cli/       — clap command definitions
    cache/     — SQLite local cache
    install/   — provider adapter implementations
  backend/     — API server (Rust/Axum)
    api/       — REST endpoints
    db/        — PostgreSQL models and migrations
    auth/      — GitHub OAuth
    search/    — Full-text search
    analytics/ — Usage tracking
  common/      — Shared types (App, Version, User, etc.)
```

## Coding Standards

- Format with `cargo fmt` before committing.
- Run `cargo clippy` — no warnings allowed.
- Follow existing patterns. Avoid unnecessary abstractions.
- Use `anyhow` for error handling in binaries, `thiserror` in libraries.
- Prefer standard library over adding dependencies.
- Tests should accompany non-trivial logic (use `assert`-based self-checks; no test framework required for simple cases).

## Pull Request Process

1. Create a feature branch from `main`.
2. Make your changes. Keep diffs small — one feature per PR.
3. Ensure `cargo test`, `cargo clippy`, and `cargo fmt` pass.
4. Open a PR with a clear description of the change and motivation.
5. A maintainer will review. Address feedback if requested.

## Adding a New Package Provider

1. Create a module in `src/client/install/providers/` implementing the `Provider` trait.
2. Detect availability at runtime (e.g., `which brew`).
3. Implement `search`, `install`, `uninstall`, `update`, `list_installed`.
4. Register the provider in the provider registry.
5. Add tests using Docker images for CI.

## Reporting Issues

- Check existing issues before filing a duplicate.
- Include your OS, package manager versions, and steps to reproduce.
- For feature requests, describe the use case and why existing approaches don't cover it.

## Code of Conduct

This project follows a [Code of Conduct](CODE_OF_CONDUCT.md). Be respectful and constructive.
