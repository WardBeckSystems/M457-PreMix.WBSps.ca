// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The audio worker of the PRE-MIXERS rack: one thread reads the ten receivers, mixes the four buses and the two
//! master channels, and writes the six transmitters.
//!
//! Why a separate file: the audio thread is one job, apart from the API (application programming interface) and the
//! saved state. Used by: lib.rs (`start`). The opener thread (wbs_rackio opener.rs, clerk.rs) opens and closes the
//! receivers and makes the transmitters, and each buffer stays from pass to pass, so that a pass opens no file and
//! allocates nothing (WardBeckSystems/WBSps.ca-Site-building-tools#64; allocation_tests.rs is the proof).

use crate::clerk::{make_transmitters, RackClerk};
use crate::mix::{add_into, level_gain, sensitivity_gain, width};
use crate::receivers::{frames, ramp, Receiver, Receivers, MOST_RECEIVERS};
use crate::{rack, Rack, RAMP_SECONDS_SETTING, RATE_HERTZ, RECEIVER_REVISION};
use std::time::{Duration, Instant};
use wbs_rackio::block_loop::{self, BlockWorker, Seen};
use wbs_rackio::lead::Lead;
use wbs_rackio::opener::Opener;
use wbs_rackio::pace::{loud, loud64, Pace, MIXER_REST};
use wbs_rackio::{hold_peak, lock, peaks_of_double_samples, real_time, Buffers, MAXIMUM_BLOCK, MAXIMUM_CHANNELS};

/// The samples of a block: of each receiver, its channels (None: no flow; no channels: the flow opens now).
type Blocks<'block> = [Option<&'block [Vec<f32>]>; MOST_RECEIVERS];

/// The channels of the six outputs, silent before the mix.
type Buses<'block> = [&'block mut [Vec<f64>]; 6];

/// What the worker thread keeps from one pass to the next.
///
/// Why: `pass` (wbs_rackio `BlockWorker`) does one block and comes back, so a test can drive the mix one pass at a time.
struct Worker {
    /// The time now. A test gives its own.
    now: fn() -> Instant,
    seen_revision: Seen,
    /// The 8 inputs (M457 1-4, M457.2 1-4), then the two EXTERNALs of the master.
    receivers: Receivers,
    lead: Lead,
    /// The pace: 2 milliseconds (5 milliseconds on the wall clock) while sound comes in or goes out, 20 milliseconds
    /// once all was silent for 4 seconds (Ward-Beck-Audio-Tap#38). Why: with nothing routed the pre-mixer mixed
    /// silence 200 times a second.
    pace: Pace,
    /// The part of the way that a gain ramp goes in each sample.
    step: f64,
    /// The block of each transmitter.
    mixed: [Buffers<f64>; 6],
    scratch: Scratch,
}

/// The buffers inside one mix.
struct Scratch {
    /// The gain of each sample.
    gains: Vec<f64>,
    /// The sum of the two buses that a master channel takes.
    summed: Buffers<f64>,
}

impl Worker {
    /// Makes the worker with no receiver open yet, and the six transmitters.
    fn new(now: fn() -> Instant, opener: Opener) -> Worker {
        make_transmitters();
        Worker {
            now,
            seen_revision: Seen::new(),
            receivers: Receivers::new(MOST_RECEIVERS, opener),
            lead: Lead::new(RATE_HERTZ, now()),
            pace: Pace::new(now(), Duration::from_millis(2), MIXER_REST),
            step: 1.0 - (-1.0 / (RAMP_SECONDS_SETTING * RATE_HERTZ as f64)).exp(),
            mixed: std::array::from_fn(|_| Buffers::new(MAXIMUM_CHANNELS)),
            scratch: Scratch { gains: Vec::with_capacity(MAXIMUM_BLOCK), summed: Buffers::new(MAXIMUM_CHANNELS) },
        }
    }

    /// After a change by the user (a new revision): asks for the flows that the receivers have now.
    fn follow_settings(&mut self) {
        if !self.seen_revision.changed(&RECEIVER_REVISION) {
            return;
        }
        let now = (self.now)();
        self.pace.wake(now); // a change by the user runs at the short pace at once
        let rack_state = lock(rack());
        let inputs = rack_state.mixers.iter().flat_map(|mixer| mixer.inputs.iter().map(|input| &input.flow));
        self.receivers.follow(inputs.chain(rack_state.master.iter().map(|channel| &channel.external_flow)), now);
    }

    /// Says which width each transmitter must have, and asks the opener thread for those that have another one.
    fn want_widths(&mut self) {
        let widths: [Option<usize>; MOST_RECEIVERS] = std::array::from_fn(|place| self.receivers.each[place].channels());
        let mut rack_state = lock(rack());
        let wanted = output_widths(&rack_state, &widths);
        rack_state.wanted_widths = wanted;
        set_mixer_widths(&mut rack_state, &wanted);
        if rack_state.transmitters.iter().zip(wanted).any(|(transmitter, width)| transmitter.as_ref().is_none_or(|flow| flow.channel_count != width)) {
            self.receivers.opener.ask();
        }
    }

    /// Reads one block of each receiver, mixes them onto the four buses and the two master channels, sets the meters and
    /// writes the six transmitters, all under one lock. Gives true when a receiver or a transmitter carries sound.
    ///
    /// Why the transmitters too: the opener thread takes a flow out under the lock before it closes the flow (clerk.rs).
    fn mix(&mut self, frame_count: usize) -> bool {
        let Worker { receivers, mixed, scratch, step, .. } = self;
        let mut each = receivers.each.iter_mut();
        let blocks: Blocks = std::array::from_fn(|_| each.next().and_then(|receiver: &mut Receiver| receiver.take(frame_count)));
        let mut rack_state = lock(rack());
        // Until the opener thread has made a transmitter again at its new width, it goes on at the old one.
        let widths: [usize; 6] = std::array::from_fn(|slot| rack_state.transmitters[slot].as_ref().map_or(rack_state.wanted_widths[slot], |flow| flow.channel_count));
        let mut buffers = mixed.iter_mut().zip(widths);
        let mut buses: Buses = std::array::from_fn(|_| buffers.next().map_or(&mut [][..], |(buffer, width)| buffer.silent(width, frame_count)));
        for mixer_index in 0..2 {
            mix_inputs(&mut rack_state, mixer_index, &blocks, &mut buses, (*step, frame_count), scratch);
        }
        for bus_index in 0..2 {
            mix_master(&mut rack_state, bus_index, &blocks, &mut buses, (*step, frame_count), scratch);
        }
        set_bus_meters(&mut rack_state, &buses);
        for (transmitter, bus) in rack_state.transmitters.iter().zip(&buses) {
            if let Some(transmitter) = transmitter {
                wbs_mxl::write_planar(transmitter, bus);
            }
        }
        blocks.iter().flatten().any(|block| loud(block)) || buses.iter().any(|bus| loud64(bus))
    }
}

impl BlockWorker for Worker {
    /// Follows the settings, gives the flows that were made again back, and takes what was opened.
    fn rewire(&mut self) {
        self.follow_settings();
        self.receivers.meet((self.now)());
        self.want_widths();
    }

    /// Mixes the block that is due and writes the six transmitters. Gives the time to wait before the next pass.
    fn mix_block(&mut self) -> Duration {
        let frame_count = frames(&mut self.receivers.each, &mut self.lead, (self.now)());
        if frame_count == 0 {
            return block_loop::wait_without_a_block(&self.pace);
        }
        let heard = self.mix(frame_count);
        // On the wall clock (no receiver runs) a pass each 5 milliseconds is enough.
        // Sound in or out keeps the short pace; at rest one pass each 20 milliseconds.
        let wait = self.pace.after(heard, (self.now)());
        if wait == MIXER_REST || self.lead.at().is_some() { wait } else { Duration::from_millis(5) }
    }
}

/// Gives the widths of the four buses (the widest input assigned to each) and of the two master channels. `widths` are
/// the channel counts of the open receivers.
fn output_widths(rack_state: &Rack, widths: &[Option<usize>; MOST_RECEIVERS]) -> [usize; 6] {
    let mut wanted = [1; 6];
    for (slot, bus_width) in wanted.iter_mut().enumerate().take(4) {
        let inputs = rack_state.mixers[slot / 2].inputs.iter().zip(&widths[slot / 2 * 4..]);
        let assigned = inputs.filter(|(input, _)| if slot % 2 == 0 { input.assigned_to_first_bus } else { input.assigned_to_second_bus });
        *bus_width = width(assigned.filter_map(|(_, channels)| *channels));
    }
    for (bus_index, channel) in rack_state.master.iter().enumerate() {
        wanted[4 + bus_index] = if channel.plays_external { widths[8 + bus_index].unwrap_or(1) } else { wanted[bus_index].max(wanted[2 + bus_index]) };
    }
    wanted
}

/// Sets the width of each M457: that of its wider bus.
fn set_mixer_widths(rack_state: &mut Rack, widths: &[usize; 6]) {
    for (mixer_index, mixer) in rack_state.mixers.iter_mut().enumerate() {
        mixer.channels = widths[mixer_index * 2].max(widths[mixer_index * 2 + 1]);
    }
}

/// Meters each input of one M457 after its SENSITIVITY, and adds it onto the two buses of the M457 along its ramps. A
/// flow that opens now is silent, and its meter falls. `pace` is the step of the ramps and the frame count.
fn mix_inputs(rack_state: &mut Rack, mixer_index: usize, blocks: &Blocks, buses: &mut Buses, pace: (f64, usize), scratch: &mut Scratch) {
    let (step, frame_count) = pace;
    for (input_index, input) in rack_state.mixers[mixer_index].inputs.iter_mut().enumerate() {
        let Some(block) = blocks[mixer_index * 4 + input_index] else {
            input.peak.clear();
            continue;
        };
        if block.is_empty() {
            input.peak.iter_mut().for_each(|held_peak| hold_peak(held_peak, std::iter::empty(), frame_count, RATE_HERTZ));
            continue;
        }
        let sensitivity = sensitivity_gain(input.sensitivity_decibels);
        input.peak.resize(block.len(), 0.0);
        for (held_peak, channel) in input.peak.iter_mut().zip(block) {
            hold_peak(held_peak, channel.iter().map(|sample| (f64::from(*sample) * sensitivity) as f32), frame_count, RATE_HERTZ);
        }
        let targets = input.target();
        for bus_index in 0..2 {
            ramp(&mut scratch.gains, &mut input.ramp_gains[bus_index], targets[bus_index], step, frame_count);
            if targets[bus_index] > 0.0 || input.ramp_gains[bus_index] > 1e-6 {
                add_into(buses[mixer_index * 2 + bus_index], block, &scratch.gains);
            }
        }
    }
}

/// Adds the source of master channel `bus_index` (its EXTERNAL, or the sum of that bus of both M457s) into its output,
/// along the ramp of its MASTER LEVEL. `pace` is the step of the ramp and the frame count.
fn mix_master(rack_state: &mut Rack, bus_index: usize, blocks: &Blocks, buses: &mut Buses, pace: (f64, usize), scratch: &mut Scratch) {
    let (step, frame_count) = pace;
    let Scratch { gains, summed } = scratch;
    let channel = &mut rack_state.master[bus_index];
    ramp(gains, &mut channel.ramp_gain, level_gain(channel.level_decibels), step, frame_count);
    if channel.plays_external {
        add_into(buses[4 + bus_index], blocks[8 + bus_index].unwrap_or_default(), gains);
        return;
    }
    let summed = summed.silent(buses[4 + bus_index].len(), frame_count);
    for bus in [&buses[bus_index], &buses[2 + bus_index]] {
        for (sum, samples) in summed.iter_mut().zip(bus.iter()) {
            sum.iter_mut().zip(samples).for_each(|(sum, sample)| *sum += sample);
        }
    }
    add_into(buses[4 + bus_index], summed, gains);
}

/// Sets the held peaks of the four buses and of the two master channels.
fn set_bus_meters(rack_state: &mut Rack, buses: &Buses) {
    for (slot, bus) in buses.iter().enumerate() {
        let held = if slot < 4 { &mut rack_state.mixers[slot / 2].peak[slot % 2] } else { &mut rack_state.master[slot - 4].peak };
        peaks_of_double_samples(bus, held);
    }
}

/// Runs the rack on this thread: each pass takes the receivers that were opened, mixes each M457 onto its buses, the buses
/// or EXTERNAL onto the master, and writes the six transmitters. It never returns.
///
/// Why: one thread for the whole rack keeps the buses and the master on the same samples. A receiver that runs
/// in real time is the clock; with none, the wall clock is the clock (`frames`). The two steps are those of wbs_rackio
/// `BlockWorker`; the loop is not `block_loop::run`, which would give this thread real-time priority, and this rack
/// runs at ordinary priority. It is an audio thread all the same: wbs_mxl leaves its file work to another thread.
pub(crate) fn worker() {
    let mut worker = Worker::new(Instant::now, Opener::start("premix-open", MOST_RECEIVERS, RackClerk::default()));
    real_time::declare_audio_thread();
    loop {
        let wait = worker.pass();
        std::thread::sleep(wait);
    }
}

/// The recorded blocks of a run.
#[cfg(test)]
#[path = "recording_tests.rs"]
pub(crate) mod recording_tests;

/// The proof that a warm pass allocates nothing and opens no file, and what comes later.
#[cfg(test)]
#[path = "allocation_tests.rs"]
mod allocation_tests;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex, MutexGuard};
    use wbs_mxl::{engine, MxlFlow};
    use wbs_rackio::Reader;

    /// Keeps the one rack and its transmitters for one test at a time.
    pub(crate) fn rack_in_use() -> MutexGuard<'static, ()> {
        static IN_USE: Mutex<()> = Mutex::new(());
        lock(&IN_USE)
    }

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
            .map(|test_flow| Receiver::of(Reader::Own((*test_flow).clone())))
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
                receiver.take(frame_count);
            }
            if frame_count > 0 {
                wbs_mxl::write_planar(&output, &[vec![0.0; frame_count]]);
            }
            all += frame_count;
        }
        let _ = std::fs::remove_dir_all(&folder);
        assert!(all.abs_diff(5 * 48000) < 12_000, "{all} frames in 5 s");
    }

    /// One pass writes each sample of an input onto bus A with the step of its own ramp, and bus A onto master A with
    /// the step of the master's ramp.
    #[test]
    fn a_pass_writes_every_sample_of_an_input_onto_the_bus_and_the_master() {
        const FRAMES: usize = 480;
        // The rings of a test are in a folder of its own (wbs_log::test_folder), not in one that two programs share.
        std::env::remove_var("WBS_SHM_BASE");
        let _alone = rack_in_use();
        *lock(rack()) = Rack::new();
        let media = engine();
        let id = "wbs-premix-test-input";
        let source = Arc::new(MxlFlow::new(&media.shared_memory_base_folder(), &media.domain_id(), id, id, RATE_HERTZ, 1, 480_000, 256, "rack"));
        source.birth();
        source.set_clock_locked(false);
        wbs_mxl::register_flow(source.clone());
        lock(rack()).mixers[0].inputs[0].flow = id.into();
        RECEIVER_REVISION.fetch_add(1, Ordering::AcqRel);
        let mut worker = Worker::new(Instant::now, Opener::new(MOST_RECEIVERS));
        // A clock from the future gives no frames: the first passes only ask for the input and take it.
        worker.lead = Lead::new(RATE_HERTZ, Instant::now() + Duration::from_secs(60));
        worker.pass();
        worker.receivers.opener.desk().look(Instant::now(), &mut RackClerk::default());
        worker.pass();
        let transmitters: Vec<Arc<MxlFlow>> = lock(rack()).transmitters.iter().flatten().cloned().collect();
        assert_eq!(transmitters.len(), 6);
        for transmitter in &transmitters {
            transmitter.birth();
            transmitter.set_clock_locked(false);
        }
        let samples: Vec<f64> = (0..FRAMES).map(|frame| 0.5 * (frame + 1) as f64 / FRAMES as f64).collect();
        source.write_planar(std::slice::from_ref(&samples));
        worker.lead = Lead::new(RATE_HERTZ, Instant::now() - Duration::from_millis(200));

        worker.pass();

        let written = |slot: usize| {
            let flow = &transmitters[slot];
            flow.read_planar((flow.write_head() + flow.buffer_length - FRAMES) % flow.buffer_length, FRAMES)
        };
        let (bus, master) = (written(0), written(4));
        let (mut input_gain, mut master_gain) = (0.0, 0.0);
        for (frame, sample) in samples.iter().enumerate() {
            input_gain += (1.0 - input_gain) * worker.step;
            master_gain += (1.0 - master_gain) * worker.step;
            // The sample goes through the source ring as 32 bits.
            let expected = f64::from(*sample as f32) * input_gain;
            assert_eq!(bus[0][frame], expected as f32, "bus, frame {frame}");
            assert_eq!(master[0][frame], (expected * master_gain) as f32, "master, frame {frame}");
        }
        lock(rack()).mixers[0].inputs[0].flow.clear();
    }

    /// With no receiver, no part of a sample is lost at a pass. Why: the six outputs slipped behind the media clock, so
    /// that they had a gap again and again (Ward-Beck-Audio-Tap#52).
    #[test]
    fn without_an_input_no_part_of_a_sample_is_lost() {
        let start = Instant::now();
        let mut lead = Lead::new(RATE_HERTZ, start);
        let pass = Duration::from_micros(5063);
        let all: usize = (1..=10_000).map(|pass_number| frames(&mut [], &mut lead, start + pass * pass_number)).sum();
        let wanted_frames = (pass.as_secs_f64() * 10_000.0 * f64::from(RATE_HERTZ)) as usize;
        assert!(all.abs_diff(wanted_frames) <= 1, "{all} of {wanted_frames}");
    }
}
