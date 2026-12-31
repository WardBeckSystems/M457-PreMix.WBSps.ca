// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The receivers of a worker of this rack: the inputs that the opener thread (wbs_rackio opener.rs) opened, and which of
//! them is the clock. A pass opens no file and allocates nothing here
//! (WardBeckSystems/WBSps.ca-Site-building-tools#64; allocation_tests.rs is the proof).
//!
//! Why a separate file: the M457 worker (worker.rs) and the ten M450 (radio_worker.rs) take their inputs the same way.

use std::sync::Arc;
use std::time::Instant;
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::lead::Lead;
use wbs_rackio::opener::{Opener, Tried};
use wbs_rackio::{HeldReader, MAXIMUM_BLOCK, MAXIMUM_CHANNELS, RING_SECONDS};

use crate::RATE_HERTZ;

/// The most receivers of one worker: the eight inputs and the two EXTERNALs of the M457 rack.
pub(crate) const MOST_RECEIVERS: usize = 10;

/// One receiver. The opener has the name of its flow.
#[derive(Default)]
pub(crate) struct Receiver {
    pub(crate) reader: Option<HeldReader>,
    /// The opener thread opens the flow now.
    is_waiting: bool,
    /// The channels of the flow that was open last. Why: a bus keeps its width while a flow opens again.
    channels: usize,
}

impl Receiver {
    /// Gives a receiver that reads `reader`.
    #[cfg(test)]
    pub(crate) fn of(reader: wbs_rackio::Reader) -> Receiver {
        Receiver { channels: reader.channels(), reader: HeldReader::new(reader), is_waiting: false }
    }

    /// Gives the frames ready (at most MAXIMUM_BLOCK: a late reader skips ahead), or None when no flow is open. A flow
    /// that opens now counts as an open one with no frames, so that it stays the clock.
    fn available(&mut self) -> Option<usize> {
        match &mut self.reader {
            Some(reader) => Some(reader.available().unwrap_or(0)),
            None => self.is_waiting.then_some(0),
        }
    }

    /// Takes `frame_count` frames of every channel (padded with silence when the flow has fewer): None with no flow, no
    /// channels while the flow opens. Why the check first: a read of a flow that its writer made again would make its old
    /// files again.
    pub(crate) fn take(&mut self, frame_count: usize) -> Option<&[Vec<f32>]> {
        match &mut self.reader {
            Some(reader) if !reader.is_let_go() => {
                let ready = reader.available().unwrap_or(0).min(frame_count);
                Some(reader.read(ready, frame_count))
            }
            Some(_) => None,
            None => self.is_waiting.then_some(&[]),
        }
    }

    /// Gives the channel count of the flow that is open, or that opens again now.
    pub(crate) fn channels(&self) -> Option<usize> {
        match &self.reader {
            Some(reader) => Some(reader.reader().channels()),
            None => (self.is_waiting && self.channels > 0).then_some(self.channels),
        }
    }
}

/// The receivers of one worker and the thread that opens and closes them, one place for each.
pub(crate) struct Receivers {
    pub(crate) each: Vec<Receiver>,
    pub(crate) opener: Opener,
}

impl Receivers {
    /// Makes `count` receivers with no flow.
    pub(crate) fn new(count: usize, opener: Opener) -> Receivers {
        Receivers { each: (0..count).map(|_| Receiver::default()).collect(), opener }
    }

    /// Takes the flows that the receivers have now, and asks for one call of the clerk: the error text follows them.
    pub(crate) fn follow<'flows>(&mut self, flows: impl Iterator<Item = &'flows String>, now: Instant) {
        for (place, (receiver, flow)) in self.each.iter_mut().zip(flows).enumerate() {
            if self.opener.source(place) != flow {
                if let Some(reader) = receiver.reader.take() {
                    self.opener.give_back(reader);
                }
                self.opener.want(place, flow, now);
            }
        }
        self.opener.ask();
    }

    /// Gives the readers of the flows that were made again back, and takes what was opened since the last pass, each from
    /// its head.
    pub(crate) fn meet(&mut self, now: Instant) {
        let Receivers { each, opener } = self;
        for (place, receiver) in each.iter_mut().enumerate() {
            if let Some(reader) = receiver.reader.take_if(|reader| reader.is_let_go()) {
                opener.again(place, reader, now);
            }
        }
        opener.meet(|place, reader| {
            each[place].channels = reader.reader().channels();
            each[place].reader.replace(reader)
        });
        for (place, receiver) in each.iter_mut().enumerate() {
            receiver.is_waiting = receiver.reader.is_none() && opener.is_waiting(place, now);
        }
    }
}

/// Gives the samples to mix now (0: wait): a receiver that gives samples in real time is the clock, else the wall clock
/// (wbs_rackio lead.rs).
///
/// Why: the first open receiver was the clock. When it was fed by the pre-mixer's own output, the mixer waited for itself
/// for good (Ward-Beck-Audio-Tap#52).
pub(crate) fn frames(receivers: &mut [Receiver], lead: &mut Lead, now: Instant) -> usize {
    let ready: [Option<usize>; MOST_RECEIVERS] = std::array::from_fn(|place| receivers.get_mut(place).and_then(Receiver::available));
    let lead_before = lead.at();
    let frame_count = lead.frames(&ready, MAXIMUM_BLOCK, now);
    if let Some(lead_index) = lead.at().filter(|_| lead.at() != lead_before) {
        // What waited in the receiver while it was not the clock is old audio.
        if let Some(reader) = &mut receivers[lead_index].reader {
            reader.keep(frame_count);
        }
    }
    frame_count
}

/// Moves `ramp_gain` toward `target` for `frame_count` samples, one step each sample, and puts the gain of each sample in
/// `gains`.
pub(crate) fn ramp(gains: &mut Vec<f64>, ramp_gain: &mut f64, target: f64, step: f64, frame_count: usize) {
    gains.clear();
    let mut gain = *ramp_gain;
    for _ in 0..frame_count {
        gain += (target - gain) * step;
        gains.push(gain);
    }
    *ramp_gain = gain;
}

/// Looks at a flow that was looked for, named `name` on the face. Gives its label, when it can be read, and what is wrong
/// with it. A flow that is too wide is refused. A rate that is not the rack's is a problem, but the flow is read all the
/// same.
pub(crate) fn settle(entry: &mut Tried, name: &str) -> (Option<String>, String) {
    let Some(opened) = &entry.reader else { return (None, format!("{name}: {} not found", entry.source)) };
    let (channels, rate, label) = (opened.channels(), opened.rate(), opened.label());
    if !(1..=MAXIMUM_CHANNELS).contains(&channels) {
        entry.reader = None;
        return (None, format!("{name}: {channels} channels (1 … {MAXIMUM_CHANNELS})"));
    }
    (Some(label), if rate == RATE_HERTZ { String::new() } else { format!("{name}: {rate} Hz (the bucket runs at 48 kHz)") })
}

/// Joins the problems of a face.
pub(crate) fn joined(problems: &[String]) -> String {
    problems.iter().filter(|problem| !problem.is_empty()).map(String::as_str).collect::<Vec<_>>().join("; ")
}

/// Takes a transmitter away. Never under the lock of a state: it frees the maps and the files of the flow.
pub(crate) fn close_transmitter(transmitter: Arc<MxlFlow>) {
    wbs_mxl::unregister_flow(&transmitter.flow_id);
    transmitter.close();
}

/// Makes and registers the transmitter `id`, `channel_count` channels wide.
pub(crate) fn new_transmitter(id: &str, label: &str, channel_count: usize) -> Arc<MxlFlow> {
    let media_engine = engine();
    let transmitter = Arc::new(MxlFlow::new(
        &media_engine.shared_memory_base_folder(),
        &media_engine.domain_id(),
        id,
        label,
        RATE_HERTZ,
        channel_count,
        RATE_HERTZ as usize * RING_SECONDS,
        256,
        "rack",
    ));
    wbs_mxl::register_flow(transmitter.clone());
    transmitter
}
