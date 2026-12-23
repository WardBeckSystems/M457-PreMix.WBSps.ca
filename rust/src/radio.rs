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
//! GET /api/radiomix gives the state and the peaks. POST /api/radiomix: `{input: "a"|"b", level_db, m1, m2, phone, flow_a, flow_b}`.
//! One thread (`radio_loop`) reads the two flows and writes the three outputs. The state is kept in radiomix.json next to the Tap's log.

use crate::mix::{add_into, level_gain, width};
use crate::worker::{as_single_precision, frames, ramp, Receiver};
use crate::{LEVEL_RANGE, RATE_HERTZ, RAMP_SECONDS_SETTING};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::lead::Lead;
use wbs_rackio::{lock, peaks, Reader, MAX_CHANNELS, RING_S};

/// The ids of the three output flows. Why: the face, the worker and the devices list must use the same ids.
pub const OUTPUT_IDS: [&str; 3] = ["wbs-radiomix-m1", "wbs-radiomix-m2", "wbs-radiomix-phone"];
/// The labels of the three outputs, as the flow lists show them.
const OUTPUT_LABELS: [&str; 3] = ["M450 RADIO MIXER M1", "M450 RADIO MIXER M2", "M450 RADIO MIXER PHONE"];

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
}

pub(crate) fn radio() -> &'static Mutex<Radio> {
    static RADIO: OnceLock<Mutex<Radio>> = OnceLock::new();
    RADIO.get_or_init(|| {
        Mutex::new(Radio {
            first_input_flow: String::new(), second_input_flow: String::new(), first_input_label: String::new(), second_input_label: String::new(), picks_second_input: false, level_decibels: 0.0,
            feeds_first_output: true, feeds_second_output: false, phone: false, peak_input: Vec::new(), peak_first_output: Vec::new(), peak_second_output: Vec::new(), peak_phone: Vec::new(),
            error: String::new(), revision: 1, transmitters: Default::default(),
        })
    })
}

fn dbfs(peaks_now: &[f32]) -> Vec<f64> {
    peaks_now.iter().map(|peak| if *peak > 1e-6 { (20.0 * peak.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the state for GET /api/radiomix.
pub fn status() -> Value {
    let state = lock(radio());
    json!({
        "id": "M450", "input": if state.picks_second_input { "b" } else { "a" }, "level_db": state.level_decibels, "level_range": LEVEL_RANGE,
        "m1": state.feeds_first_output, "m2": state.feeds_second_output, "phone": state.phone,
        "flow_a": state.first_input_flow, "flow_b": state.second_input_flow, "label_a": state.first_input_label, "label_b": state.second_input_label,
        "outputs": {"m1": OUTPUT_IDS[0], "m2": OUTPUT_IDS[1], "phone": OUTPUT_IDS[2]},
        "dbfs": {"input": dbfs(&state.peak_input), "m1": dbfs(&state.peak_first_output), "m2": dbfs(&state.peak_second_output), "phone": dbfs(&state.peak_phone)},
        "error": state.error,
    })
}

/// Applies POST /api/radiomix and gives the new state. A wrong field refuses the whole POST.
pub fn post(body: &Map<String, Value>) -> Result<Value, String> {
    {
        let mut state = lock(radio());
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
                if OUTPUT_IDS.contains(&flow) {
                    return Err(format!("{key}: an output of the M450 itself (a loop)"));
                }
                *slot = flow.to_string();
            }
        }
        if next.first_input_flow != state.first_input_flow || next.second_input_flow != state.second_input_flow {
            next.revision += 1;
        }
        *state = next;
    }
    save();
    Ok(status())
}

fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("radiomix.json")
}

/// Writes the state to radiomix.json. Why: the console must come back as it was.
fn save() {
    let state = lock(radio());
    let saved = json!({"input": if state.picks_second_input { "b" } else { "a" }, "level_db": state.level_decibels, "m1": state.feeds_first_output, "m2": state.feeds_second_output, "phone": state.phone, "flow_a": state.first_input_flow, "flow_b": state.second_input_flow});
    drop(state);
    let path = file();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(write_error) = std::fs::write(&path, serde_json::to_string_pretty(&saved).unwrap_or_default()) {
        wbs_log::warn("radiomix", &format!("could not save {}: {write_error}", path.display()));
    }
}

/// Reads radiomix.json into the state. Why: `start` brings the console back.
fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(saved) = serde_json::from_str::<Value>(&text) else { return };
    if let Some(object) = saved.as_object() {
        let _ = post_without_saving(object);
    }
}

fn post_without_saving(body: &Map<String, Value>) -> Result<(), String> {
    let mut state = lock(radio());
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
    Ok(())
}

/// Gives the devices of the M450 for GET /api/plugins.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let state = lock(radio());
    vec![wbs_plugin::Device {
        id: "M450".into(),
        label: "M450 RADIO MIXER".into(),
        kind: "radio-mixer".into(),
        on: state.transmitters.iter().any(Option::is_some),
        writes: OUTPUT_IDS.iter().map(|id| id.to_string()).collect(),
        reads: [&state.first_input_flow, &state.second_input_flow].into_iter().filter(|flow| !flow.is_empty()).cloned().collect(),
        endpoints: vec!["/api/radiomix".into()],
        extra: json!({"input": if state.picks_second_input { "b" } else { "a" }, "error": state.error}),
    }]
}

/// Gives output `slot` with `channel_count` channels, made again when the width changes.
fn ensure_out(slot: usize, channel_count: usize) -> Arc<MxlFlow> {
    let mut state = lock(radio());
    if let Some(transmitter) = &state.transmitters[slot] {
        if transmitter.channel_count == channel_count {
            return transmitter.clone();
        }
        wbs_mxl::unregister_flow(&transmitter.flow_id);
        transmitter.close();
    }
    let media_engine = engine();
    let transmitter = Arc::new(MxlFlow::new(
        &media_engine.shm_base_dir(), &media_engine.domain_id(), OUTPUT_IDS[slot], OUTPUT_LABELS[slot], RATE_HERTZ, channel_count, RATE_HERTZ as usize * RING_S, 256, "rack",
    ));
    wbs_mxl::register_flow(transmitter.clone());
    wbs_log::info("radiomix", &format!("writing {} ({channel_count} ch)", OUTPUT_IDS[slot]));
    state.transmitters[slot] = Some(transmitter.clone());
    transmitter
}

/// Restores the state and starts the thread. Why: lib.rs `start` calls it once.
pub(crate) fn start() {
    restore();
    std::thread::Builder::new().name("radiomix".into()).spawn(radio_loop).ok();
}

/// The loop: reads INPUT A and INPUT B, takes the picked one, and writes M1, M2 and PHONE.
fn radio_loop() {
    let mut receivers: [Receiver; 2] = [Receiver { source: String::new(), reader: None, cursor: 0 }, Receiver { source: String::new(), reader: None, cursor: 0 }];
    let mut revision = 0u64;
    let mut last_try = Instant::now() - Duration::from_secs(10);
    let mut lead = Lead::new(RATE_HERTZ, Instant::now());
    let step = 1.0 - (-1.0 / (RAMP_SECONDS_SETTING * RATE_HERTZ as f64)).exp();
    let mut ramp_gains = [0.0f64; 3];
    loop {
        let (wanted, revision_now) = {
            let state = lock(radio());
            ([state.first_input_flow.clone(), state.second_input_flow.clone()], state.revision)
        };
        if revision_now != revision {
            revision = revision_now;
            for (receiver, flow) in receivers.iter_mut().zip(&wanted) {
                if receiver.source != *flow {
                    *receiver = Receiver { source: flow.clone(), reader: None, cursor: 0 };
                }
            }
            last_try = Instant::now() - Duration::from_secs(10);
        }
        if receivers.iter().any(|receiver| !receiver.source.is_empty() && receiver.reader.is_none()) && last_try.elapsed() >= Duration::from_secs(1) {
            last_try = Instant::now();
            let mut problems: Vec<String> = Vec::new();
            for (index, receiver) in receivers.iter_mut().enumerate() {
                if receiver.source.is_empty() || receiver.reader.is_some() {
                    continue;
                }
                let name = ["INPUT A", "INPUT B"][index];
                match Reader::open(&receiver.source) {
                    Some(reader) if (1..=MAX_CHANNELS).contains(&reader.channels()) => {
                        if reader.rate() != RATE_HERTZ {
                            problems.push(format!("{name}: {} Hz (the bucket runs at 48 kHz)", reader.rate()));
                        }
                        receiver.cursor = reader.head().unwrap_or(0);
                        let label = reader.label();
                        let mut state = lock(radio());
                        if index == 0 { state.first_input_label = label } else { state.second_input_label = label }
                        drop(state);
                        receiver.reader = Some(reader);
                    }
                    Some(reader) => problems.push(format!("{name}: {} channels (1 ... {MAX_CHANNELS})", reader.channels())),
                    None => problems.push(format!("{name}: {} not found", receiver.source)),
                }
            }
            lock(radio()).error = problems.join("; ");
        }
        let frame_count = frames(&mut receivers, &mut lead, Instant::now());
        if frame_count == 0 {
            if lock(radio()).transmitters.iter().all(Option::is_none) {
                for slot in 0..3 {
                    ensure_out(slot, 1);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        let blocks: Vec<Vec<Vec<f64>>> = receivers
            .iter_mut()
            .map(|receiver| {
                if receiver.reader.is_none() {
                    return Vec::new();
                }
                let available = receiver.available().min(frame_count);
                let mut block = receiver.take(available);
                for channel in &mut block {
                    channel.resize(frame_count, 0.0);
                }
                block
            })
            .collect();
        let (picks_second_input, level, feeds_first_output, feeds_second_output, phone) = {
            let state = lock(radio());
            (state.picks_second_input, state.level_decibels, state.feeds_first_output, state.feeds_second_output, state.phone)
        };
        let picked = &blocks[usize::from(picks_second_input)];
        let channels = width(std::iter::once(picked.len()));
        let level_target = level_gain(level);
        let transmitters: Vec<Arc<MxlFlow>> = (0..3).map(|slot| ensure_out(slot, channels)).collect();
        let mut outputs: Vec<Vec<Vec<f64>>> = (0..3).map(|_| vec![vec![0.0; frame_count]; channels]).collect();
        if !picked.is_empty() {
            for (slot, on) in [(0, feeds_first_output), (1, feeds_second_output)] {
                let gains = ramp(&mut ramp_gains[slot], if on { level_target } else { 0.0 }, step, frame_count);
                if on || ramp_gains[slot] > 1e-6 {
                    add_into(&mut outputs[slot], picked, &gains);
                }
            }
            // PHONE hears the picked input before the knob
            let gains = ramp(&mut ramp_gains[2], if phone { 1.0 } else { 0.0 }, step, frame_count);
            if phone || ramp_gains[2] > 1e-6 {
                add_into(&mut outputs[2], picked, &gains);
            }
        }
        {
            let mut state = lock(radio());
            peaks(&as_single_precision(picked), &mut state.peak_input);
            peaks(&as_single_precision(&outputs[0]), &mut state.peak_first_output);
            peaks(&as_single_precision(&outputs[1]), &mut state.peak_second_output);
            peaks(&as_single_precision(&outputs[2]), &mut state.peak_phone);
        }
        for (transmitter, output) in transmitters.iter().zip(&outputs) {
            wbs_mxl::write_planar(transmitter, output);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_changes_the_switches_and_refuses_a_wrong_field() {
        let body = |text: &str| serde_json::from_str::<Map<String, Value>>(text).unwrap();
        let reply = post(&body(r#"{"input": "b", "level_db": -6, "m1": false, "m2": true, "phone": true}"#)).unwrap();
        assert_eq!((reply["input"].as_str(), reply["m1"].as_bool(), reply["m2"].as_bool(), reply["phone"].as_bool()), (Some("b"), Some(false), Some(true), Some(true)));
        assert_eq!(reply["level_db"].as_f64(), Some(-6.0));
        assert!(post(&body(r#"{"input": "c"}"#)).is_err());
        assert!(post(&body(r#"{"flow_a": "wbs-radiomix-m1"}"#)).unwrap_err().contains("loop"));
        let high = post(&body(r#"{"level_db": 99}"#)).unwrap();
        assert_eq!(high["level_db"].as_f64(), Some(LEVEL_RANGE[1]));
    }
}
