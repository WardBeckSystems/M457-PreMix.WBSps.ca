// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The typed POST /api/premix body and its parse (XTM.WBSps.ca#22: one typed state schema for the faces and the
//! crates).
//!
//! Why: the face (web/premix.ts `set`) sends these bodies. Their JSON Schema (`schema/premix-post.schema.json`, written
//! by the test `post_schema_is_current`) gives the face its TypeScript types (XTM tools/gen-types.mjs →
//! web/api-types.ts), so a key renamed here fails `npx tsc --noEmit` in the XTM.
//!
//! `parse` reads a body as loosely as `post` read it before: the A / B switches take any value
//! (`wbs_pyshim::truthy`: the parameters of IS-07, IS-12 and LOGIC send 1 / 0 and "on"), a number is clamped to its
//! range, and the error texts are the same. The test `typed_bodies_parse_back` sends each typed body through `parse`,
//! so a key of the schema that `parse` does not read fails it.
//!
//! The names of the structs are the names of the TypeScript types.

use crate::types::Source;
use crate::{own_flows, LEVEL_RANGE, MIXERS, SENS_RANGE};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

/// The id of an M457. Why: the face names the pre-mixer it changes.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone, Copy, Default)]
pub enum MixerId {
    #[default]
    #[serde(rename = "M457")]
    M457,
    #[serde(rename = "M457.2")]
    M457_2,
}

/// The id of the M457A. Why: one value, so that the face's type tells a master change from an input change.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone, Copy, Default)]
pub enum MasterId {
    #[default]
    M457A,
}

/// A channel of the M457A. Why: the master has two, A and B.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
pub enum Bus {
    #[default]
    A,
    B,
}

/// A change to one input of an M457: `id`, `input` and the keys that change. Why: the M457 knobs, keys and picks send
/// it.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone, Default)]
pub struct InputSet {
    pub id: MixerId,
    /// The input, 1 … 4.
    pub input: usize,
    /// The MXL flow of the input ("" for none). It cannot be an output of the rack.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    /// SENSITIVITY, dB (−15 … +15).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sens_db: Option<f64>,
    /// MIXER LEVEL, dB (−60 = OFF … +10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_db: Option<f64>,
    /// The assign to bus A.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub a: Option<bool>,
    /// The assign to bus B.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub b: Option<bool>,
}

/// A change to one channel of the M457A: `ch` and the keys that change. Why: the M457A keys, knob and pick send it.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone, Default)]
pub struct MasterSet {
    pub id: MasterId,
    pub ch: Bus,
    /// MIX or EXTERNAL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// The EXTERNAL flow ("" for none). It cannot be an output of the rack.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext: Option<String>,
    /// MASTER LEVEL, dB (−60 = OFF … +10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_db: Option<f64>,
}

/// The POST /api/premix body: one input of an M457, or one channel of the M457A. Why: `post` applies one of them.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone)]
#[serde(untagged)]
pub enum PreMixPost {
    Input(InputSet),
    Master(MasterSet),
}

/// Reads number `k` of a POST body and holds it in range `r`. None when the key is not there.
///
/// Why: each knob has a range, and a value that is not a number is an error.
fn num(d: &Map<String, Value>, k: &str, r: [f64; 2]) -> Result<Option<f64>, String> {
    match d.get(k) {
        None => Ok(None),
        Some(v) => v.as_f64().map(|x| Some(x.clamp(r[0], r[1]))).ok_or_else(|| format!("{k} must be a number ({} … {})", r[0], r[1])),
    }
}

/// Reads the flow at key `k` (trimmed). Why: an input must not take an output of the rack (a loop).
fn flow(d: &Map<String, Value>, k: &str, id: &str) -> Result<Option<String>, String> {
    let Some(v) = d.get(k) else { return Ok(None) };
    let v = v.as_str().ok_or(format!("{k} must be a flow id or \"\""))?.trim().to_string();
    if own_flows().contains(&v) {
        return Err(format!("{id} cannot take the bucket's own output {v}"));
    }
    Ok(Some(v))
}

/// Reads a POST /api/premix body, whole, before anything changes.
///
/// Why: `post` applies only the typed body, so a bad key leaves the rack as it was.
pub fn parse(d: &Map<String, Value>) -> Result<PreMixPost, String> {
    let id = d.get("id").and_then(Value::as_str).ok_or("id is missing (M457, M457.2, M457A)")?;
    if id == "M457A" {
        let ch = match d.get("ch").and_then(Value::as_str) { Some("a") => Bus::A, Some("b") => Bus::B, _ => return Err("ch must be a or b".into()) };
        let ext = flow(d, "ext", id)?;
        let source = match d.get("source") {
            None => None,
            Some(s) => Some(match s.as_str() { Some("mix") => Source::Mix, Some("ext") => Source::Ext, _ => return Err("source must be mix or ext".into()) }),
        };
        let level_db = num(d, "level_db", LEVEL_RANGE)?;
        return Ok(PreMixPost::Master(MasterSet { id: MasterId::M457A, ch, source, ext, level_db }));
    }
    let m = MIXERS.iter().position(|x| *x == id).ok_or_else(|| format!("no pre-mixer '{id}' (M457, M457.2, M457A)"))?;
    let input = d.get("input").and_then(Value::as_u64).filter(|n| (1..=4).contains(n)).ok_or("input must be 1 … 4")? as usize;
    Ok(PreMixPost::Input(InputSet {
        id: if m == 0 { MixerId::M457 } else { MixerId::M457_2 },
        input,
        flow: flow(d, "flow", id)?,
        sens_db: num(d, "sens_db", SENS_RANGE)?,
        level_db: num(d, "level_db", LEVEL_RANGE)?,
        a: d.get("a").map(wbs_pyshim::truthy),
        b: d.get("b").map(wbs_pyshim::truthy),
    }))
}
