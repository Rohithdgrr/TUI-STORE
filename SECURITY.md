# Security Policy

## Trust Model

TUI Store delegates execution to native package managers (brew, apt, pacman, etc.). It relies on their existing trust mechanisms (checksums, GPG, official repos).

## Input Validation

All user-supplied commands and paths are validated before use:

- **`validate_cmd`** — rejects commands containing dangerous shell characters: `;`, `|`, `` ` ``, `$`, `\`, `!`, `\n`, and commands exceeding 1024 characters
- **`validate_path`** — rejects paths containing `..` (directory traversal) or `~` (unexpanded home directory)

## Retry & Timeout

- Provider operations timeout after 300 seconds (configurable)
- Failed operations retry up to 3 times with exponential backoff (1s, 2s, 4s)

## Built-in Security Advisory Scanner

TUI Store ships with a built-in list of known vulnerable packages:

- Checks app names against an advisory database on search and detail views
- Shows ⚠ badge in search results for vulnerable packages
- Displays a red advisory banner in detail view with severity level and affected versions
- Current coverage: 10 advisories (lodash, openssl, log4j, curl, axios, tar, minimatch, undici, nth-check, node-fetch)
- Extensible via the `SecurityAdvisory` struct in `models.rs`

## Manifest Integrity

- Developers include `checksum` and `gpg_key` fields in manifests (optional)
- The "Verified" badge requires a valid signature matching a trusted developer account
- CI validates checksum format on publish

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
