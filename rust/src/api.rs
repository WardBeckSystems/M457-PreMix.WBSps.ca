// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API (application programming interface) of the PRE-MIXERS rack: GET and POST /api/premix, and the devices
//! list (GET /api/plugins).
//!
//! Why a separate file: the API reads and changes the rack, but does not play audio or touch the disk itself.
//! Used by: lib.rs (re-exports `status`, `post`, `devices`), plugin.rs.

use crate::body::{parse, Bus, MixerId, PremixPost};
use crate::store::save;
use crate::{master_id, out_id, rack, types, Rack, LEVEL_RANGE, MIXERS, RECEIVER_REVISION, SENSITIVITY_RANGE};
use serde_json::{json, Map, Value};
use std::sync::atomic::Ordering;
use wbs_rackio::lock;

/// Gives peaks in dBFS (decibels relative to Full Scale), rounded to 0.1 decibels, −120 for silence. Why: the faces
/// show dBFS.
fn peaks_dbfs(peaks: &[f32]) -> Vec<f64> {
    peaks.iter().map(|peak| if *peak > 1e-6 { (20.0 * peak.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the state for GET /api/premix: both M457s, the master, and the ranges.
///
/// Why: the MIX face of the XTM (Ward-Beck XTM console) draws from this answer, and each POST answers with it.
pub fn status() -> Value {
    // The audio thread waits for this lock: it is held for the copy only, and the text is built after that.
    let reply = reply(&lock(rack()));
    serde_json::to_value(reply).unwrap_or(Value::Null)
}

/// Gives the typed reply of rack `rack_state` (types.rs). Why: `status` sends it, and the tests compare it with the
/// old JSON (JavaScript Object Notation).
pub(crate) fn reply(rack_state: &Rack) -> types::Premix {
    let mixers = MIXERS
        .iter()
        .zip(&rack_state.mixers)
        .map(|(id, mixer)| {
            let inputs = mixer
                .inputs
                .iter()
                .map(|input| types::PremixInput {
                    flow: input.flow.clone(),
                    label: input.label.clone(),
                    sensitivity_decibels: input.sensitivity_decibels,
                    level_decibels: input.level_decibels,
                    assigned_to_first_bus: input.assigned_to_first_bus,
                    assigned_to_second_bus: input.assigned_to_second_bus,
                    dbfs: peaks_dbfs(&input.peak),
                })
                .collect();
            let mixer_reply = types::Mixer {
                id: id.to_string(),
                inputs,
                output_flow_first_bus: out_id(id, "a"),
                output_flow_second_bus: out_id(id, "b"),
                first_bus_dbfs: peaks_dbfs(&mixer.peak[0]),
                second_bus_dbfs: peaks_dbfs(&mixer.peak[1]),
                channels: mixer.channels,
                error: mixer.error.clone(),
            };
            (id.to_string(), mixer_reply)
        })
        .collect();
    let master_channel = |channel_index: usize, bus: &str| {
        let channel = &rack_state.master[channel_index];
        types::MasterChannel {
            source: if channel.plays_external { types::Source::External } else { types::Source::Mix },
            external_flow: channel.external_flow.clone(),
            external_label: channel.external_label.clone(),
            level_decibels: channel.level_decibels,
            dbfs: peaks_dbfs(&channel.peak),
            out_flow: master_id(bus),
            out_label: format!("M457A MASTER {}", bus.to_uppercase()),
        }
    };
    types::Premix {
        mixers,
        master: types::Master { first_channel: master_channel(0, "a"), second_channel: master_channel(1, "b") },
        sensitivity_range: SENSITIVITY_RANGE,
        level_range: LEVEL_RANGE,
    }
}

/// Gives the devices of the rack (GET /api/plugins): the two M457 pre-mixers and the M457A master.
///
/// Why: the Tap lists each device of each plugin. The call is fast: it reads the rack under its lock.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let rack_state = lock(rack());
    let mut devices: Vec<wbs_plugin::Device> = MIXERS
        .iter()
        .zip(&rack_state.mixers)
        .enumerate()
        .map(|(mixer_index, (id, mixer))| wbs_plugin::Device {
            id: id.to_string(),
            label: format!("{id} PRE-MIXER"),
            kind: "pre-mixer".into(),
            on: rack_state.transmitters[2 * mixer_index].is_some() || rack_state.transmitters[2 * mixer_index + 1].is_some(),
            writes: vec![out_id(id, "a"), out_id(id, "b")],
            reads: mixer.inputs.iter().filter(|input| !input.flow.is_empty()).map(|input| input.flow.clone()).collect(),
            endpoints: vec![format!("/api/premix#{id}")],
            extra: json!({"channels": mixer.channels, "error": mixer.error}),
        })
        .collect();
    let source_name = |channel_index: usize| if rack_state.master[channel_index].plays_external { "ext" } else { "mix" };
    devices.push(wbs_plugin::Device {
        id: "M457A".into(),
        label: "M457A PRE-MIXER MASTER".into(),
        kind: "pre-mixer-master".into(),
        on: rack_state.transmitters[4].is_some() || rack_state.transmitters[5].is_some(),
        writes: vec![master_id("a"), master_id("b")],
        // Each channel reads the buses of the pre-mixers, or its EXTERNAL line.
        reads: ["a", "b"]
            .iter()
            .zip(&rack_state.master)
            .flat_map(|(bus, channel)| {
                if channel.plays_external { vec![channel.external_flow.clone()] } else { MIXERS.iter().map(|mixer| out_id(mixer, bus)).collect() }
            })
            .filter(|flow| !flow.is_empty())
            .collect(),
        endpoints: vec!["/api/premix#M457A".into()],
        extra: json!({"a": {"source": source_name(0), "level_db": rack_state.master[0].level_decibels},
                      "b": {"source": source_name(1), "level_db": rack_state.master[1].level_decibels}}),
    });
    devices
}

/// Does one POST /api/premix: an input of an M457, or a channel of the M457A. Saves premix.json and answers with the
/// whole state.
///
/// Why: each knob, key and pick of the MIX face comes here. `body::parse` reads the whole body first, so a bad key
/// changes nothing. A new flow tells the worker to open the receivers again.
pub fn post(body: &Map<String, Value>) -> Result<Value, String> {
    apply(&mut lock(rack()), parse(body)?);
    save();
    Ok(status())
}

/// Applies a typed POST body to rack `rack_state`. Why: `post` and the tests share it.
pub(crate) fn apply(rack_state: &mut Rack, body: PremixPost) {
    match body {
        PremixPost::Master(change) => {
            let channel = &mut rack_state.master[if change.channel == Bus::A { 0 } else { 1 }];
            if let Some(source) = change.source {
                channel.plays_external = source == types::Source::External;
            }
            if let Some(external_flow) = change.external_flow {
                if channel.external_flow != external_flow {
                    channel.external_flow = external_flow;
                    channel.external_label.clear();
                    RECEIVER_REVISION.fetch_add(1, Ordering::AcqRel);
                }
            }
            if let Some(level_decibels) = change.level_decibels {
                channel.level_decibels = level_decibels;
            }
        }
        PremixPost::Input(change) => {
            let input = &mut rack_state.mixers[if change.id == MixerId::M457 { 0 } else { 1 }].inputs[change.input - 1];
            if let Some(flow) = change.flow {
                if input.flow != flow {
                    input.flow = flow;
                    input.label.clear();
                    input.peak.clear();
                    RECEIVER_REVISION.fetch_add(1, Ordering::AcqRel);
                }
            }
            if let Some(sensitivity_decibels) = change.sensitivity_decibels {
                input.sensitivity_decibels = sensitivity_decibels;
            }
            if let Some(level_decibels) = change.level_decibels {
                input.level_decibels = level_decibels;
            }
            if let Some(assigned) = change.assigned_to_first_bus {
                input.assigned_to_first_bus = assigned;
            }
            if let Some(assigned) = change.assigned_to_second_bus {
                input.assigned_to_second_bus = assigned;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_two_premixers_and_the_master() {
        let devices = devices();
        assert_eq!(devices.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["M457", "M457.2", "M457A"]);
        assert_eq!(devices[1].writes, ["wbs-premix-m457-2-a", "wbs-premix-m457-2-b"]);
        assert_eq!(devices[2].kind, "pre-mixer-master");
    }
}
