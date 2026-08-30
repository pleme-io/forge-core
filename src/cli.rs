//! Shared CLI scaffolding for the `*-forge` binaries: tracing setup and the
//! `--format human|json` dispatch.
//!
//! # Why this lives here
//!
//! ## `init_tracing`
//!
//! `fn init_tracing(verbosity: u8)` was **byte-identical in nine repos** —
//! `anomaly-forge`, `attribution-forge`, `cadence-forge`, `commitment-forge`,
//! `lifecycle-forge`, `rightsize-forge`, `showback-forge`, `tag-forge`,
//! `unit-econ-forge` — modulo one token: the crate name inside the
//! `EnvFilter` string (`tag_forge=`, `rightsize_forge=`, …). Nine copies of a
//! twelve-line function differing in one identifier is the textbook case for
//! a parameter.
//!
//! ## The `--format` dispatch
//!
//! Eight of those nine (all but `cadence-forge`, which renders Markdown to a
//! file and declares no `--format` at all) repeat this at every reporting
//! subcommand:
//!
//! ```text
//! match format.as_str() {
//!     "json" => println!("{}", serde_json::to_string_pretty(&report)?),
//!     _      => println!("{}", report.render_human()),
//! }
//! ```
//!
//! [`render`] and [`emit`] lift exactly that, and nothing more. Two shape
//! decisions keep the ninth repo — and the eight — un-coerced:
//!
//! - **The format stays a `&str`, not an enum.** Every one of the eight
//!   declares `#[arg(long, default_value = "human")] format: String` and
//!   falls through to human on *any* unrecognised value. A `ValueEnum` would
//!   make `--format xml` a hard clap error instead — a real behaviour change
//!   smuggled in under a refactor. The `_ => human` fallback is preserved
//!   deliberately.
//! - **The human arm is a closure, not a `Display` bound.** Seven of the
//!   eight call one `report.render_human()`; `unit-econ-forge` loops over a
//!   `Vec` and blank-line-joins each element's `render_human()`. A
//!   `T: Display` bound would have fit seven and forced unit-econ to invent a
//!   wrapper type. `FnOnce() -> String` fits all eight as-is.
//!
//! `cadence-forge` simply does not import this module: it has no `--format`,
//! so nothing here is imposed on it. Only [`init_tracing`] is genuinely
//! nine-for-nine.

use anyhow::{Result, anyhow};
use serde::Serialize;

// ---------------------------------------------------------------------------
// tracing
// ---------------------------------------------------------------------------

/// Map a `-v` repeat count to a tracing level directive.
///
/// The exact mapping all nine `*-forge` binaries used: `0 => warn`,
/// `1 => info`, `2 => debug`, `3+ => trace`. Split out from
/// [`init_tracing`] because a subscriber can only be installed once per
/// process, which makes the mapping itself untestable while it is welded
/// into the initialiser.
#[must_use]
pub fn verbosity_level(verbosity: u8) -> &'static str {
    match verbosity {
        0 => "warn",
        1 => "info",
        2 => "debug",
        _ => "trace",
    }
}

/// The `EnvFilter` directive a given target and verbosity imply, ignoring
/// any `RUST_LOG` override.
///
/// `target` is the **underscored crate name** the nine repos each hardcoded
/// — `tag_forge`, `rightsize_forge`, `unit_econ_forge`. Callers should pass
/// `env!("CARGO_CRATE_NAME")` rather than a literal, so a crate rename cannot
/// leave a stale directive behind that silently filters out every log line.
#[must_use]
pub fn default_directive(target: &str, verbosity: u8) -> String {
    let level = verbosity_level(verbosity);
    format!("{target}={level}")
}

/// The `EnvFilter` directive actually used: `RUST_LOG` when set, otherwise
/// [`default_directive`].
///
/// `RUST_LOG` winning outright — not merging with the `-v` count — is the
/// behaviour all nine copies had; it is preserved rather than improved,
/// because an operator with `RUST_LOG` exported expects it to be the whole
/// answer.
#[must_use]
pub fn env_filter_directive(target: &str, verbosity: u8) -> String {
    std::env::var("RUST_LOG").unwrap_or_else(|_| default_directive(target, verbosity))
}

/// Install the process-wide tracing subscriber the `*-forge` binaries share.
///
/// Replaces the byte-identical `fn init_tracing(verbosity: u8)` in
/// `anomaly-forge`, `attribution-forge`, `cadence-forge`, `commitment-forge`,
/// `lifecycle-forge`, `rightsize-forge`, `showback-forge`, `tag-forge` and
/// `unit-econ-forge`. Call it as:
///
/// ```no_run
/// forge_core::cli::init_tracing(env!("CARGO_CRATE_NAME"), 0);
/// ```
///
/// # Panics
///
/// Panics if a global subscriber is already installed — the same contract
/// `.init()` gave every one of the nine callers. Use [`try_init_tracing`]
/// where a second call is possible (tests, embedded use).
pub fn init_tracing(target: &str, verbosity: u8) {
    tracing_subscriber::fmt()
        .with_env_filter(env_filter_directive(target, verbosity))
        .with_target(false)
        .init();
}

/// Fallible sibling of [`init_tracing`] for callers that may run twice.
///
/// The nine copies had no such variant — every one of them called `.init()`
/// straight from `main`, which is correct for a binary and wrong for
/// anything an integration test drives more than once. Added here because a
/// shared crate is exactly where that second caller shows up.
///
/// # Errors
///
/// Returns an error if a global subscriber is already installed.
pub fn try_init_tracing(target: &str, verbosity: u8) -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env_filter_directive(target, verbosity))
        .with_target(false)
        .try_init()
        .map_err(|e| anyhow!("installing the tracing subscriber: {e}"))
}

// ---------------------------------------------------------------------------
// --format human|json
// ---------------------------------------------------------------------------

/// Whether a `--format` value selects JSON.
///
/// The eight repos that carry `--format` all test `format.as_str() == "json"`
/// and treat everything else as human. Named here so the comparison lives in
/// one place if the vocabulary ever grows a third rendering.
#[must_use]
pub fn is_json(format: &str) -> bool {
    format == "json"
}

/// Render `value` per the `--format` flag: pretty JSON, or `human()`.
///
/// The pure half of [`emit`] — returns the string instead of printing it, so
/// the dispatch is testable and so callers that write to a file or a buffer
/// (rather than stdout) can share it too.
///
/// # Errors
///
/// Returns an error if `format` selects JSON and `value` fails to serialize.
pub fn render<T, F>(format: &str, value: &T, human: F) -> Result<String>
where
    T: Serialize + ?Sized,
    F: FnOnce() -> String,
{
    if is_json(format) {
        Ok(serde_json::to_string_pretty(value)?)
    } else {
        Ok(human())
    }
}

/// Print `value` to stdout per the `--format` flag.
///
/// The exact `match format.as_str() { "json" => …, _ => … }` block repeated
/// across every reporting subcommand of `anomaly-forge`,
/// `attribution-forge`, `commitment-forge`, `lifecycle-forge`,
/// `rightsize-forge`, `showback-forge`, `tag-forge` and `unit-econ-forge`
/// (fourteen call sites at the time of extraction).
///
/// # Errors
///
/// Returns an error if `format` selects JSON and `value` fails to serialize.
pub fn emit<T, F>(format: &str, value: &T, human: F) -> Result<()>
where
    T: Serialize + ?Sized,
    F: FnOnce() -> String,
{
    println!("{}", render(format, value, human)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- verbosity mapping ----

    #[test]
    fn verbosity_maps_zero_to_warn() {
        assert_eq!(verbosity_level(0), "warn");
    }

    #[test]
    fn verbosity_maps_one_to_info() {
        assert_eq!(verbosity_level(1), "info");
    }

    #[test]
    fn verbosity_maps_two_to_debug() {
        assert_eq!(verbosity_level(2), "debug");
    }

    /// The nine copies all used `_ => "trace"`, so every count from 3 to
    /// `u8::MAX` saturates rather than wrapping or panicking.
    #[test]
    fn verbosity_saturates_at_trace() {
        for v in 3..=16u8 {
            assert_eq!(verbosity_level(v), "trace", "verbosity {v}");
        }
        assert_eq!(verbosity_level(u8::MAX), "trace");
    }

    #[test]
    fn directive_is_the_underscored_crate_name_plus_level() {
        assert_eq!(default_directive("tag_forge", 0), "tag_forge=warn");
        assert_eq!(
            default_directive("rightsize_forge", 1),
            "rightsize_forge=info"
        );
        assert_eq!(
            default_directive("lifecycle_forge", 2),
            "lifecycle_forge=debug"
        );
        assert_eq!(
            default_directive("unit_econ_forge", 9),
            "unit_econ_forge=trace"
        );
    }

    /// Reproduces every directive the nine repos hardcoded, proving the
    /// parameterisation is a pure generalisation and not a rewording.
    #[test]
    fn reproduces_all_nine_hardcoded_directives() {
        for target in [
            "anomaly_forge",
            "attribution_forge",
            "cadence_forge",
            "commitment_forge",
            "lifecycle_forge",
            "rightsize_forge",
            "showback_forge",
            "tag_forge",
            "unit_econ_forge",
        ] {
            assert_eq!(default_directive(target, 0), format!("{target}=warn"));
            assert_eq!(default_directive(target, 3), format!("{target}=trace"));
        }
    }

    #[test]
    fn env_filter_falls_back_to_the_default_when_rust_log_is_unset() {
        if std::env::var_os("RUST_LOG").is_none() {
            assert_eq!(env_filter_directive("tag_forge", 1), "tag_forge=info");
        }
    }

    // ---- --format dispatch ----

    #[derive(Serialize)]
    struct Report {
        rows: usize,
    }

    #[test]
    fn json_is_the_only_json_selector() {
        assert!(is_json("json"));
        assert!(!is_json("human"));
        assert!(!is_json("JSON"));
        assert!(!is_json(""));
    }

    #[test]
    fn render_json_pretty_prints() {
        let out = render("json", &Report { rows: 3 }, || unreachable!()).unwrap();
        assert!(out.contains("\"rows\": 3"), "{out}");
    }

    #[test]
    fn render_human_uses_the_closure() {
        let out = render("human", &Report { rows: 3 }, || "3 rows".to_string()).unwrap();
        assert_eq!(out, "3 rows");
    }

    /// The `_ => human` fallback the eight repos had: an unrecognised
    /// `--format` renders human rather than erroring.
    #[test]
    fn unknown_format_falls_back_to_human() {
        let out = render("xml", &Report { rows: 3 }, || "3 rows".to_string()).unwrap();
        assert_eq!(out, "3 rows");
    }

    /// unit-econ-forge's shape: many items, blank-line joined. A `Display`
    /// bound could not have expressed this; the closure can.
    #[test]
    fn human_closure_supports_a_multi_item_render() {
        let all = vec![Report { rows: 1 }, Report { rows: 2 }];
        let out = render("human", &all, || {
            all.iter()
                .map(|r| r.rows.to_string())
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .unwrap();
        assert_eq!(out, "1\n\n2");
    }
}
