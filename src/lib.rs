//! forge-core — shared utilities for the pleme-io `*-forge` tool family.
//!
//! v0.1 ships one module: [`duration`], the human-duration parser used
//! across `lifecycle-forge`, `anomaly-forge`, and (soon) `unit-econ-forge`,
//! `rightsize-forge`, `cadence-forge`, etc.
//!
//! Additional shared concerns will land here as patterns emerge across
//! multiple forge tools. Current candidates (not yet extracted):
//! - Config overlay parser (the `extends:` mechanism in tag-forge)
//! - Confluence publish helper
//! - Shinryū event-emit helper
//! - Anomaly threshold math (mean / stddev)
//! - Common CLI verb scaffolding

pub mod duration;
