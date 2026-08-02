# AGENTS.md

See `CLAUDE.md` for the full design rationale.

## Quick rules

- This is a **library crate**, not a binary. No CLI; no `[[bin]]`.
- Modules stay independent — zero inter-module coupling.
- Dependencies are a tax on every consumer; be ruthless about adding.
- Public API changes ripple to every `*-forge`. Treat as semver-relevant.
- Edition 2024, Rust 1.89+.
- No real organization values in this public repo.
