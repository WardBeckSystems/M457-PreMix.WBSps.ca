// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The audio worker of the PRE-MIXERS rack: one thread reads the ten receivers, mixes the four buses and the two
//! master channels, and writes the six transmitters.
//!
//! Why a separate file: the audio thread is one job, apart from the API (application programming interface) and the
//! saved state. Used by: lib.rs (`start`).

use crate::mix::{add_into, level_gain, sensitivity_gain, width};
use crate::{master_id, out_id, rack, MIXERS, RECEIVER_REVISION};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::lead::Lead;
use wbs_rackio::pace::{loud64, Pace, MIXER_REST};
use wbs_rackio::{lock, peaks, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// The sample rate of the rack, hertz. Why: an input at another rate is reported as an error.
const RATE: u32 = 48000;
/// The time constant of the gain ramp, seconds. Why: a turn of a knob must never make a click.
const RAMP_SECONDS: f64 = 0.01;

/// One receiver: its flow id, its reader, and the ring position read to.
pub(crate) struct Receiver {
    pub(crate) source: String,
    pub(crate) reader: Option<Reader>,
    pub(crate) cursor: usize,
}

impl Receiver {
    /// Gives the samples ready to read (at most MAX_BLOCK; a receiver that falls behind skips forward). A lost flow
    /// closes the reader.
    pub(crate) fn available(&mut self) -> usize {
        let Some(reader) = &self.reader else { return 0 };
        let Some(head) = reader.head() else {
            self.reader = None;
            return 0;
        };
        let ring_length = reader.len().max(1);
        let mut available = (head + ring_length - self.cursor) % ring_length;
        if available > MAX_BLOCK {
            self.cursor = (head + ring_length - MAX_BLOCK) % ring_length;
            available = MAX_BLOCK;
        }
        available
    }
    /// Lets all but the newest `sample_count` samples go. Why: what waited in a receiver while it was not the clock is
    /// old audio.
    pub(crate) fn keep(&mut self, sample_count: usize) {
        if let Some((head, ring_length)) = self.reader.as_ref().and_then(|reader| reader.head().map(|head| (head, reader.len().max(1)))) {
            self.cursor = (head + ring_length - sample_count.min(ring_length)) % ring_length;
        }
    }
    /// Reads `sample_count` samples of each channel as f64, and moves the cursor on.
    pub(crate) fn take(&mut self, sample_count: usize) -> Vec<Vec<f64>> {
        let Some(reader) = &self.reader else { return Vec::new() };
        let ring_length = reader.len().max(1);
        let channels = reader.read(self.cursor, sample_count);
        self.cursor = (self.cursor + sample_count) % ring_length;
        channels.into_iter().map(|channel| channel.into_iter().map(f64::from).collect()).collect()
    }
    /// Gives the channel count of the open flow, or None.
    pub(crate) fn channels(&self) -> Option<usize> {
        self.reader.as_ref().map(|reader| reader.channels())
    }
}

/// Gives the receivers that the rack wants: 8 inputs (M457 1-4, M457.2 1-4), then the two EXTERNALs of the master.
fn wanted() -> Vec<String> {
    let rack_state = lock(rack());
    rack_state
        .mixers
        .iter()
        .flat_map(|mixer| mixer.inputs.iter().map(|input| input.flow.clone()))
        .chain(rack_state.master.iter().map(|channel| channel.external_flow.clone()))
        .collect()
}

/// Gives transmitter `slot` (0-3: the buses, 4-5: the master) with `channel_count` channels. It makes the flow again
/// when the width changes.
///
/// Why: a bus is as wide as its widest input, so the width can change at each pass.
fn ensure_out(slot: usize, channel_count: usize) -> Arc<MxlFlow> {
    let mut rack_state = lock(rack());
    if let Some(transmitter) = &rack_state.transmitters[slot] {
        if transmitter.channel_count == channel_count {
            return transmitter.clone();
        }
        wbs_mxl::unregister_flow(&transmitter.flow_id);
        transmitter.close();
    }
    let (id, label) = match slot {
        0..=3 => {
            let (mixer, bus) = (MIXERS[slot / 2], ["a", "b"][slot % 2]);
            // The label tells what it is, not the model: PRE MIX OUT A / B (the second pre-mixer: PRE MIX 2 OUT A / B).
            let number = if slot < 2 { String::new() } else { " 2".into() };
            (out_id(mixer, bus), format!("PRE MIX{number} OUT {}", bus.to_uppercase()))
        }
        _ => {
            let bus = ["a", "b"][slot - 4];
            (master_id(bus), format!("M457A MASTER {}", bus.to_uppercase()))
        }
    };
    let media_engine = engine();
    let transmitter = Arc::new(MxlFlow::new(
        &media_engine.shm_base_dir(),
        &media_engine.domain_id(),
        &id,
        &label,
        RATE,
        channel_count,
        RATE as usize * RING_S,
        256,
        "rack",
    ));
    wbs_mxl::register_flow(transmitter.clone());
    wbs_log::info("premix", &format!("writing {id} ({channel_count} ch)"));
    rack_state.transmitters[slot] = Some(transmitter.clone());
    transmitter
}

/// Gives the samples to mix now (0: wait): a receiver that gives samples in real time is the clock, else the wall clock
/// (wbs_rackio lead.rs).
///
/// Why: the first open receiver was the clock. When it was fed by the pre-mixer's own output, the mixer waited for itself
/// for good (Ward-Beck-Audio-Tap#52).
pub(crate) fn frames(receivers: &mut [Receiver], lead: &mut Lead, now: Instant) -> usize {
    let available: Vec<Option<usize>> =
        receivers.iter_mut().map(|receiver| if receiver.reader.is_some() { Some(receiver.available()) } else { None }).collect();
    let lead_before = lead.at();
    let frame_count = lead.frames(&available, MAX_BLOCK, now);
    if let Some(lead_index) = lead.at().filter(|_| lead.at() != lead_before) {
        receivers[lead_index].keep(frame_count);
    }
    frame_count
}

/// Moves `ramp_gain` toward `target` for `frame_count` samples, one step each sample, and gives the gain of each sample.
pub(crate) fn ramp(ramp_gain: &mut f64, target: f64, step: f64, frame_count: usize) -> Vec<f64> {
    let mut gains = Vec::with_capacity(frame_count);
    let mut gain = *ramp_gain;
    for _ in 0..frame_count {
        gain += (target - gain) * step;
        gains.push(gain);
    }
    *ramp_gain = gain;
    gains
}

/// Gives a block of 64-bit samples as 32-bit samples. Why: the peak meters read 32-bit samples.
pub(crate) fn as_single_precision(block: &[Vec<f64>]) -> Vec<Vec<f32>> {
    block.iter().map(|channel| channel.iter().map(|sample| *sample as f32).collect()).collect()
}

/// The loop of the rack: opens the receivers again after each change (and each second while one is missing), mixes
/// each M457 onto its buses, the buses or EXTERNAL onto the master, and writes the six transmitters.
///
/// Why: one thread for the whole rack keeps the buses and the master on the same samples. A receiver that runs
/// in real time is the clock; with none, the wall clock is the clock (`frames`).
pub(crate) fn worker() {
    let mut revision = u64::MAX;
    let mut receivers: Vec<Receiver> = Vec::new();
    let mut last_try = Instant::now() - Duration::from_secs(10);
    let mut lead = Lead::new(RATE, Instant::now());
    // The pace: 2 milliseconds (5 milliseconds on the wall clock) while sound comes in or goes out, 20 milliseconds
    // once all was silent for 4 seconds (Ward-Beck-Audio-Tap#38). Why: with nothing routed the pre-mixer mixed
    // silence 200 times a second.
    let mut pace = Pace::new(Instant::now(), Duration::from_millis(2), MIXER_REST);
    let step = 1.0 - (-1.0 / (RAMP_SECONDS * RATE as f64)).exp();
    loop {
        let revision_now = RECEIVER_REVISION.load(Ordering::Acquire);
        if revision_now != revision {
            revision = revision_now;
            pace.wake(Instant::now()); // a change by the user runs at the short pace at once
            let wanted_flows = wanted();
            if receivers.len() != wanted_flows.len() {
                receivers = wanted_flows.iter().map(|flow| Receiver { source: flow.clone(), reader: None, cursor: 0 }).collect();
            }
            for (receiver, wanted_flow) in receivers.iter_mut().zip(&wanted_flows) {
                if receiver.source != *wanted_flow {
                    *receiver = Receiver { source: wanted_flow.clone(), reader: None, cursor: 0 };
                }
            }
            last_try = Instant::now() - Duration::from_secs(10);
        }
        if receivers.iter().any(|receiver| !receiver.source.is_empty() && receiver.reader.is_none()) && last_try.elapsed() >= Duration::from_secs(1) {
            last_try = Instant::now();
            let mut problems: [Vec<String>; 3] = Default::default();
            for (receiver_index, receiver) in receivers.iter_mut().enumerate() {
                if receiver.source.is_empty() || receiver.reader.is_some() {
                    continue;
                }
                let name = if receiver_index < 8 {
                    format!("INPUT {}", receiver_index % 4 + 1)
                } else {
                    format!("EXTERNAL {}", ["A", "B"][receiver_index - 8])
                };
                let problem_group = (receiver_index / 4).min(2);
                match Reader::open(&receiver.source) {
                    Some(reader) if (1..=MAX_CHANNELS).contains(&reader.channels()) => {
                        if reader.rate() != RATE {
                            problems[problem_group].push(format!("{name}: {} Hz (the bucket runs at 48 kHz)", reader.rate()));
                        }
                        receiver.cursor = reader.head().unwrap_or(0);
                        let label = reader.label();
                        let mut rack_state = lock(rack());
                        if receiver_index < 8 {
                            rack_state.mixers[receiver_index / 4].inputs[receiver_index % 4].label = label
                        } else {
                            rack_state.master[receiver_index - 8].external_label = label
                        }
                        drop(rack_state);
                        receiver.reader = Some(reader);
                    }
                    Some(reader) => problems[problem_group].push(format!("{name}: {} channels (1 … {MAX_CHANNELS})", reader.channels())),
                    None => problems[problem_group].push(format!("{name}: {} not found", receiver.source)),
                }
            }
            let mut rack_state = lock(rack());
            for mixer_index in 0..2 {
                rack_state.mixers[mixer_index].error = problems[mixer_index].join("; ");
            }
            if !problems[2].is_empty() {
                let master_problems = problems[2].join("; ");
                rack_state.mixers[1].error = if rack_state.mixers[1].error.is_empty() {
                    master_problems
                } else {
                    format!("{}; {master_problems}", rack_state.mixers[1].error)
                };
            }
        }
        let frame_count = frames(&mut receivers, &mut lead, Instant::now());
        if frame_count == 0 {
            if lock(rack()).transmitters.iter().all(Option::is_none) {
                for slot in 0..6 {
                    ensure_out(slot, 1);
                }
            }
            std::thread::sleep(if pace.resting(Instant::now()) { MIXER_REST } else { Duration::from_millis(5) });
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
        let widths: Vec<Option<usize>> = receivers.iter().map(Receiver::channels).collect();
        // The widths of the buses.
        let (bus_widths, master_widths) = {
            let rack_state = lock(rack());
            let bus_widths: Vec<usize> = (0..4)
                .map(|slot| {
                    let (mixer_index, bus_index) = (slot / 2, slot % 2);
                    width(
                        (0..4)
                            .filter(|&input_index| {
                                let input = &rack_state.mixers[mixer_index].inputs[input_index];
                                if bus_index == 0 { input.assigned_to_first_bus } else { input.assigned_to_second_bus }
                            })
                            .filter_map(|input_index| widths[mixer_index * 4 + input_index]),
                    )
                })
                .collect();
            let master_widths: Vec<usize> = (0..2)
                .map(|bus_index| {
                    if rack_state.master[bus_index].plays_external {
                        widths[8 + bus_index].unwrap_or(1)
                    } else {
                        bus_widths[bus_index].max(bus_widths[2 + bus_index])
                    }
                })
                .collect();
            (bus_widths, master_widths)
        };
        let slot_width = |slot: usize| if slot < 4 { bus_widths[slot] } else { master_widths[slot - 4] };
        let transmitters: Vec<Arc<MxlFlow>> = (0..6).map(|slot| ensure_out(slot, slot_width(slot))).collect();
        let mut buses: Vec<Vec<Vec<f64>>> = (0..6).map(|slot| vec![vec![0.0; frame_count]; slot_width(slot)]).collect();
        {
            let mut rack_state = lock(rack());
            for mixer_index in 0..2 {
                rack_state.mixers[mixer_index].channels = bus_widths[mixer_index * 2].max(bus_widths[mixer_index * 2 + 1]);
                for input_index in 0..4 {
                    let block = &blocks[mixer_index * 4 + input_index];
                    let input = &mut rack_state.mixers[mixer_index].inputs[input_index];
                    if block.is_empty() {
                        input.peak.clear();
                        continue;
                    }
                    let sensitivity = sensitivity_gain(input.sensitivity_decibels);
                    let trimmed: Vec<Vec<f32>> =
                        block.iter().map(|channel| channel.iter().map(|sample| (sample * sensitivity) as f32).collect()).collect();
                    peaks(&trimmed, &mut input.peak);
                    let targets = input.target();
                    for bus_index in 0..2 {
                        let gains = ramp(&mut input.ramp_gains[bus_index], targets[bus_index], step, frame_count);
                        if targets[bus_index] > 0.0 || input.ramp_gains[bus_index] > 1e-6 {
                            add_into(&mut buses[mixer_index * 2 + bus_index], block, &gains);
                        }
                    }
                }
            }
            for bus_index in 0..2 {
                let source: Vec<Vec<f64>> = if rack_state.master[bus_index].plays_external {
                    blocks[8 + bus_index].clone()
                } else {
                    let mut summed = vec![vec![0.0; frame_count]; master_widths[bus_index]];
                    let ones = vec![1.0; frame_count];
                    add_into(&mut summed, &buses[bus_index], &ones);
                    add_into(&mut summed, &buses[2 + bus_index], &ones);
                    summed
                };
                let channel = &mut rack_state.master[bus_index];
                let target = level_gain(channel.level_decibels);
                let gains = ramp(&mut channel.ramp_gain, target, step, frame_count);
                add_into(&mut buses[4 + bus_index], &source, &gains);
            }
            for slot in 0..4 {
                peaks(&as_single_precision(&buses[slot]), &mut rack_state.mixers[slot / 2].peak[slot % 2]);
            }
            for bus_index in 0..2 {
                peaks(&as_single_precision(&buses[4 + bus_index]), &mut rack_state.master[bus_index].peak);
            }
        }
        for (transmitter, bus) in transmitters.iter().zip(&buses) {
            wbs_mxl::write_planar(transmitter, bus);
        }
        // On the wall clock (no receiver runs) a pass each 5 milliseconds is enough.
        // Sound in or out keeps the short pace; at rest one pass each 20 milliseconds.
        let wait = pace.after(blocks.iter().any(|block| loud64(block)) || buses.iter().any(|bus| loud64(bus)), Instant::now());
        std::thread::sleep(if wait == MIXER_REST || lead.at().is_some() { wait } else { Duration::from_millis(5) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first input is fed by the output of the pre-mixer itself: the output runs on, in real time, with and
    /// without another input (Ward-Beck-Audio-Tap#52).
    #[test]
    fn an_input_fed_by_its_own_output_does_not_stop_the_mixer() {
        let folder = std::env::temp_dir().join(format!("wbs-premix-loop-{}", std::process::id()));
        let flow = |id: &str| {
            let test_flow = Arc::new(MxlFlow::new(&folder.to_string_lossy(), "dom", id, id, 48000, 1, 480_000, 256, "rack"));
            test_flow.set_clock_locked(false);
            test_flow.birth();
            test_flow
        };
        let (output, source) = (flow("out"), flow("src"));
        let mut receivers: Vec<Receiver> = [&output, &source]
            .iter()
            .map(|test_flow| Receiver { source: test_flow.flow_id.clone(), reader: Some(Reader::Own((*test_flow).clone())), cursor: 0 })
            .collect();
        let start = Instant::now();
        let mut lead = Lead::new(48000, start);
        let mut all = 0;
        // 5 seconds in steps of 5 milliseconds; the other input comes after the first second.
        for step_number in 1..=1000u64 {
            if step_number > 200 {
                wbs_mxl::write_planar(&source, &[vec![0.5; 240]]);
            }
            let frame_count = frames(&mut receivers, &mut lead, start + Duration::from_millis(5 * step_number));
            for receiver in receivers.iter_mut() {
                let available = receiver.available().min(frame_count);
                receiver.cursor = (receiver.cursor + available) % 480_000;
            }
            if frame_count > 0 {
                wbs_mxl::write_planar(&output, &[vec![0.0; frame_count]]);
            }
            all += frame_count;
        }
        let _ = std::fs::remove_dir_all(&folder);
        assert!(all.abs_diff(5 * 48000) < 12_000, "{all} frames in 5 s");
    }

    /// With no receiver, no part of a sample is lost at a pass. Why: the six outputs slipped behind the media clock, so
    /// that they had a gap again and again (Ward-Beck-Audio-Tap#52).
    #[test]
    fn without_an_input_no_part_of_a_sample_is_lost() {
        let start = Instant::now();
        let mut lead = Lead::new(RATE, start);
        let pass = Duration::from_micros(5063);
        let all: usize = (1..=10_000).map(|pass_number| frames(&mut [], &mut lead, start + pass * pass_number)).sum();
        let wanted_frames = (pass.as_secs_f64() * 10_000.0 * RATE as f64) as usize;
        assert!(all.abs_diff(wanted_frames) <= 1, "{all} of {wanted_frames}");
    }
}
