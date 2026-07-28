# Contributing

## Getting Started

1. Fork and clone the repo.
2. Install Rust 1.70+ via [rustup](https://rustup.rs).
3. Build: `cargo build`
4. Run tests: `cargo test`
5. Lint: `cargo clippy --all-targets -- -D warnings`
6. Format: `cargo fmt --all --check`

## Project Structure

```
src/
  main.rs       — TUI event loop, rendering, CLI dispatch
  cache.rs      — SQLite cache (apps, favorites, history, versions, searches)
  config.rs     — Config loading (TOML + env overrides)
  data.rs       — Seed/app data
  manifest.rs   — Manifest parsing and validation
  models.rs     — Shared types (App, SecurityAdvisory) + advisory list
  providers.rs  — Provider trait + 12 adapter implementations
```

## Coding Standards

- Format with `cargo fmt` before committing.
- Run `cargo clippy` — no warnings allowed.
- Follow existing patterns. Avoid unnecessary abstractions.
- Use `anyhow` for error handling.
- Prefer standard library over adding dependencies.
- Tests accompany non-trivial logic. Use `assert`-based checks in `#[cfg(test)]` modules.

## Pull Request Process

1. Create a feature branch from `main`.
2. Keep diffs small — one feature per PR.
3. Ensure `cargo test`, `cargo clippy`, and `cargo fmt` pass.
4. Open a PR with a clear description and motivation.

## Adding a New Package Provider

1. Add a struct implementing the `Provider` trait in `src/providers.rs`:

```rust
pub struct MyProvider;

impl Provider for MyProvider {
    fn name(&self) -> &str { "my-provider" }
    fn available(&self) -> bool { which("my-cmd") }
    fn install(&self, pkg: &str) -> Result<()> { run("my-cmd", &["install", pkg]) }
    fn uninstall(&self, pkg: &str) -> Result<()> { run("my-cmd", &["uninstall", pkg]) }
    fn update(&self, pkg: &str) -> Result<()> { run("my-cmd", &["update", pkg]) }
    fn list_installed(&self) -> Result<Vec<String>> {
        let out = Command::new("my-cmd").arg("list").output()?;
        Ok(String::from_utf8_lossy(&out.stdout).lines().map(|s| s.to_string()).collect())
    }
}
```

2. Add to `detect_providers()` in the `candidates` vec.
3. Add to `provider_order` default in `config.rs`.
4. Add a test in the `#[cfg(test)] mod tests` block.

## Reporting Issues

- Check existing issues before filing a duplicate.
- Include your OS, package manager versions, and steps to reproduce.
- For feature requests, describe the use case.

## Code of Conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Be respectful and constructive.
