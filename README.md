# forge-core

Shared utilities for the pleme-io `*-forge` tool family — **open source under MIT**.

`forge-core` consolidates code that used to live in copies across the
individual forge tools. The first extracted module is `duration` (the
human-duration parser used by every tool that needs `"4h"` / `"30d"` /
`"1mo"` / `"1y"` semantics). Additional shared concerns land here as
patterns emerge across multiple consumers.

## Modules

| Module | Purpose | Consumers (today) |
| --- | --- | --- |
| `duration` | `parse_seconds(&str) -> Result<u64>` + `humanize(u64) -> String` | `lifecycle-forge`, `anomaly-forge` (+ Wave 3+ tools) |

## Candidates for future extraction

These currently live duplicated or per-tool; they'll land here as a third or fourth consumer emerges:

- Config overlay parser (the `extends:` mechanism in `tag-forge`)
- Confluence publish helper
- Shinryū event-emit helper
- Common CLI verb scaffolding (`<tool> verify`, `<tool> report`)
- Statistical math (mean / stddev / rolling-window) already used in `anomaly-forge`

## Consuming forge-core

For local development (pre-publish):

```toml
[dependencies]
forge-core = { path = "../forge-core" }
```

Once published:

```toml
[dependencies]
forge-core = { git = "https://github.com/pleme-io/forge-core" }
```

Or via crates.io once registered:

```toml
[dependencies]
forge-core = "0.1"
```

## License

MIT — see `LICENSE`.
