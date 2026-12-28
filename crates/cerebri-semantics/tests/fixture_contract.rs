//! Fixture drift and span-validity contract for the interpretation baseline.

mod common;

use std::path::PathBuf;

use cerebri_semantics::interpret::InterpretOutcome;

#[test]
fn committed_manifest_matches_the_generator() {
    let generated = common::render();
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/interpret/manifest.json");
    let committed = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let committed = committed.replace("\r\n", "\n");
    assert_eq!(
        generated, committed,
        "fixture drift: regenerate with `cargo run -p cerebri-semantics --example interpret -- --write`"
    );
}

#[test]
fn every_span_is_a_valid_utf8_range_with_exact_text() {
    for spec in common::SAMPLES {
        for projection in common::sample(spec).spans {
            let sliced = projection
                .span
                .slice(spec.text)
                .expect("span slices the original text");
            assert_eq!(sliced, projection.text, "sample {}", spec.id);
            assert!(projection.span.end <= spec.text.len(), "sample {}", spec.id);
            let utf16 = projection
                .span
                .utf16_range(spec.text)
                .expect("span projects onto UTF-16");
            assert_eq!(projection.utf16, utf16, "sample {}", spec.id);
            assert!(utf16.end <= spec.text.encode_utf16().count());
        }
    }
}

#[test]
fn generation_is_reproducible() {
    for spec in common::SAMPLES {
        assert_eq!(
            common::interpretation(spec),
            common::interpretation(spec),
            "sample {}",
            spec.id
        );
    }
    assert_eq!(common::render(), common::render());
}

#[test]
fn fixture_covers_every_outcome_kind() {
    let manifest = common::manifest();
    let mut drafts = 0;
    let mut clarifications = 0;
    let mut unsupported = 0;
    let mut unknown = 0;
    for sample in &manifest.samples {
        match sample.outcome {
            InterpretOutcome::Draft(_) => drafts += 1,
            InterpretOutcome::ClarificationNeeded { .. } => clarifications += 1,
            InterpretOutcome::Unsupported { .. } => unsupported += 1,
            InterpretOutcome::Unknown => unknown += 1,
        }
    }
    assert!(drafts >= 2, "drafts: {drafts}");
    assert!(clarifications >= 2, "clarifications: {clarifications}");
    assert!(unsupported >= 2, "unsupported: {unsupported}");
    assert!(unknown >= 1, "unknown: {unknown}");

    let mut ids: Vec<&str> = manifest.samples.iter().map(|sample| sample.id).collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), total, "sample ids must be unique");
}
