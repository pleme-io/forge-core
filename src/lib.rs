//! forge-core — shared utilities for the pleme-io `*-forge` tool family.
//!
//! Eight forge repos already depend on this crate. Everything here earned its
//! place by being **copy-pasted into two or more of them first**; each module
//! names the repos it retires.
//!
//! | module | what it retires | copies |
//! |---|---|---|
//! | [`duration`] | the human-duration parser | `lifecycle-forge`, `anomaly-forge`, … |
//! | [`event`]    | the canonical JSONL cost `Event` + its loader | 5 |
//! | [`cli`]      | `init_tracing` + the `--format human\|json` dispatch | 9 / 8 |
//!
//! [`event`] and [`cli`] land in v0.1.2. Consumers resolve this crate from
//! crates.io, so nothing migrates until it is published — the extraction and
//! the migration are deliberately separate steps.
//!
//! Additional shared concerns will land here as patterns emerge across
//! multiple forge tools. Current candidates (not yet extracted):
//! - Config overlay parser (the `extends:` mechanism in tag-forge)
//! - Confluence publish helper
//! - Shinryū event-emit helper
//! - Anomaly threshold math (mean / stddev)

pub mod cli;
pub mod duration;
pub mod event;

pub use event::Event;
