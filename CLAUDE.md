# forge-core — Claude / agent guidance

## What this repo is

`forge-core` is the shared-utility crate for the pleme-io `*-forge` tool
family. Created at the third-consumer threshold: once a piece of code is
about to be duplicated into a third crate, it earns its place here.

**Open source under MIT.** Purely a library — no CLI. Consumers add this as
a path (locally) or git/crates.io (once published) dependency.

## Architecture in one paragraph

Library crate. One module per shared concern. Modules stay independent of
each other (no cross-module coupling) so consumers can pull in just what
they need.

## Module list (live)

- `duration` — human-duration parser. `parse_seconds("4h") -> Result<u64>`
  and `humanize(86400) -> "1d"`. Calendar accuracy is not a goal —
  these are coarse policy durations (TTLs, retention windows, baseline
  windows), not financial date math.

## When extending

- **New module = new shared concern.** Don't add a module here just because
  it might be reused; wait for the second or third consumer to be about to
  duplicate code. Premature centralization is its own anti-pattern.
- **Dependencies in `forge-core` propagate to every consumer.** Be lean.
  Don't pull in tokio / serde / clap here unless every consumer needs
  them at that point. v0.1 has only `anyhow`.
- **Module independence.** New modules should not depend on existing
  modules unless there's a clear hierarchy. Today: zero inter-module
  imports.

## Versioning

- **Bump `forge-core` and the consumer in lockstep** during the
  pre-publish phase. After publish, consumers can pin to ranges.
- **Public API changes are semver-breaking.** Adding new modules or new
  public items is a minor bump. Removing or renaming is a major bump.

## Don't

- Don't add organization-specific values to this repo. Pure framework
  code, no real-org naming.
- Don't add a heavy dependency to support one tiny consumer feature.
  Either keep it in that consumer, or argue for a feature-flagged
  module if it's broadly useful.
- Don't break public API. The whole point of extracting forge-core is
  stability for the consumers; ad-hoc API churn defeats the purpose.
