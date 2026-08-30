//! The canonical `FinOps` cost [`Event`] and its JSON-Lines loader.
//!
//! # Why this lives here
//!
//! This exact type was copy-pasted into five sibling repos:
//!
//! | repo | shape before this module |
//! |---|---|
//! | `attribution-forge` | the canonical, richest version — the *producer* of the stream |
//! | `anomaly-forge`     | `{ts, cost_usd, dimensions}` + `load_jsonl` |
//! | `commitment-forge`  | `{ts, cost_usd, dimensions}` + `load_jsonl` (byte-identical to anomaly's) |
//! | `showback-forge`    | `{ts, cost_usd, dimensions}` + `load_jsonl`, but a forked `dim()` |
//! | `unit-econ-forge`   | the same fields named `CostEvent`, plus a generic loader |
//!
//! attribution-forge WRITES the stream; the other four READ it. Five
//! independently-maintained definitions of one wire format is a schema
//! waiting to skew: a field added on the producer side is silently invisible
//! to four consumers, and a consumer that tightens a field breaks on a
//! document the producer considers valid. One definition, owned by neither
//! end, removes the skew by construction.
//!
//! # The lean-producer contract
//!
//! [`Event`] carries attribution-forge's full field set, but every field the
//! leaner four never emit is `#[serde(default)]`. A `{ts, cost_usd,
//! dimensions}` document — the only shape anomaly/commitment/showback/
//! unit-econ ever produced or consumed — still deserializes, with `cloud`
//! and `service` empty and `region` / `resource_id` `None`. Migrating a lean
//! consumer to this type is therefore a pure widening: nothing it used to
//! accept is rejected.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::BufRead;
use std::path::Path;

/// One unit of cost attributable to a moment in time.
///
/// Lifted from `attribution-forge/src/event.rs`, which is the canonical
/// producer of this wire format; `anomaly-forge`, `commitment-forge`,
/// `showback-forge` and `unit-econ-forge` each carried a hand-trimmed copy
/// of it before this module existed.
///
/// `dimensions` is the join surface — every dimension on every event becomes
/// a queryable axis for aggregation, filtering, and unit-economics math.
/// Keep the dimension names consistent with the tag-forge taxonomy in use.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    /// Timestamp at which the cost was incurred (start of the billing interval).
    ///
    /// Required — all five copies required it.
    pub ts: DateTime<Utc>,

    /// Dollar amount for this event. Stored in USD for now; multi-currency is
    /// a future extension.
    ///
    /// Required — all five copies required it.
    pub cost_usd: f64,

    /// Cloud provider — `aws`, `gcp`, `azure`, or any string the org chooses.
    ///
    /// `default`ed because only attribution-forge emitted it; the four lean
    /// consumers' documents leave it empty.
    #[serde(default)]
    pub cloud: String,

    /// Cloud service / SKU — e.g., `AmazonEC2`, `compute.googleapis.com`,
    /// `Microsoft.Compute`. Source-system value pass-through.
    ///
    /// `default`ed for the same reason as [`Event::cloud`].
    #[serde(default)]
    pub service: String,

    /// Optional cloud region.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub region: Option<String>,

    /// Optional resource identifier.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub resource_id: Option<String>,

    /// Cost-allocation dimensions (`cost_center`, tenant, product, environment,
    /// owner, etc.) populated from source tags / labels via the ingest column
    /// map.
    #[serde(default)]
    pub dimensions: HashMap<String, String>,
}

impl Event {
    /// Read a dimension value, returning `None` if absent **or empty**.
    ///
    /// This is the canonical accessor: four of the five copies
    /// (`attribution-forge`, `anomaly-forge`, `commitment-forge`,
    /// `unit-econ-forge`'s equivalent) return `Option<&str>` with exactly
    /// this empty-string filter.
    ///
    /// # ⚠ Known behavioural fork — `showback-forge`
    ///
    /// `showback-forge/src/event.rs` returns `&str`, not `Option<&str>`:
    ///
    /// ```text
    /// pub fn dim(&self, key: &str) -> &str {
    ///     self.dimensions.get(key).map(String::as_str)
    ///         .filter(|s| !s.is_empty())
    ///         .unwrap_or("(missing)")
    /// }
    /// ```
    ///
    /// That `"(missing)"` is **user-visible output** — it lands in
    /// showback's rendered tables as a bucket label. Adopting this
    /// `Option`-returning `dim` in showback is therefore a deliberate
    /// decision, not a drop-in: showback must either call
    /// [`Event::dim_or`] with `"(missing)"` to keep its rendered output
    /// byte-identical, or change its tables on purpose. It is spelled out
    /// here so nobody discovers the difference from a diff in a report.
    #[must_use]
    pub fn dim(&self, key: &str) -> Option<&str> {
        self.dimensions
            .get(key)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
    }

    /// Read a dimension value, substituting `fallback` when absent or empty.
    ///
    /// Exists so `showback-forge` can migrate to the shared [`Event`] without
    /// changing a single byte of its rendered tables: its forked accessor is
    /// exactly `dim_or(key, "(missing)")`. Preserving the fork as an explicit
    /// argument keeps the placeholder where it belongs — at the call site
    /// that renders it — instead of baked into the shared type.
    #[must_use]
    pub fn dim_or<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.dim(key).unwrap_or(fallback)
    }
}

/// The canonical event schema, renderable for `schema print`.
///
/// Lifted from `attribution-forge`, which is the only repo that shipped it —
/// but it documents the wire format all five share, so it belongs beside the
/// type it describes rather than inside one consumer.
#[must_use]
pub fn schema_doc() -> String {
    [
        "Canonical Event schema (one JSON object per line):",
        "",
        "  ts          ISO-8601 UTC timestamp (e.g. 2026-05-14T12:00:00Z)",
        "  cost_usd    f64 cost in USD",
        "  cloud       string — e.g. \"aws\", \"gcp\", \"azure\"",
        "  service     string — source-system service / SKU name",
        "  region      string?  optional cloud region",
        "  resource_id string?  optional resource identifier",
        "  dimensions  { key: value, ... }",
        "              free-form map. Common keys (match the tag-forge taxonomy):",
        "                cost_center, tenant, product, environment, owner,",
        "                criticality, compliance, lifecycle, application.",
        "",
        "Output format is JSON Lines (one Event per line). Stream-friendly,",
        "diff-friendly, and consumable by every downstream forge tool.",
    ]
    .join("\n")
}

/// Load a JSON-Lines file of [`Event`]s, skipping blank lines.
///
/// Byte-for-byte the same loader `anomaly-forge`, `commitment-forge` and
/// `showback-forge` each carried (they differed only in whether the
/// accumulator was named `events` or `out`), and the same one
/// `unit-econ-forge` reached through its generic helper.
///
/// # Diagnostic-message note
///
/// The three `Event` copies said `"opening events file <path>"` /
/// `"parsing event on line N"`; `unit-econ-forge` said `"opening cost
/// events at <path>"` / `"parsing cost event on line N"`. One engine can
/// only carry one wording, so this uses the labelled form with the label
/// `"cost"` — i.e. unit-econ's. Error *context* strings are diagnostics, not
/// a contract, but the change is recorded here rather than left to be found
/// in a support ticket.
///
/// # Errors
///
/// Returns an error if the file cannot be opened, a line cannot be read, or
/// any non-blank line fails to deserialize into an [`Event`].
pub fn load_jsonl(path: &Path) -> Result<Vec<Event>> {
    load_jsonl_labeled(path, "cost")
}

/// Load a JSON-Lines file of any deserializable `T`, skipping blank lines.
///
/// The generic engine behind [`load_jsonl`]. `unit-econ-forge` had already
/// generalised its copy this way, because it reads *two* streams — cost
/// events and `UnitEvent` business metrics — through one loader, tagging the
/// error context with `kind` so a failure names which stream broke. That
/// generalisation is the right one and is kept here so unit-econ can retire
/// its private copy too, `UnitEvent` and all.
///
/// # Errors
///
/// Returns an error if the file cannot be opened, a line cannot be read, or
/// any non-blank line fails to deserialize into a `T`.
pub fn load_jsonl_labeled<T: DeserializeOwned>(path: &Path, kind: &str) -> Result<Vec<T>> {
    let f = std::fs::File::open(path)
        .with_context(|| format!("opening {kind} events at {}", path.display()))?;
    let r = std::io::BufReader::new(f);
    let mut out = vec![];
    for (idx, line) in r.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let ev: T = serde_json::from_str(&line)
            .with_context(|| format!("parsing {kind} event on line {}", idx + 1))?;
        out.push(ev);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::io::Write;

    fn sample() -> Event {
        Event {
            ts: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            cost_usd: 1.0,
            cloud: "aws".into(),
            service: "AmazonEC2".into(),
            region: None,
            resource_id: None,
            dimensions: HashMap::new(),
        }
    }

    // ---- accessors (ported from attribution-forge's own tests) ----

    #[test]
    fn dim_returns_none_for_empty_value() {
        let mut e = sample();
        e.dimensions.insert("cost_center".into(), String::new());
        assert_eq!(e.dim("cost_center"), None);
        assert_eq!(e.dim("missing"), None);
    }

    #[test]
    fn dim_or_reproduces_the_showback_fork() {
        let mut e = sample();
        e.dimensions.insert("empty".into(), String::new());
        e.dimensions.insert("tenant".into(), "acme".into());
        assert_eq!(e.dim_or("tenant", "(missing)"), "acme");
        assert_eq!(e.dim_or("empty", "(missing)"), "(missing)");
        assert_eq!(e.dim_or("absent", "(missing)"), "(missing)");
    }

    #[test]
    fn serializes_to_jsonl_shape() {
        let mut dims = HashMap::new();
        dims.insert("cost_center".into(), "cc-platform".into());
        let e = Event {
            cost_usd: 0.0464,
            region: Some("us-east-1".into()),
            resource_id: Some("i-abc".into()),
            dimensions: dims,
            ..sample()
        };
        let serialized = serde_json::to_string(&e).unwrap();
        assert!(serialized.contains("\"cost_usd\":0.0464"));
        assert!(serialized.contains("\"cloud\":\"aws\""));
        assert!(serialized.contains("\"region\":\"us-east-1\""));
        assert!(serialized.contains("\"cc-platform\""));
    }

    #[test]
    fn absent_optionals_are_not_serialized() {
        let serialized = serde_json::to_string(&sample()).unwrap();
        assert!(!serialized.contains("region"));
        assert!(!serialized.contains("resource_id"));
    }

    // ---- the lean-producer contract ----

    #[test]
    fn deserializes_the_full_attribution_forge_document() {
        let doc = r#"{"ts":"2026-01-01T00:00:00Z","cost_usd":0.0464,"cloud":"aws",
            "service":"AmazonEC2","region":"us-east-1","resource_id":"i-abc",
            "dimensions":{"cost_center":"cc-platform"}}"#;
        let e: Event = serde_json::from_str(doc).unwrap();
        assert_eq!(e.cloud, "aws");
        assert_eq!(e.service, "AmazonEC2");
        assert_eq!(e.region.as_deref(), Some("us-east-1"));
        assert_eq!(e.resource_id.as_deref(), Some("i-abc"));
        assert_eq!(e.dim("cost_center"), Some("cc-platform"));
    }

    /// The shape anomaly-forge / commitment-forge / showback-forge /
    /// unit-econ-forge each declared: `ts`, `cost_usd`, `dimensions` and
    /// nothing else. It must still parse, or migrating them breaks their
    /// existing inputs.
    #[test]
    fn deserializes_a_lean_producer_document_via_serde_defaults() {
        let doc = r#"{"ts":"2026-01-01T00:00:00Z","cost_usd":12.5,
            "dimensions":{"tenant":"acme"}}"#;
        let e: Event = serde_json::from_str(doc).unwrap();
        assert!((e.cost_usd - 12.5).abs() < f64::EPSILON);
        assert_eq!(e.cloud, "");
        assert_eq!(e.service, "");
        assert_eq!(e.region, None);
        assert_eq!(e.resource_id, None);
        assert_eq!(e.dim("tenant"), Some("acme"));
    }

    /// Leaner still — `dimensions` itself omitted. anomaly/commitment/
    /// showback all carried `#[serde(default)]` on it, so this parsed before
    /// and must keep parsing.
    #[test]
    fn deserializes_a_document_with_no_dimensions_at_all() {
        let doc = r#"{"ts":"2026-01-01T00:00:00Z","cost_usd":1.0}"#;
        let e: Event = serde_json::from_str(doc).unwrap();
        assert!(e.dimensions.is_empty());
        assert_eq!(e.dim("anything"), None);
    }

    #[test]
    fn required_fields_are_still_required() {
        let no_ts = r#"{"cost_usd":1.0}"#;
        let no_cost = r#"{"ts":"2026-01-01T00:00:00Z"}"#;
        assert!(serde_json::from_str::<Event>(no_ts).is_err());
        assert!(serde_json::from_str::<Event>(no_cost).is_err());
    }

    #[test]
    fn round_trips_through_the_wire_format() {
        let mut dims = HashMap::new();
        dims.insert("tenant".into(), "acme".into());
        let e = Event {
            region: Some("eu-west-1".into()),
            dimensions: dims,
            ..sample()
        };
        let line = serde_json::to_string(&e).unwrap();
        let back: Event = serde_json::from_str(&line).unwrap();
        assert_eq!(e, back);
    }

    // ---- the loader ----

    fn write_tmp(name: &str, body: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("forge-core-event-test-{name}.jsonl"));
        let mut f = std::fs::File::create(&p).unwrap();
        f.write_all(body.as_bytes()).unwrap();
        p
    }

    #[test]
    fn load_jsonl_reads_lines_and_skips_blanks() {
        let p = write_tmp(
            "mixed",
            concat!(
                "{\"ts\":\"2026-01-01T00:00:00Z\",\"cost_usd\":1.0,\"cloud\":\"aws\"}\n",
                "\n",
                "   \n",
                "{\"ts\":\"2026-01-02T00:00:00Z\",\"cost_usd\":2.0,\"dimensions\":{\"tenant\":\"acme\"}}\n",
            ),
        );
        let evs = load_jsonl(&p).unwrap();
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[0].cloud, "aws");
        assert_eq!(evs[1].dim("tenant"), Some("acme"));
        std::fs::remove_file(&p).ok();
    }

    #[test]
    fn load_jsonl_names_the_offending_line() {
        let p = write_tmp(
            "bad",
            concat!(
                "{\"ts\":\"2026-01-01T00:00:00Z\",\"cost_usd\":1.0}\n",
                "not json\n",
            ),
        );
        let err = load_jsonl(&p).unwrap_err();
        assert!(
            format!("{err:#}").contains("line 2"),
            "expected the line number in: {err:#}"
        );
        std::fs::remove_file(&p).ok();
    }

    #[test]
    fn load_jsonl_missing_file_is_an_error_naming_the_path() {
        let p = std::env::temp_dir().join("forge-core-event-test-nope.jsonl");
        std::fs::remove_file(&p).ok();
        let err = load_jsonl(&p).unwrap_err();
        assert!(format!("{err:#}").contains("forge-core-event-test-nope.jsonl"));
    }

    /// The generic engine unit-econ-forge needs for its second stream.
    #[test]
    fn load_jsonl_labeled_reads_a_foreign_shape_and_labels_errors() {
        #[derive(Debug, Deserialize)]
        struct UnitEvent {
            #[allow(dead_code)]
            ts: DateTime<Utc>,
            count: f64,
        }
        let p = write_tmp(
            "unit",
            "{\"ts\":\"2026-01-01T00:00:00Z\",\"count\":7.0}\nbroken\n",
        );
        let err = load_jsonl_labeled::<UnitEvent>(&p, "unit").unwrap_err();
        let rendered = format!("{err:#}");
        assert!(rendered.contains("unit event on line 2"), "{rendered}");

        let good = write_tmp(
            "unit-ok",
            "{\"ts\":\"2026-01-01T00:00:00Z\",\"count\":7.0}\n",
        );
        let evs = load_jsonl_labeled::<UnitEvent>(&good, "unit").unwrap();
        assert_eq!(evs.len(), 1);
        assert!((evs[0].count - 7.0).abs() < f64::EPSILON);
        std::fs::remove_file(&p).ok();
        std::fs::remove_file(&good).ok();
    }

    #[test]
    fn schema_doc_documents_every_field_of_the_struct() {
        let doc = schema_doc();
        for field in [
            "ts",
            "cost_usd",
            "cloud",
            "service",
            "region",
            "resource_id",
            "dimensions",
        ] {
            assert!(doc.contains(field), "schema_doc is missing `{field}`");
        }
    }
}
