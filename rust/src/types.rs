// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The typed GET /api/premix reply (XTM.WBSps.ca#22: one typed state schema for the faces and the crates).
//!
//! Why: the face (web/premix.ts) reads this reply. These structs give its JSON (JavaScript Object Notation) Schema
//! (`schema/premix.schema.json`, written by the test `schema_is_current`), and the XTM (Ward-Beck XTM console) makes
//! the TypeScript types of the face from that file (XTM tools/gen-types.mjs → web/api-types.ts). A field renamed here
//! then fails `npx tsc --noEmit` in the XTM.
//!
//! The JSON is the same as the `json!` reply before: the same keys in the same order (serde_json preserve_order).
//! The test `same_json_as_before` checks it. The Rust fields are spelled out; each keeps its key on the wire with
//! `#[serde(rename)]`.
//!
//! The names of the structs are the names of the TypeScript types.

use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;

/// One input of an M457. Why: the four input columns of the M457 face draw from it.
#[derive(Serialize, JsonSchema)]
pub struct PremixInput {
    /// The MXL (Media eXchange Layer) flow of the input ("" for none).
    pub flow: String,
    /// The name of the flow, as its sender gives it.
    pub label: String,
    /// The SENSITIVITY trim, decibels (−15 … +15).
    #[serde(rename = "sens_db")]
    pub sensitivity_decibels: f64,
    /// MIXER LEVEL, decibels (−60 = OFF … +10).
    #[serde(rename = "level_db")]
    pub level_decibels: f64,
    /// The assign to bus A.
    #[serde(rename = "a")]
    pub assigned_to_first_bus: bool,
    /// The assign to bus B.
    #[serde(rename = "b")]
    pub assigned_to_second_bus: bool,
    /// The peak of each channel of the input, dBFS (decibels relative to Full Scale; −120 for silence).
    pub dbfs: Vec<f64>,
}

/// One M457 pre-mixer. Why: the M457 face draws from it.
#[derive(Serialize, JsonSchema)]
pub struct Mixer {
    /// M457 or M457.2.
    pub id: String,
    /// The four inputs.
    pub inputs: Vec<PremixInput>,
    /// The flow of bus A.
    #[serde(rename = "out_a")]
    pub output_flow_first_bus: String,
    /// The flow of bus B.
    #[serde(rename = "out_b")]
    pub output_flow_second_bus: String,
    /// The peak of each channel of bus A, dBFS.
    #[serde(rename = "a_dbfs")]
    pub first_bus_dbfs: Vec<f64>,
    /// The peak of each channel of bus B, dBFS.
    #[serde(rename = "b_dbfs")]
    pub second_bus_dbfs: Vec<f64>,
    /// The width of the buses: the widest input.
    pub channels: usize,
    /// The last error of the pre-mixer ("" for none).
    pub error: String,
}

/// What a channel of the M457A plays. Why: its SW10 picks the buses of the pre-mixers or an EXTERNAL line.
#[derive(Serialize, JsonSchema, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The summing buses of the pre-mixers.
    Mix,
    /// The EXTERNAL flow.
    #[serde(rename = "ext")]
    External,
}

/// One channel (A or B) of the M457A master. Why: the M457A face draws from it.
#[derive(Serialize, JsonSchema)]
pub struct MasterChannel {
    pub source: Source,
    /// The EXTERNAL flow ("" for none).
    #[serde(rename = "ext")]
    pub external_flow: String,
    /// The name of the EXTERNAL flow, as its sender gives it.
    #[serde(rename = "ext_label")]
    pub external_label: String,
    /// MASTER LEVEL, decibels (−60 = OFF … +10).
    #[serde(rename = "level_db")]
    pub level_decibels: f64,
    /// The peak of each channel of the output, dBFS.
    pub dbfs: Vec<f64>,
    /// The flow of the output.
    pub out_flow: String,
    /// The name of the output (M457A MASTER A, B).
    pub out_label: String,
}

/// The two channels of the M457A. Why: the face picks a channel by its letter.
#[derive(Serialize, JsonSchema)]
pub struct Master {
    #[serde(rename = "a")]
    pub first_channel: MasterChannel,
    #[serde(rename = "b")]
    pub second_channel: MasterChannel,
}

/// The GET /api/premix reply: both M457s, the M457A and the ranges of the knobs.
///
/// Why: the MIX face draws from it, and each POST answers with it.
#[derive(Serialize, JsonSchema)]
pub struct Premix {
    /// The pre-mixers by id (M457, M457.2).
    pub mixers: BTreeMap<String, Mixer>,
    pub master: Master,
    /// The range of SENSITIVITY, decibels.
    #[serde(rename = "sens_range")]
    pub sensitivity_range: [f64; 2],
    /// The range of MIXER LEVEL and MASTER LEVEL, decibels. The bottom is off.
    pub level_range: [f64; 2],
}
