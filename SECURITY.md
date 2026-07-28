# Security Policy

## Trust Model

The TUI Store delegates execution to native package managers (brew, apt, pacman, etc.). We rely on their existing trust mechanisms (checksums, GPG, official repos).

## Manifest Integrity

- Developers can include SHA256 checksums and GPG signatures in manifests
- The "Verified" badge requires a valid signature matching a trusted developer account
- CI validates checksum format on publish

## Reporting Vulnerabilities

**Do not open public issues for security vulnerabilities.**

Report privately to `security@tuistore.dev` or use the GitHub Security Advisory tab.

You can expect:
- Acknowledgment within 48 hours
- An assessment and mitigation plan within 5 business days
- Credit in release notes if you wish

## Scope

- The TUI Store client and backend code
- The manifest schema and publish pipeline

Out of scope:
- Third-party apps listed in the store
- Package managers invoked by the installer shim
- System-level vulnerabilities
