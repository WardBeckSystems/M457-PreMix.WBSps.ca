// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck Systems Ltd).
//! The M450 RADIO MIXER: one big knob, two inputs, an early radio console's channel.
//!
//! Why: the user, 2026-12-22: "the first bucket in mixer needs to be a new module. It is very simple. It is a big 2 module wide knob. It has an
//! input switch A and B like an early radio console. It needs 2 inputs. A big knob. It feeds M1 or M2 based on switches. Then there is a Phone Button".
//!
//! - INPUT A, INPUT B: two MXL (Media eXchange Layer) flows. The INPUT switch picks which one the knob works.
//! - LEVEL: the big knob, the same law as the M457 (off, then -60 ... +10 decibels).
//! - M1, M2: two switches. Each puts the picked input on its output (wbs-radiomix-m1, wbs-radiomix-m2). Both may be on.
//! - PHONE: puts the picked input, before the knob, on the headphone output (wbs-radiomix-phone) so it can be heard without feeding M1 or M2
//!   (the "phone" or audition key of a radio console).
//!
//! Ten of them fill the bucket (user, 2026-12-22: "this is amazing now put 10 of them in the rack", "bucket"). GET /api/radiomix gives `{radios: [ten states]}`
//! (each with its `n`, 1 ... 10, and the state and the peaks). POST /api/radiomix: `{n: 1 ... 10, input: "a"|"b", level_db, m1, m2, phone, flow_a, flow_b}`.
//! One thread each (radio_worker.rs) reads the two flows and writes the three outputs (wbs-radiomix-<n>-m1, -m2, -phone). The states are kept in radiomix.json
//! next to the Tap's log, an array of ten.

use crate::radio_worker::radio_loop;
use crate::{room_for_peaks, LEVEL_RANGE};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use wbs_mxl::MxlFlow;
use wbs_rackio::lock;

/// How many M450 fill the bucket.
pub const INSTANCES: usize = 10;
/// The three outputs of each, in order.
const OUTPUT_NAMES: [&str; 3] = ["m1", "m2", "phone"];

/// Gives the id of output `slot` of M450 `instance` (counted from 0). Why: the face, the worker and the devices list must use the same ids.
pub fn output_id(instance: usize, slot: usize) -> String {
    format!("wbs-radiomix-{}-{}", instance + 1, OUTPUT_NAMES[slot])
}

/// Gives the label of output `slot` of M450 `instance`, as the flow lists show it.
pub(crate) fn output_label(instance: usize, slot: usize) -> String {
    format!("M450 RADIO MIXER {} {}", instance + 1, OUTPUT_NAMES[slot].to_uppercase())
}

/// The M450's state.
#[derive(Clone)]
pub(crate) struct Radio {
    pub first_input_flow: String,
    pub second_input_flow: String,
    pub first_input_label: String,
    pub second_input_label: String,
    /// True: INPUT B is picked. False: INPUT A.
    pub picks_second_input: bool,
    pub level_decibels: f64,
    pub feeds_first_output: bool,
    pub feeds_second_output: bool,
    pub phone: bool,
    pub peak_input: Vec<f32>,
    pub peak_first_output: Vec<f32>,
    pub peak_second_output: Vec<f32>,
    pub peak_phone: Vec<f32>,
    pub error: String,
    /// Increases on each change of a flow. Why: the worker then opens the receivers again.
    pub revision: u64,
    pub transmitters: [Option<Arc<MxlFlow>>; 3],
    /// The channels that the outputs must have. The worker says it, and the opener thread makes them.
    pub wanted_width: usize,
}

/// Gives the state of M450 `instance` (counted from 0).
pub(crate) fn radio(instance: usize) -> &'static Mutex<Radio> {
    static RADIOS: OnceLock<Vec<Mutex<Radio>>> = OnceLock::new();
    &RADIOS.get_or_init(|| {
        (0..INSTANCES).map(|_| {
        Mutex::new(Radio {
            first_input_flow: String::new(), second_input_flow: String::new(), first_input_label: String::new(), second_input_label: String::new(), picks_second_input: false, level_decibels: 0.0,
            feeds_first_output: true, feeds_second_output: false, phone: false, peak_input: room_for_peaks(), peak_first_output: room_for_peaks(), peak_second_output: room_for_peaks(), peak_phone: room_for_peaks(),
            error: String::new(), revision: 1, transmitters: Default::default(), wanted_width: 1,
        })
        }).collect()
    })[instance]
}

fn dbfs(peaks_now: &[f32]) -> Vec<f64> {
    peaks_now.iter().map(|peak| if *peak > 1e-6 { (20.0 * peak.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the state of M450 `instance` (counted from 0).
pub fn status(instance: usize) -> Value {
    // The audio thread waits for this lock: it is held for a copy only, and the text is built after that.
    let state = lock(radio(instance)).clone();
    json!({
        "id": "M450", "n": instance + 1, "input": if state.picks_second_input { "b" } else { "a" }, "level_db": state.level_decibels, "level_range": LEVEL_RANGE,
        "m1": state.feeds_first_output, "m2": state.feeds_second_output, "phone": state.phone,
        "flow_a": state.first_input_flow, "flow_b": state.second_input_flow, "label_a": state.first_input_label, "label_b": state.second_input_label,
        "outputs": {"m1": output_id(instance, 0), "m2": output_id(instance, 1), "phone": output_id(instance, 2)},
        "dbfs": {"input": dbfs(&state.peak_input), "m1": dbfs(&state.peak_first_output), "m2": dbfs(&state.peak_second_output), "phone": dbfs(&state.peak_phone)},
        "error": state.error,
    })
}

/// Applies POST /api/radiomix and gives the new state. A wrong field refuses the whole POST.
pub fn status_all() -> Value {
    json!({"radios": (0..INSTANCES).map(status).collect::<Vec<_>>()})
}

/// Applies POST /api/radiomix to the M450 named by `n` (1 ... 10, 1 when left out) and gives all ten states. A wrong field refuses the whole POST.
pub fn post(body: &Map<String, Value>) -> Result<Value, String> {
    let number = match body.get("n") {
        None => 1,
        Some(value) => value.as_u64().filter(|number| (1..=INSTANCES as u64).contains(number)).ok_or("n: 1 ... 10")?,
    };
    post_one(number as usize - 1, body)?;
    Ok(status_all())
}

fn post_one(instance: usize, body: &Map<String, Value>) -> Result<(), String> {
    {
        let mut state = lock(radio(instance));
        let mut next = state.clone();
        if let Some(input) = body.get("input") {
            next.picks_second_input = match input.as_str() {
                Some("a") => false,
                Some("b") => true,
                _ => return Err("input: \"a\" or \"b\"".into()),
            };
        }
        if let Some(level) = body.get("level_db") {
            next.level_decibels = level.as_f64().ok_or("level_db: a number")?.clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
        }
        for (key, slot) in [("m1", &mut next.feeds_first_output), ("m2", &mut next.feeds_second_output), ("phone", &mut next.phone)] {
            if let Some(value) = body.get(key) {
                *slot = value.as_bool().ok_or_else(|| format!("{key}: true or false"))?;
            }
        }
        for (key, slot) in [("flow_a", &mut next.first_input_flow), ("flow_b", &mut next.second_input_flow)] {
            if let Some(value) = body.get(key) {
                let flow = value.as_str().ok_or_else(|| format!("{key}: a flow id, or \"\" for none"))?;
                if flow.starts_with("wbs-radiomix-") && flow.contains("-m") || flow.starts_with("wbs-radiomix-") && flow.ends_with("-phone") {
                    return Err(format!("{key}: an output of the M450 itself (a loop)"));
                }
                *slot = flow.to_string();
            }
        }
        if next.first_input_flow != state.first_input_flow || next.second_input_flow != state.second_input_flow {
            next.revision += 1;
        }
        let state = &mut *state;
        // The lists of the meters stay: they have the room that the audio thread needs.
        for (kept, copied) in [(&mut state.peak_input, &mut next.peak_input), (&mut state.peak_first_output, &mut next.peak_first_output), (&mut state.peak_second_output, &mut next.peak_second_output), (&mut state.peak_phone, &mut next.peak_phone)] {
            std::mem::swap(kept, copied);
        }
        *state = next;
    }
    save();
    Ok(())
}

fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("radiomix.json")
}

/// Writes the ten states to radiomix.json. Why: the console must come back as it was.
fn save() {
    let saved: Vec<Value> = (0..INSTANCES).map(|instance| {
        let state = lock(radio(instance));
        json!({"input": if state.picks_second_input { "b" } else { "a" }, "level_db": state.level_decibels, "m1": state.feeds_first_output, "m2": state.feeds_second_output, "phone": state.phone, "flow_a": state.first_input_flow, "flow_b": state.second_input_flow})
    }).collect();
    let path = file();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(write_error) = std::fs::write(&path, serde_json::to_string_pretty(&saved).unwrap_or_default()) {
        wbs_log::warn("radiomix", &format!("could not save {}: {write_error}", path.display()));
    }
}

/// Reads radiomix.json into the states (an object from before the ten is the first M450). Why: `start` brings the console back.
fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(saved) = serde_json::from_str::<Value>(&text) else { return };
    let list = match saved {
        Value::Array(list) => list,
        other => vec![other],
    };
    for (instance, entry) in list.iter().enumerate().take(INSTANCES) {
        if let Some(object) = entry.as_object() {
            restore_one(instance, object);
        }
    }
}

fn restore_one(instance: usize, body: &Map<String, Value>) {
    let mut state = lock(radio(instance));
    if let Some(input) = body.get("input").and_then(Value::as_str) {
        state.picks_second_input = input == "b";
    }
    if let Some(level) = body.get("level_db").and_then(Value::as_f64) {
        state.level_decibels = level.clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
    }
    state.feeds_first_output = body.get("m1").and_then(Value::as_bool).unwrap_or(true);
    state.feeds_second_output = body.get("m2").and_then(Value::as_bool).unwrap_or(false);
    state.phone = body.get("phone").and_then(Value::as_bool).unwrap_or(false);
    state.first_input_flow = body.get("flow_a").and_then(Value::as_str).unwrap_or_default().to_string();
    state.second_input_flow = body.get("flow_b").and_then(Value::as_str).unwrap_or_default().to_string();
    state.revision += 1;
}

/// Gives the devices of the ten M450 for GET /api/plugins.
pub fn devices() -> Vec<wbs_plugin::Device> {
    (0..INSTANCES).map(|instance| {
        // The audio thread waits for this lock: it is held for the copy only.
        let state = lock(radio(instance)).clone();
        wbs_plugin::Device {
            id: if instance == 0 { "M450".into() } else { format!("M450.{}", instance + 1) },
            label: format!("M450 RADIO MIXER {}", instance + 1),
            kind: "radio-mixer".into(),
            on: state.transmitters.iter().any(Option::is_some),
            writes: (0..3).map(|slot| output_id(instance, slot)).collect(),
            reads: [&state.first_input_flow, &state.second_input_flow].into_iter().filter(|flow| !flow.is_empty()).cloned().collect(),
            endpoints: vec!["/api/radiomix".into()],
            extra: json!({"n": instance + 1, "input": if state.picks_second_input { "b" } else { "a" }, "error": state.error}),
        }
    }).collect()
}

/// Restores the state and starts the thread. Why: lib.rs `start` calls it once.
pub(crate) fn start() {
    restore();
    for instance in 0..INSTANCES {
        std::thread::Builder::new().name(format!("radiomix-{}", instance + 1)).spawn(move || radio_loop(instance)).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_changes_the_switches_and_refuses_a_wrong_field() {
        let body = |text: &str| serde_json::from_str::<Map<String, Value>>(text).unwrap();
        let reply = post(&body(r#"{"n": 2, "input": "b", "level_db": -6, "m1": false, "m2": true, "phone": true}"#)).unwrap();
        let reply = &reply["radios"][1];
        assert!(post(&body(r#"{"n": 11}"#)).is_err());
        assert_eq!((reply["input"].as_str(), reply["m1"].as_bool(), reply["m2"].as_bool(), reply["phone"].as_bool()), (Some("b"), Some(false), Some(true), Some(true)));
        assert_eq!(reply["level_db"].as_f64(), Some(-6.0));
        assert!(post(&body(r#"{"input": "c"}"#)).is_err());
        assert!(post(&body(r#"{"flow_a": "wbs-radiomix-3-m1"}"#)).unwrap_err().contains("loop"));
        let high = post(&body(r#"{"level_db": 99}"#)).unwrap();
        assert_eq!(high["radios"][0]["level_db"].as_f64(), Some(LEVEL_RANGE[1]));
    }
}
