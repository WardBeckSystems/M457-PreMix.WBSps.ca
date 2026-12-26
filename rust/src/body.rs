// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The typed POST /api/premix body and its parse (XTM.WBSps.ca#22: one typed state schema for the faces and the
//! crates).
//!
//! Why: the face (web/premix.ts `set`) sends these bodies. Their JSON (JavaScript Object Notation) Schema
//! (`schema/premix-post.schema.json`, written by the test `post_schema_is_current`) gives the face its TypeScript
//! types (XTM (Ward-Beck XTM console) tools/gen-types.mjs → web/api-types.ts), so a key renamed here fails
//! `npx tsc --noEmit` in the XTM. The Rust fields are spelled out; each keeps its key on the wire with
//! `#[serde(rename)]`.
//!
//! `parse` reads a body as loosely as `post` read it before: the A / B switches take any value
//! (`wbs_values::is_switched_on`: the parameters of IS-07, IS-12 and LOGIC send 1 / 0 and "on"), a number is clamped to its
//! range, and the error texts are the same. The test `typed_bodies_parse_back` sends each typed body through `parse`,
//! so a key of the schema that `parse` does not read fails it.
//!
//! The names of the structs are the names of the TypeScript types.

use crate::types::Source;
use crate::{own_flows, LEVEL_RANGE, MIXERS, SENSITIVITY_RANGE};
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
    /// The MXL (Media eXchange Layer) flow of the input ("" for none). It cannot be an output of the rack.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    /// SENSITIVITY, decibels (−15 … +15).
    #[serde(rename = "sens_db", skip_serializing_if = "Option::is_none")]
    pub sensitivity_decibels: Option<f64>,
    /// MIXER LEVEL, decibels (−60 = OFF … +10).
    #[serde(rename = "level_db", skip_serializing_if = "Option::is_none")]
    pub level_decibels: Option<f64>,
    /// The assign to bus A.
    #[serde(rename = "a", skip_serializing_if = "Option::is_none")]
    pub assigned_to_first_bus: Option<bool>,
    /// The assign to bus B.
    #[serde(rename = "b", skip_serializing_if = "Option::is_none")]
    pub assigned_to_second_bus: Option<bool>,
}

/// A change to one channel of the M457A: the channel and the keys that change. Why: the M457A keys, knob and pick
/// send it.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone, Default)]
pub struct MasterSet {
    pub id: MasterId,
    #[serde(rename = "ch")]
    pub channel: Bus,
    /// MIX or EXTERNAL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// The EXTERNAL flow ("" for none). It cannot be an output of the rack.
    #[serde(rename = "ext", skip_serializing_if = "Option::is_none")]
    pub external_flow: Option<String>,
    /// MASTER LEVEL, decibels (−60 = OFF … +10).
    #[serde(rename = "level_db", skip_serializing_if = "Option::is_none")]
    pub level_decibels: Option<f64>,
}

/// The POST /api/premix body: one input of an M457, or one channel of the M457A. Why: `post` applies one of them.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone)]
#[serde(untagged)]
pub enum PremixPost {
    Input(InputSet),
    Master(MasterSet),
}

/// Reads number `key` of a POST body and holds it in `range`. None when the key is not there.
///
/// Why: each knob has a range, and a value that is not a number is an error.
fn number(body: &Map<String, Value>, key: &str, range: [f64; 2]) -> Result<Option<f64>, String> {
    match body.get(key) {
        None => Ok(None),
        Some(value) => value
            .as_f64()
            .map(|number| Some(number.clamp(range[0], range[1])))
            .ok_or_else(|| format!("{key} must be a number ({} … {})", range[0], range[1])),
    }
}

/// Reads the flow at key `key` (trimmed). Why: an input must not take an output of the rack (a loop).
fn flow(body: &Map<String, Value>, key: &str, id: &str) -> Result<Option<String>, String> {
    let Some(value) = body.get(key) else { return Ok(None) };
    let flow_id = value.as_str().ok_or(format!("{key} must be a flow id or \"\""))?.trim().to_string();
    if own_flows().contains(&flow_id) {
        return Err(format!("{id} cannot take the bucket's own output {flow_id}"));
    }
    Ok(Some(flow_id))
}

/// Reads a POST /api/premix body, whole, before anything changes.
///
/// Why: `post` applies only the typed body, so a bad key leaves the rack as it was.
pub fn parse(body: &Map<String, Value>) -> Result<PremixPost, String> {
    let id = body.get("id").and_then(Value::as_str).ok_or("id is missing (M457, M457.2, M457A)")?;
    if id == "M457A" {
        let channel = match body.get("ch").and_then(Value::as_str) {
            Some("a") => Bus::A,
            Some("b") => Bus::B,
            _ => return Err("ch must be a or b".into()),
        };
        let external_flow = flow(body, "ext", id)?;
        let source = match body.get("source") {
            None => None,
            Some(source) => Some(match source.as_str() {
                Some("mix") => Source::Mix,
                Some("ext") => Source::External,
                _ => return Err("source must be mix or ext".into()),
            }),
        };
        let level_decibels = number(body, "level_db", LEVEL_RANGE)?;
        return Ok(PremixPost::Master(MasterSet { id: MasterId::M457A, channel, source, external_flow, level_decibels }));
    }
    let mixer_index = MIXERS
        .iter()
        .position(|mixer| *mixer == id)
        .ok_or_else(|| format!("no pre-mixer '{id}' (M457, M457.2, M457A)"))?;
    let input = body
        .get("input")
        .and_then(Value::as_u64)
        .filter(|input_number| (1..=4).contains(input_number))
        .ok_or("input must be 1 … 4")? as usize;
    Ok(PremixPost::Input(InputSet {
        id: if mixer_index == 0 { MixerId::M457 } else { MixerId::M457_2 },
        input,
        flow: flow(body, "flow", id)?,
        sensitivity_decibels: number(body, "sens_db", SENSITIVITY_RANGE)?,
        level_decibels: number(body, "level_db", LEVEL_RANGE)?,
        assigned_to_first_bus: body.get("a").map(wbs_values::is_switched_on),
        assigned_to_second_bus: body.get("b").map(wbs_values::is_switched_on),
    }))
}
