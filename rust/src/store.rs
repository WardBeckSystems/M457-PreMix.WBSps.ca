// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The saved state of the PRE-MIXERS rack: premix.json next to the log of the Tap.
//!
//! Why a separate file: the disk is one job. Used by: api.rs (`save` after each POST), lib.rs (`restore` at the
//! start).

use crate::{rack, MasterChannelState, LEVEL_RANGE, MIXERS, SENSITIVITY_RANGE};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use wbs_rackio::lock;

/// Gives the path of premix.json, next to the log of the Tap. Why: the rack stays with the other Tap state.
fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("premix.json")
}

/// Writes the inputs and the master to premix.json. A failure goes to the log.
///
/// Why: the rack must come back as it was after a restart of the Tap. The keys are the stored keys of premix.json.
pub(crate) fn save() {
    let saved = {
        let rack_state = lock(rack());
        let mixers: Map<String, Value> = MIXERS
            .iter()
            .zip(&rack_state.mixers)
            .map(|(id, mixer)| {
                let inputs = mixer
                    .inputs
                    .iter()
                    .map(|input| {
                        json!({"flow": input.flow, "sens_db": input.sensitivity_decibels, "level_db": input.level_decibels,
                            "a": input.assigned_to_first_bus, "b": input.assigned_to_second_bus})
                    })
                    .collect::<Vec<_>>();
                (id.to_string(), json!({ "inputs": inputs }))
            })
            .collect();
        let master_channel = |channel: &MasterChannelState| {
            json!({"source": if channel.plays_external { "ext" } else { "mix" }, "ext": channel.external_flow, "level_db": channel.level_decibels})
        };
        json!({"mixers": mixers, "master": {"a": master_channel(&rack_state.master[0]), "b": master_channel(&rack_state.master[1])}})
    };
    let path = file();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(write_error) = std::fs::write(&path, serde_json::to_string_pretty(&saved).unwrap_or_default()) {
        wbs_log::warn("premix", &format!("could not save {}: {write_error}", path.display()));
    }
}

/// Reads premix.json into the rack, with each value held in its range. Why: `start` brings back the rack.
pub(crate) fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(saved) = serde_json::from_str::<Value>(&text) else { return };
    let mut rack_state = lock(rack());
    let number = |object: &Value, key: &str, default: f64| object.get(key).and_then(Value::as_f64).unwrap_or(default);
    for (mixer_index, id) in MIXERS.iter().enumerate() {
        let Some(saved_inputs) = saved.pointer(&format!("/mixers/{id}/inputs")).and_then(Value::as_array) else { continue };
        for (input_index, saved_input) in saved_inputs.iter().take(4).enumerate() {
            let input = &mut rack_state.mixers[mixer_index].inputs[input_index];
            input.flow = saved_input.get("flow").and_then(Value::as_str).unwrap_or_default().to_string();
            input.sensitivity_decibels = number(saved_input, "sens_db", 0.0).clamp(SENSITIVITY_RANGE[0], SENSITIVITY_RANGE[1]);
            input.level_decibels = number(saved_input, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
            input.assigned_to_first_bus = saved_input.get("a").and_then(Value::as_bool).unwrap_or(true);
            input.assigned_to_second_bus = saved_input.get("b").and_then(Value::as_bool).unwrap_or(false);
        }
    }
    for (channel_index, letter) in ["a", "b"].iter().enumerate() {
        let Some(saved_channel) = saved.pointer(&format!("/master/{letter}")) else { continue };
        let channel = &mut rack_state.master[channel_index];
        channel.plays_external = saved_channel.get("source").and_then(Value::as_str) == Some("ext");
        channel.external_flow = saved_channel.get("ext").and_then(Value::as_str).unwrap_or_default().to_string();
        channel.level_decibels = number(saved_channel, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
    }
}
