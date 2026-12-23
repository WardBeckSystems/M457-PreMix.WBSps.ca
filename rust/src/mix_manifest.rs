// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! What the pre-mix masters A and B are made of, as far as the M457 pre-mixers and the ten M450 radio mixers know it.
//!
//! Why: the user, 2026-12-22: "I want to be able to see in the audio flux capacitor all the channels that make up the master M1 M2 ... so a user can
//! pick a track and jump back to the source". Registered with `wbs_rackio::manifest` once, by `lib.rs` `start`.
//! PREMIX A is master A (flow wbs-premix-master-a), PREMIX B is master B (they feed the console's channels; the console's masters are M1 and M2, faders). A source is an input assigned to that bus, the master's external input, or the input that
//! a radio mixer has picked while its M1 or M2 switch is on. The M457 and the M450 have no pan and no delay: those stay empty.

use crate::{api, radio};
use serde_json::Value;
use wbs_rackio::manifest::{MixManifest, MixSource};

/// Reads a text field of a JSON (JavaScript Object Notation) object, or "".
fn text(object: &Value, key: &str) -> String {
    object.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// Reads a number field of a JSON object, or 0.
fn number(object: &Value, key: &str) -> f64 {
    object.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Gives the manifests of master A and B from the M457 pre-mixers and the M450 radio mixers.
pub(crate) fn manifests() -> Vec<MixManifest> {
    let premix = api::status();
    let mut first = MixManifest { master: "PREMIX A".into(), flow: text(&premix["master"]["a"], "out_flow"), label: text(&premix["master"]["a"], "out_label"), sources: Vec::new() };
    let mut second = MixManifest { master: "PREMIX B".into(), flow: text(&premix["master"]["b"], "out_flow"), label: text(&premix["master"]["b"], "out_label"), sources: Vec::new() };
    if let Some(mixers) = premix["mixers"].as_object() {
        for (mixer_id, mixer) in mixers {
            let owner = mixer_id.split('.').next().unwrap_or("M457").to_string();
            for (input_index, input) in mixer["inputs"].as_array().into_iter().flatten().enumerate() {
                let flow = text(input, "flow");
                if flow.is_empty() {
                    continue;
                }
                let label = match text(input, "label").as_str() {
                    "" => format!("{mixer_id} INPUT {}", input_index + 1),
                    named => named.to_string(),
                };
                let source = MixSource {
                    flow, label, owner: owner.clone(), view: "premix".into(), level_decibels: number(input, "level_db"),
                    channels: input["dbfs"].as_array().map_or(1, Vec::len).max(1), rate_hertz: 48_000, pan: None, delay_samples: None,
                };
                if input["a"].as_bool().unwrap_or(false) {
                    first.sources.push(source.clone());
                }
                if input["b"].as_bool().unwrap_or(false) {
                    second.sources.push(source);
                }
            }
        }
    }
    for (side, manifest) in [("a", &mut first), ("b", &mut second)] {
        let master = &premix["master"][side];
        if text(master, "source") == "ext" && !text(master, "ext").is_empty() {
            let label = match text(master, "ext_label").as_str() {
                "" => "EXTERNAL".to_string(),
                named => named.to_string(),
            };
            manifest.sources.push(MixSource {
                flow: text(master, "ext"), label, owner: "M457".into(), view: "premix".into(), level_decibels: number(master, "level_db"),
                channels: 2, rate_hertz: 48_000, pan: None, delay_samples: None,
            });
        }
    }
    for radio_state in radio::status_all()["radios"].as_array().into_iter().flatten() {
        let picks_second = text(radio_state, "input") == "b";
        let flow = text(radio_state, if picks_second { "flow_b" } else { "flow_a" });
        if flow.is_empty() {
            continue;
        }
        let number_of_radio = radio_state["n"].as_u64().unwrap_or(1);
        let source = MixSource {
            flow, label: format!("RADIO MIXER {number_of_radio} INPUT {}", if picks_second { "B" } else { "A" }), owner: format!("M450 · {number_of_radio}"), view: "radiomix".into(),
            level_decibels: number(radio_state, "level_db"), channels: radio_state["dbfs"]["input"].as_array().map_or(1, Vec::len).max(1), rate_hertz: 48_000, pan: None, delay_samples: None,
        };
        if radio_state["m1"].as_bool().unwrap_or(false) {
            first.sources.push(source.clone());
        }
        if radio_state["m2"].as_bool().unwrap_or(false) {
            second.sources.push(source);
        }
    }
    vec![first, second]
}
