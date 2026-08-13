# Security Policy

## Trust Model

TUI Store delegates execution to native package managers (brew, apt, pacman, etc.). It relies on their existing trust mechanisms (checksums, GPG, official repos).

## Input Validation

All user-supplied commands and paths are validated before use:

- **`validate_cmd`** — rejects commands containing shell metacharacters: `;`, `|`, `&`, `$`, backticks, `<`, `>`, `*`, `?`, `!`, `{`, `}`, `(`, `)`, `[`, `]`, `~`, `#`, quotes, and newlines; commands exceeding 4096 bytes are rejected
- **`validate_path`** — rejects paths containing `..` (directory traversal) or `~` (unexpanded home directory)

## Command Execution

- Validated manifest commands are **tokenized and executed directly** (no shell), so shell metacharacters can never be interpreted
- On Windows, `.cmd`/`.bat` shims (npm, winget, choco) run through `cmd.exe`
- Provider shims invoke package managers with explicit argument arrays, never concatenated shell strings

## Timeout & Retry

- Provider operations timeout after 300 seconds
- Retries with exponential backoff (1s, 2s, 4s, 3 attempts) apply to README fetching only

## Built-in Security Advisory Scanner

TUI Store ships with a built-in list of known vulnerable packages:

- Checks app names against an advisory database on search and detail views
- Shows ⚠ badge in search results for vulnerable packages
- Displays a red advisory banner in detail view with severity level and affected versions
- Current coverage: 10 advisories (lodash, openssl, log4j, curl, axios, tar, minimatch, undici, nth-check, node-fetch)
- Extensible via the `SecurityAdvisory` struct in `models.rs`

## Manifest Integrity

- Manifests are validated locally by `tui-store publish` (schema, SPDX license, categories, limits)
- Commands must not contain shell metacharacters and run without a shell
- Signature/checksum verification is not implemented yet — see the roadmap

## Reporting Vulnerabilities

**Do not open public issues for security vulnerabilities.**

Report privately to the repository maintainer via GitHub Issues or email.

You can expect:
- Acknowledgment within 48 hours
- An assessment and mitigation plan within 5 business days

## Scope

- The TUI Store client code
- The manifest schema and publish pipeline

Out of scope:
- Third-party apps listed in the store
- Package managers invoked by the provider shims
- System-level vulnerabilities
