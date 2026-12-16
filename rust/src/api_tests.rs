// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The tests of the typed GET /api/premix reply (types.rs) and POST body (body.rs), XTM.WBSps.ca#22.
//!
//! - `same_json_as_before`: the typed reply gives the same JSON as the `json!` reply before it, so the face does not
//!   change.
//! - `schema_is_current`, `post_schema_is_current`: schema/premix.schema.json and premix-post.schema.json are the
//!   schemas of the reply and the body now. A change to types.rs or body.rs fails them until the files are written
//!   again: `WBS_SCHEMA_BLESS=1 cargo test -p wbs-premix schema_is_current`, then commit the files and run
//!   `node tools/gen-types.mjs` in the XTM.
//! - `typed_bodies_parse_back`, `parse_is_loose_and_whole`: `parse` reads every key of the schema, as loosely as
//!   before.

use super::*;
use serde_json::{json, Map, Value};

/// Gives peaks in dBFS as api.rs does. Why: `json_before` must not lean on the code it checks.
fn db(v: &[f32]) -> Vec<f64> {
    v.iter().map(|p| if *p > 1e-6 { (20.0 * p.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the reply of rack `r` as the `json!` code gave it before types.rs (kept here word for word).
///
/// Why: `same_json_as_before` compares the typed reply with it.
fn json_before(r: &Rack) -> Value {
    let mixers: Map<String, Value> = MIXERS
        .iter()
        .zip(&r.mixers)
        .map(|(id, m)| {
            let inputs: Vec<Value> = m
                .inputs
                .iter()
                .map(|i| json!({"flow": i.flow, "label": i.label, "sens_db": i.sens_db, "level_db": i.level_db, "a": i.a, "b": i.b, "dbfs": db(&i.peak)}))
                .collect();
            (id.to_string(), json!({"id": id, "inputs": inputs, "out_a": out_id(id, "a"), "out_b": out_id(id, "b"),
                "a_dbfs": db(&m.peak[0]), "b_dbfs": db(&m.peak[1]), "channels": m.channels, "error": m.error}))
        })
        .collect();
    let chan = |k: usize, bus: &str| {
        let c = &r.master[k];
        json!({"source": if c.ext_source { "ext" } else { "mix" }, "ext": c.ext, "ext_label": c.ext_label, "level_db": c.level_db,
            "dbfs": db(&c.peak), "out_flow": master_id(bus), "out_label": format!("M457A MASTER {}", bus.to_uppercase())})
    };
    json!({"mixers": mixers, "master": {"a": chan(0, "a"), "b": chan(1, "b")}, "sens_range": SENS_RANGE, "level_range": LEVEL_RANGE})
}

/// Checks that the typed reply is the same JSON text (keys, order, numbers) as before, for a new rack and a changed one.
#[test]
fn same_json_as_before() {
    let mut r = Rack::new();
    let text = |r: &Rack| (serde_json::to_string(&api::reply(r)).unwrap(), serde_json::to_string(&json_before(r)).unwrap());
    let (now, before) = text(&r);
    assert_eq!(now, before);
    let i = &mut r.mixers[1].inputs[2];
    i.flow = "wbs-test".into();
    i.label = "TEST".into();
    i.sens_db = 4.5;
    i.level_db = -6.25;
    i.b = true;
    i.peak = vec![0.5, 0.0];
    r.mixers[0].peak[1] = vec![1.0];
    r.mixers[0].channels = 2;
    r.mixers[0].error = "an error".into();
    r.master[1].ext_source = true;
    r.master[1].ext = "wbs-line".into();
    r.master[1].ext_label = "LINE".into();
    r.master[1].level_db = 3.0;
    r.master[1].peak = vec![0.1];
    let (now, before) = text(&r);
    assert_eq!(now, before);
}

/// Checks that a schema file is `now`, or writes it under `WBS_SCHEMA_BLESS=1`. Why: both schema tests share it.
fn check_schema(file: &str, now: String, test: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("schema").join(file);
    if std::env::var("WBS_SCHEMA_BLESS").is_ok_and(|v| v == "1") {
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
    check_schema("premix.schema.json", serde_json::to_string_pretty(&schemars::schema_for!(types::PreMix)).unwrap() + "\n", "schema_is_current");
}

/// Checks that schema/premix-post.schema.json is the JSON Schema of the POST body now.
///
/// Why: the XTM makes the TypeScript type of the face's `set` from this file.
#[test]
fn post_schema_is_current() {
    // A key not sent is no change, and null is not a value: an Option is its type alone, not [T, null].
    let gen = schemars::gen::SchemaSettings::draft07().with(|s| s.option_add_null_type = false).into_generator();
    check_schema("premix-post.schema.json", serde_json::to_string_pretty(&gen.into_root_schema_for::<body::PreMixPost>()).unwrap() + "\n", "post_schema_is_current");
}

/// Checks that each typed POST body, as JSON, parses back to itself: every key of the schema is read by `parse`.
///
/// Why: `post` applies only what `parse` gives. A key renamed in body.rs but not in `parse` would be dropped without
/// an error; this test fails on it.
#[test]
fn typed_bodies_parse_back() {
    use body::*;
    let bodies = [
        PreMixPost::Input(InputSet { id: MixerId::M457_2, input: 4, flow: Some("wbs-test".into()), sens_db: Some(-3.5), level_db: Some(6.0), a: Some(false), b: Some(true) }),
        PreMixPost::Input(InputSet { id: MixerId::M457, input: 1, ..Default::default() }),
        PreMixPost::Master(MasterSet { id: MasterId::M457A, ch: Bus::B, source: Some(types::Source::Ext), ext: Some("wbs-line".into()), level_db: Some(-12.0) }),
        PreMixPost::Master(MasterSet { ch: Bus::A, source: Some(types::Source::Mix), ..Default::default() }),
    ];
    for b in bodies {
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(parse(v.as_object().unwrap()).as_ref(), Ok(&b), "{v}");
    }
}

/// Checks that `parse` is as loose as `post` was (truthy switches, clamped numbers, trimmed flows), gives the same
/// errors, and that a bad key changes nothing.
#[test]
fn parse_is_loose_and_whole() {
    use body::*;
    let p = |v: Value| parse(v.as_object().unwrap());
    let Ok(PreMixPost::Input(i)) = p(json!({"id": "M457", "input": 2, "a": 0, "b": "on", "sens_db": 99, "level_db": -99, "flow": " wbs-x "})) else { panic!() };
    assert_eq!((i.a, i.b, i.sens_db, i.level_db, i.flow.as_deref()), (Some(false), Some(true), Some(15.0), Some(-60.0), Some("wbs-x")));
    assert_eq!(p(json!({})), Err("id is missing (M457, M457.2, M457A)".into()));
    assert_eq!(p(json!({"id": "M458", "input": 1})), Err("no pre-mixer 'M458' (M457, M457.2, M457A)".into()));
    assert_eq!(p(json!({"id": "M457", "input": 5})), Err("input must be 1 … 4".into()));
    assert_eq!(p(json!({"id": "M457A", "ch": "c"})), Err("ch must be a or b".into()));
    assert_eq!(p(json!({"id": "M457A", "ch": "a", "source": "aux"})), Err("source must be mix or ext".into()));
    assert_eq!(p(json!({"id": "M457A", "ch": "a", "ext": "wbs-premix-master-a"})), Err("M457A cannot take the bucket's own output wbs-premix-master-a".into()));
    assert_eq!(p(json!({"id": "M457.2", "input": 1, "level_db": "loud"})), Err("level_db must be a number (-60 … 10)".into()));
    // A body with a bad key is not applied in part: parse fails before apply.
    let mut r = Rack::new();
    if let Ok(b) = p(json!({"id": "M457A", "ch": "b", "source": "ext", "level_db": "x"})) {
        api::apply(&mut r, b);
    }
    assert!(!r.master[1].ext_source);
    api::apply(&mut r, p(json!({"id": "M457A", "ch": "b", "source": "ext", "level_db": 4})).unwrap());
    assert!(r.master[1].ext_source && r.master[1].level_db == 4.0);
}
