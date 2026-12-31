// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The audio worker of one M450 RADIO MIXER: it reads INPUT A and INPUT B, takes the picked one, and writes M1, M2 and
//! PHONE.
//!
//! Why a separate file: radio.rs holds the state and the API (application programming interface); this file is the loop.
//! The opener thread (wbs_rackio opener.rs, `RadioClerk`) opens and closes the inputs and makes the outputs, and each
//! buffer stays from pass to pass, so that a pass opens no file and allocates nothing
//! (WardBeckSystems/WBSps.ca-Site-building-tools#64; allocation_tests.rs is the proof).

use crate::mix::{add_into, level_gain, width};
use crate::radio::{output_id, output_label, radio, Radio};
use crate::receivers::{close_transmitter, frames, joined, new_transmitter, ramp, settle, Receivers};
use crate::{RAMP_SECONDS_SETTING, RATE_HERTZ};
use std::time::{Duration, Instant};
use wbs_rackio::block_loop::BlockWorker;
use wbs_rackio::lead::Lead;
use wbs_rackio::opener::{Clerk, Opener, Tried};
use wbs_rackio::{hold_peak, lock, peaks, peaks_of_double_samples, real_time, Buffers, MAXIMUM_BLOCK, MAXIMUM_CHANNELS};

/// The clerk of one M450: what is wrong with each of its two inputs.
pub(crate) struct RadioClerk {
    instance: usize,
    problems: [String; 2],
}

impl RadioClerk {
    /// Makes the clerk of M450 `instance` (counted from 0).
    pub(crate) fn new(instance: usize) -> RadioClerk {
        RadioClerk { instance, problems: Default::default() }
    }
}

impl Clerk for RadioClerk {
    /// Notes the labels of the flows that were opened and what is wrong with the others, and makes the outputs that are
    /// due.
    fn settle(&mut self, tried: &mut [Tried]) {
        for entry in tried.iter_mut().filter(|entry| entry.is_new) {
            let (label, problem) = settle(entry, ["INPUT A", "INPUT B"][entry.place]);
            self.problems[entry.place] = problem;
            let mut state = lock(radio(self.instance));
            let state = &mut *state;
            let (flow, label_now) = [(&state.first_input_flow, &mut state.first_input_label), (&state.second_input_flow, &mut state.second_input_label)].into_iter().nth(entry.place).expect("one of the two inputs");
            if let Some(label) = label.filter(|_| *flow == entry.source) {
                *label_now = label;
            }
        }
        {
            let mut state = lock(radio(self.instance));
            for (problem, flow) in self.problems.iter_mut().zip([&state.first_input_flow, &state.second_input_flow]) {
                if flow.is_empty() {
                    problem.clear();
                }
            }
            state.error = joined(&self.problems);
        }
        make_outputs(self.instance);
    }
}

/// Makes (again) the three outputs of M450 `instance` that have another width than the worker wants. No flow is made or
/// closed under the lock of the state: the worker writes the outputs under it.
fn make_outputs(instance: usize) {
    for slot in 0..3 {
        let (channel_count, before) = {
            let mut state = lock(radio(instance));
            let wanted = state.wanted_width;
            if state.transmitters[slot].as_ref().is_some_and(|transmitter| transmitter.channel_count == wanted) {
                continue;
            }
            (wanted, state.transmitters[slot].take())
        };
        if let Some(transmitter) = before {
            close_transmitter(transmitter);
        }
        let id = output_id(instance, slot);
        let transmitter = new_transmitter(&id, &output_label(instance, slot), channel_count);
        wbs_log::information("radiomix", &format!("writing {id} ({channel_count} ch)"));
        lock(radio(instance)).transmitters[slot] = Some(transmitter);
    }
}

/// The big knob and the three switches: the ramps and the buffers of the mix.
struct Knob {
    /// The part of the way that a gain ramp goes in each sample.
    step: f64,
    /// The gains now of M1, M2 and PHONE, on the ramp.
    ramp_gains: [f64; 3],
    /// The gain of each sample.
    gains: Vec<f64>,
    /// The blocks of M1, M2 and PHONE.
    mixed: [Buffers<f64>; 3],
}

impl Knob {
    /// Puts the picked input `block` on M1, M2 and PHONE, `channels` channels wide, along their ramps.
    fn mix(&mut self, state: &Radio, block: &[Vec<f32>], frame_count: usize, channels: usize) {
        let level = level_gain(state.level_decibels);
        // PHONE hears the picked input before the knob.
        let ways = [(state.feeds_first_output, level), (state.feeds_second_output, level), (state.phone, 1.0)];
        for ((output, ramp_gain), (is_on, gain)) in self.mixed.iter_mut().zip(&mut self.ramp_gains).zip(ways) {
            let output = output.silent(channels, frame_count);
            if block.is_empty() {
                continue;
            }
            ramp(&mut self.gains, ramp_gain, if is_on { gain } else { 0.0 }, self.step, frame_count);
            if is_on || *ramp_gain > 1e-6 {
                add_into(output, block, &self.gains);
            }
        }
    }
}

/// What the thread of one M450 keeps from one pass to the next.
pub(crate) struct RadioWorker {
    /// The time now. A test gives its own.
    now: fn() -> Instant,
    instance: usize,
    revision: u64,
    receivers: Receivers,
    lead: Lead,
    knob: Knob,
}

impl RadioWorker {
    /// Makes the worker of M450 `instance` (counted from 0) with no input open yet, and its three outputs.
    pub(crate) fn new(instance: usize, now: fn() -> Instant, opener: Opener) -> RadioWorker {
        make_outputs(instance);
        let knob = Knob {
            step: 1.0 - (-1.0 / (RAMP_SECONDS_SETTING * RATE_HERTZ as f64)).exp(),
            ramp_gains: [0.0; 3],
            gains: Vec::with_capacity(MAXIMUM_BLOCK),
            mixed: std::array::from_fn(|_| Buffers::new(MAXIMUM_CHANNELS)),
        };
        RadioWorker { now, instance, revision: 0, receivers: Receivers::new(2, opener), lead: Lead::new(RATE_HERTZ, now()), knob }
    }

    /// Says how wide the outputs must be (as the picked input), and asks the opener thread for them when they are not.
    fn want_width(&mut self) {
        let mut state = lock(radio(self.instance));
        let wanted = width(self.receivers.each[usize::from(state.picks_second_input)].channels().into_iter());
        state.wanted_width = wanted;
        if state.transmitters.iter().any(|transmitter| transmitter.as_ref().is_none_or(|flow| flow.channel_count != wanted)) {
            self.receivers.opener.ask();
        }
    }
}

/// Holds the peaks of the picked input: none with no flow, falling ones while the flow opens.
fn meter_input(held: &mut Vec<f32>, block: Option<&[Vec<f32>]>, frame_count: usize) {
    match block {
        None => held.clear(),
        Some([]) => held.iter_mut().for_each(|held_peak| hold_peak(held_peak, std::iter::empty(), frame_count, RATE_HERTZ)),
        Some(block) => peaks(block, held),
    }
}

/// Meters the three outputs and writes them.
fn write_outputs(state: &mut Radio, knob: &Knob) {
    let held = [&mut state.peak_first_output, &mut state.peak_second_output, &mut state.peak_phone];
    for ((transmitter, output), held) in state.transmitters.iter().zip(&knob.mixed).zip(held) {
        if let Some(transmitter) = transmitter {
            let output = output.first(transmitter.channel_count);
            peaks_of_double_samples(output, held);
            wbs_mxl::write_planar(transmitter, output);
        }
    }
}

impl BlockWorker for RadioWorker {
    /// Follows the flows that the inputs have now, gives those that were made again back, and takes what was opened.
    fn rewire(&mut self) {
        let now = (self.now)();
        {
            let state = lock(radio(self.instance));
            if state.revision != self.revision {
                self.revision = state.revision;
                self.receivers.follow([&state.first_input_flow, &state.second_input_flow].into_iter(), now);
            }
        }
        self.receivers.meet(now);
        self.want_width();
    }

    /// Mixes the block that is due, sets the meters and writes the outputs under one lock: the opener thread takes an
    /// output out under it before it closes the flow. The inputs are read before it: a read waits while the Tap sleeps.
    /// Gives the time to wait before the next pass.
    fn mix_block(&mut self) -> Duration {
        let frame_count = frames(&mut self.receivers.each, &mut self.lead, (self.now)());
        if frame_count == 0 {
            return Duration::from_millis(5);
        }
        let mut each = self.receivers.each.iter_mut();
        let blocks: [Option<&[Vec<f32>]>; 2] = std::array::from_fn(|_| each.next().and_then(|receiver| receiver.take(frame_count)));
        let mut state = lock(radio(self.instance));
        let block = blocks[usize::from(state.picks_second_input)];
        meter_input(&mut state.peak_input, block, frame_count);
        // Until the opener thread has made the outputs again at their new width, they go on at the old one.
        let channels = state.transmitters.iter().flatten().map(|flow| flow.channel_count).max().unwrap_or(state.wanted_width);
        self.knob.mix(&state, block.unwrap_or_default(), frame_count, channels);
        write_outputs(&mut state, &self.knob);
        Duration::from_millis(2)
    }
}

/// The loop of M450 `instance` (counted from 0), at ordinary priority. It is an audio thread all the same: wbs_mxl leaves
/// its file work to another thread.
pub(crate) fn radio_loop(instance: usize) {
    let opener = Opener::start(&format!("radio-open-{}", instance + 1), 2, RadioClerk::new(instance));
    let mut worker = RadioWorker::new(instance, Instant::now, opener);
    real_time::declare_audio_thread();
    loop {
        let wait = worker.pass();
        std::thread::sleep(wait);
    }
}

/// The recorded blocks of a run, and what comes later.
#[cfg(test)]
#[path = "radio_tests.rs"]
mod radio_tests;
