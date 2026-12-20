// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The tests of the typed GET /api/premix reply (types.rs) and POST body (body.rs), XTM.WBSps.ca#22.
//!
//! - `same_json_as_before`: the typed reply gives the same JSON (JavaScript Object Notation) as the `json!` reply
//!   before it, so the face does not change.
//! - `schema_is_current`, `post_schema_is_current`: schema/premix.schema.json and premix-post.schema.json are the
//!   schemas of the reply and the body now. A change to types.rs or body.rs fails them until the files are written
//!   again: `WBS_SCHEMA_BLESS=1 cargo test -p wbs-premix schema_is_current`, then commit the files and run
//!   `node tools/gen-types.mjs` in the XTM (Ward-Beck XTM console).
//! - `typed_bodies_parse_back`, `parse_is_loose_and_whole`: `parse` reads every key of the schema, as loosely as
//!   before.

use super::*;
use serde_json::{json, Map, Value};

/// Gives peaks in dBFS (decibels relative to Full Scale) as api.rs does. Why: `json_before` must not lean on the code
/// it checks.
fn peaks_dbfs(peaks: &[f32]) -> Vec<f64> {
    peaks.iter().map(|peak| if *peak > 1e-6 { (20.0 * peak.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the reply of rack `rack_state` as the `json!` code gave it before types.rs (kept here as it was, with the
/// names of the rack spelled out).
///
/// Why: `same_json_as_before` compares the typed reply with it.
fn json_before(rack_state: &Rack) -> Value {
    let mixers: Map<String, Value> = MIXERS
        .iter()
        .zip(&rack_state.mixers)
        .map(|(id, mixer)| {
            let inputs: Vec<Value> = mixer
                .inputs
                .iter()
                .map(|input| {
                    json!({"flow": input.flow, "label": input.label, "sens_db": input.sensitivity_decibels, "level_db": input.level_decibels,
                        "a": input.assigned_to_first_bus, "b": input.assigned_to_second_bus, "dbfs": peaks_dbfs(&input.peak)})
                })
                .collect();
            (id.to_string(), json!({"id": id, "inputs": inputs, "out_a": out_id(id, "a"), "out_b": out_id(id, "b"),
                "a_dbfs": peaks_dbfs(&mixer.peak[0]), "b_dbfs": peaks_dbfs(&mixer.peak[1]), "channels": mixer.channels, "error": mixer.error}))
        })
        .collect();
    let master_channel = |channel_index: usize, bus: &str| {
        let channel = &rack_state.master[channel_index];
        json!({"source": if channel.plays_external { "ext" } else { "mix" }, "ext": channel.external_flow, "ext_label": channel.external_label,
            "level_db": channel.level_decibels, "dbfs": peaks_dbfs(&channel.peak), "out_flow": master_id(bus),
            "out_label": format!("M457A MASTER {}", bus.to_uppercase())})
    };
    json!({"mixers": mixers, "master": {"a": master_channel(0, "a"), "b": master_channel(1, "b")}, "sens_range": SENSITIVITY_RANGE, "level_range": LEVEL_RANGE})
}

/// Checks that the typed reply is the same JSON text (keys, order, numbers) as before, for a new rack and a changed one.
#[test]
fn same_json_as_before() {
    let mut rack_state = Rack::new();
    let text = |rack_state: &Rack| (serde_json::to_string(&api::reply(rack_state)).unwrap(), serde_json::to_string(&json_before(rack_state)).unwrap());
    let (now, before) = text(&rack_state);
    assert_eq!(now, before);
    let input = &mut rack_state.mixers[1].inputs[2];
    input.flow = "wbs-test".into();
    input.label = "TEST".into();
    input.sensitivity_decibels = 4.5;
    input.level_decibels = -6.25;
    input.assigned_to_second_bus = true;
    input.peak = vec![0.5, 0.0];
    rack_state.mixers[0].peak[1] = vec![1.0];
    rack_state.mixers[0].channels = 2;
    rack_state.mixers[0].error = "an error".into();
    rack_state.master[1].plays_external = true;
    rack_state.master[1].external_flow = "wbs-line".into();
    rack_state.master[1].external_label = "LINE".into();
    rack_state.master[1].level_decibels = 3.0;
    rack_state.master[1].peak = vec![0.1];
    let (now, before) = text(&rack_state);
    assert_eq!(now, before);
}

/// Checks that a schema file is `now`, or writes it under `WBS_SCHEMA_BLESS=1`. Why: both schema tests share it.
fn check_schema(file: &str, now: String, test: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("schema").join(file);
    if std::env::var("WBS_SCHEMA_BLESS").is_ok_and(|value| value == "1") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &now).unwrap();
        return;
    }
    let stored = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(stored == now, "{} is not current: WBS_SCHEMA_BLESS=1 cargo test -p wbs-premix {test}, then node tools/gen-types.mjs in the XTM", path.display());
}

/// Checks that schema/premix.schema.json is the JSON Schema of the reply now.
///
/// Why: the XTM makes the TypeScript types of the face from this file; a change here that is not committed would
/// leave the face on the old types.
#[test]
fn schema_is_current() {
    check_schema("premix.schema.json", serde_json::to_string_pretty(&schemars::schema_for!(types::Premix)).unwrap() + "\n", "schema_is_current");
}

/// Checks that schema/premix-post.schema.json is the JSON Schema of the POST body now.
///
/// Why: the XTM makes the TypeScript type of the face's `set` from this file.
#[test]
fn post_schema_is_current() {
    // A key not sent is no change, and null is not a value: an Option is its type alone, not [T, null].
    let generator = schemars::gen::SchemaSettings::draft07().with(|settings| settings.option_add_null_type = false).into_generator();
    let schema = generator.into_root_schema_for::<body::PremixPost>();
    check_schema("premix-post.schema.json", serde_json::to_string_pretty(&schema).unwrap() + "\n", "post_schema_is_current");
}

/// Checks that each typed POST body, as JSON, parses back to itself: every key of the schema is read by `parse`.
///
/// Why: `post` applies only what `parse` gives. A key renamed in body.rs but not in `parse` would be dropped without
/// an error; this test fails on it.
#[test]
fn typed_bodies_parse_back() {
    use body::*;
    let bodies = [
        PremixPost::Input(InputSet {
            id: MixerId::M457_2,
            input: 4,
            flow: Some("wbs-test".into()),
            sensitivity_decibels: Some(-3.5),
            level_decibels: Some(6.0),
            assigned_to_first_bus: Some(false),
            assigned_to_second_bus: Some(true),
        }),
        PremixPost::Input(InputSet { id: MixerId::M457, input: 1, ..Default::default() }),
        PremixPost::Master(MasterSet {
            id: MasterId::M457A,
            channel: Bus::B,
            source: Some(types::Source::External),
            external_flow: Some("wbs-line".into()),
            level_decibels: Some(-12.0),
        }),
        PremixPost::Master(MasterSet { channel: Bus::A, source: Some(types::Source::Mix), ..Default::default() }),
    ];
    for body in bodies {
        let json_body = serde_json::to_value(&body).unwrap();
        assert_eq!(parse(json_body.as_object().unwrap()).as_ref(), Ok(&body), "{json_body}");
    }
}

/// Checks that `parse` is as loose as `post` was (truthy switches, clamped numbers, trimmed flows), gives the same
/// errors, and that a bad key changes nothing.
#[test]
fn parse_is_loose_and_whole() {
    use body::*;
    let parse_json = |body: Value| parse(body.as_object().unwrap());
    let Ok(PremixPost::Input(input)) = parse_json(json!({"id": "M457", "input": 2, "a": 0, "b": "on", "sens_db": 99, "level_db": -99, "flow": " wbs-x "})) else {
        panic!()
    };
    assert_eq!(
        (input.assigned_to_first_bus, input.assigned_to_second_bus, input.sensitivity_decibels, input.level_decibels, input.flow.as_deref()),
        (Some(false), Some(true), Some(15.0), Some(-60.0), Some("wbs-x"))
    );
    assert_eq!(parse_json(json!({})), Err("id is missing (M457, M457.2, M457A)".into()));
    assert_eq!(parse_json(json!({"id": "M458", "input": 1})), Err("no pre-mixer 'M458' (M457, M457.2, M457A)".into()));
    assert_eq!(parse_json(json!({"id": "M457", "input": 5})), Err("input must be 1 … 4".into()));
    assert_eq!(parse_json(json!({"id": "M457A", "ch": "c"})), Err("ch must be a or b".into()));
    assert_eq!(parse_json(json!({"id": "M457A", "ch": "a", "source": "aux"})), Err("source must be mix or ext".into()));
    assert_eq!(parse_json(json!({"id": "M457A", "ch": "a", "ext": "wbs-premix-master-a"})), Err("M457A cannot take the bucket's own output wbs-premix-master-a".into()));
    assert_eq!(parse_json(json!({"id": "M457.2", "input": 1, "level_db": "loud"})), Err("level_db must be a number (-60 … 10)".into()));
    // A body with a bad key is not applied in part: parse fails before apply.
    let mut rack_state = Rack::new();
    if let Ok(body) = parse_json(json!({"id": "M457A", "ch": "b", "source": "ext", "level_db": "x"})) {
        api::apply(&mut rack_state, body);
    }
    assert!(!rack_state.master[1].plays_external);
    api::apply(&mut rack_state, parse_json(json!({"id": "M457A", "ch": "b", "source": "ext", "level_db": 4})).unwrap());
    assert!(rack_state.master[1].plays_external && rack_state.master[1].level_decibels == 4.0);
}
