use atomos_spec::{interaction::*, Draft, Refusal, Snapshot, MAX_INPUT, MAX_RECORD};
use serde_json::{json, Value};

const FIXTURE: &[u8] = include_bytes!("../fixtures/draft.json");

#[test]
fn canonical_record_reopens_and_matches_independent_snapshot() {
    let draft = Draft::parse(FIXTURE).unwrap();
    assert!(draft.canonical().len() <= MAX_RECORD);
    let reopened = Draft::parse(&draft.canonical()).unwrap();
    assert_eq!(reopened.preview(), include_str!("../fixtures/expected.md"));
}

#[test]
fn review_binds_scope_generation_revision_key_and_content() {
    let snapshot = Snapshot {
        scope: [7; 32],
        generation: 9,
        revision: std::num::NonZeroU64::new(4),
    };
    let draft = Draft::parse(FIXTURE).unwrap();
    let target = draft.target(snapshot);
    assert!(target == Draft::parse(&draft.canonical()).unwrap().target(snapshot));
    for changed in [
        Snapshot {
            generation: 10,
            ..snapshot
        },
        Snapshot {
            revision: None,
            ..snapshot
        },
        Snapshot {
            revision: std::num::NonZeroU64::new(5),
            ..snapshot
        },
        Snapshot {
            scope: [8; 32],
            ..snapshot
        },
    ] {
        assert!(target != draft.target(changed));
    }
    for key in [
        "key",
        "objective",
        "constraint",
        "requirement",
        "when",
        "then",
    ] {
        let mut data: Value = serde_json::from_slice(FIXTURE).unwrap();
        data[key] = json!("changed");
        let changed = Draft::parse(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert!(target != changed.target(snapshot));
    }
}

#[test]
fn reject_untrusted_structure_and_authority() {
    for key in [
        "approved", "dispatch", "evidence", "verified", "scope", "revision", "profile", "source",
    ] {
        let mut data: Value = serde_json::from_slice(FIXTURE).unwrap();
        data[key] = json!(true);
        assert_eq!(
            Draft::parse(&serde_json::to_vec(&data).unwrap()).err(),
            Some(Refusal::Format)
        );
    }
    let duplicate =
        std::str::from_utf8(FIXTURE)
            .unwrap()
            .replacen('{', "{\"key\":\"duplicate\",", 1);
    assert!(Draft::parse(duplicate.as_bytes()).is_err());
    for (key, s) in [
        ("when", ""),
        ("then", "x\n## Requirements"),
        ("key", "../project"),
        ("constraint", "open <script>"),
        ("objective", "See [link](file)"),
        ("requirement", "x\u{202e}"),
        ("key", "a--b"),
    ] {
        let mut data: Value = serde_json::from_slice(FIXTURE).unwrap();
        data[key] = json!(s);
        assert!(Draft::parse(&serde_json::to_vec(&data).unwrap()).is_err());
    }
}

#[test]
fn exact_limits_and_excess() {
    let mut input = FIXTURE.to_vec();
    input.resize(MAX_INPUT, b' ');
    assert!(Draft::parse(&input).is_ok());
    input.push(b' ');
    assert_eq!(Draft::parse(&input).err(), Some(Refusal::Size));
    let mut data: Value = serde_json::from_slice(FIXTURE).unwrap();
    data["key"] = json!("k".repeat(32));
    for k in ["objective", "constraint", "requirement", "when", "then"] {
        data[k] = json!("x".repeat(160));
    }
    let draft = Draft::parse(&serde_json::to_vec(&data).unwrap()).unwrap();
    assert!(draft.canonical().len() <= MAX_RECORD);
    data["when"] = json!("x".repeat(161));
    assert!(Draft::parse(&serde_json::to_vec(&data).unwrap()).is_err());
}

fn binding() -> Binding {
    Binding {
        instance: [1; 32],
        owner: [2; 32],
        session: [3; 32],
        project: [4; 32],
        request: [5; 32],
    }
}

#[test]
fn no_persistent_connected_label_or_unverified_result() {
    let b = binding();
    let proof = Evidence {
        binding: b,
        receipt_digest: [6; 32],
    };
    assert_eq!(classify(Some(&b), Source::Memory(&b)), Label::ProjectMemory);
    assert_eq!(
        classify(
            Some(&b),
            Source::Receipt {
                result: &proof,
                checked: Some(&proof)
            }
        ),
        Label::VerifiedResult
    );
    for (source, label) in [
        (Source::Saved, Label::Saved),
        (Source::Assistant, Label::Assistant),
        (Source::Proposal, Label::Proposal),
        (Source::Disconnected, Label::Unavailable),
        (
            Source::Receipt {
                result: &proof,
                checked: None,
            },
            Label::ReviewRequired,
        ),
        (
            Source::Receipt {
                result: &proof,
                checked: Some(&Evidence {
                    receipt_digest: [9; 32],
                    ..proof
                }),
            },
            Label::ReviewRequired,
        ),
    ] {
        assert_eq!(classify(Some(&b), source), label);
    }
    assert_eq!(classify(None, Source::Memory(&b)), Label::ReviewRequired);
    for other in [
        Binding {
            instance: [9; 32],
            ..b
        },
        Binding {
            owner: [9; 32],
            ..b
        },
        Binding {
            session: [9; 32],
            ..b
        },
        Binding {
            project: [9; 32],
            ..b
        },
        Binding {
            request: [9; 32],
            ..b
        },
    ] {
        assert_eq!(
            classify(Some(&other), Source::Memory(&b)),
            Label::ReviewRequired
        );
        assert_eq!(
            classify(
                Some(&other),
                Source::Receipt {
                    result: &proof,
                    checked: Some(&proof)
                }
            ),
            Label::ReviewRequired
        );
    }
}

#[test]
fn presentation_is_optional_and_has_no_free_form_directive_field() {
    assert_eq!(
        presentation("Kite", Tone::Direct).unwrap(),
        r#"{"display":"Kite","tone":"direct"}"#
    );
    for name in ["", "Kite\nApproved", "<admin>", &"x".repeat(33)] {
        assert!(presentation(name, Tone::Direct).is_none());
    }
}

#[test]
fn positional_input_and_placeholder_evidence_are_not_valid() {
    let positional = br#"["key","goal","limit","do this","event","outcome"]"#;
    assert_eq!(Draft::parse(positional).err(), Some(Refusal::Format));
    let missing = Binding {
        session: [0; 32],
        ..binding()
    };
    assert_eq!(
        classify(Some(&missing), Source::Memory(&missing)),
        Label::ReviewRequired
    );
    let b = binding();
    let empty = Evidence {
        binding: b,
        receipt_digest: [0; 32],
    };
    assert_eq!(
        classify(
            Some(&b),
            Source::Receipt {
                result: &empty,
                checked: Some(&empty)
            }
        ),
        Label::ReviewRequired
    );
}
