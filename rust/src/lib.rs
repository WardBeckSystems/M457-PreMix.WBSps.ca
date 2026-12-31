// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The PRE-MIXERS rack of the Tap (the XTM's MIX tab): two M457 Pre-Mixer modules and the M457A Pre-Mixer Master,
//! after the Ward-Beck modules (1975|8).
//!
//!   M457   A 4 × 2 pre-mixer: four inputs. Each input has its SENSITIVITY (a trim over 30 decibels, here −15 … +15
//!          decibels), its MIXER LEVEL (normally with 10 decibels "in hand": −60 (off) … +10 decibels), and two assign switches that put it
//!          on the A and / or B summing bus. The summing outputs of both buses come out (pins 14/R and 15/S of the
//!          module), for another pre-mixer or the master.
//!   M457A  The master: two identical channels, A and B. Each takes the summing bus of the pre-mixers (MIX) or an
//!          EXTERNAL 600 Ω line (its SW10), then a MASTER LEVEL into the output of the booster amplifier.
//!
//! Here each input is an MXL (Media eXchange Layer) receiver (any flow, 1 … 64 channels), and each output is an MXL transmitter: bus A and
//! bus B of each M457 (wbs-premix-m457-a …) and A and B of the master (wbs-premix-master-a, -b). As each routing point
//! here, it is any number of channels: a bus is as wide as the widest input on it, and a narrower input goes on its
//! first channels. The gains move on a 10 millisecond ramp, so that a turn of a knob never makes a click.
//!
//! GET /api/premix gives both M457s (their four inputs, the flows and peaks of their buses), the two master channels
//! and the ranges of the knobs: schema/premix.schema.json (types.rs). POST /api/premix changes one input of an M457 or
//! one channel of the M457A: schema/premix-post.schema.json (body.rs). The Tap keeps the rack in premix.json next to
//! the log.
//!
//! Files: this file holds the state of the rack and the flow ids. mix.rs has the gain laws. worker.rs is the audio
//! thread, receivers.rs its inputs, and clerk.rs its work with files, on another thread. radio.rs is the M450 and
//! radio_worker.rs its audio threads. api.rs answers /api/premix (its API (application programming interface)).
//! types.rs and body.rs are the typed reply and POST body (their JSON (JavaScript Object Notation) Schemas in schema/
//! give the face of the XTM (Ward-Beck XTM console) its types, XTM.WBSps.ca#22). store.rs keeps premix.json. plugin.rs
//! plugs it all into the Tap.

mod api;
#[cfg(test)]
mod api_tests;
pub mod body;
mod clerk;
mod mix;
mod plugin;
pub mod radio;
mod radio_worker;
mod receivers;
mod mix_manifest;
mod store;
mod worker;
pub mod types;
pub use api::{devices, post, status};
/// The sample rate of the rack, hertz. Why: an input at another rate is reported as an error. One number for both workers.
pub(crate) const RATE_HERTZ: u32 = 48000;
/// The time constant of the gain ramp, seconds. Why: a turn of a knob must never make a click.
pub(crate) const RAMP_SECONDS_SETTING: f64 = 0.01;
pub use mix::{add_into, level_gain, sensitivity_gain, width};
pub use plugin::plug;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use wbs_mxl::MxlFlow;

/// The ids of the two pre-mixers in the rack.
pub const MIXERS: [&str; 2] = ["M457", "M457.2"];
/// The range of SENSITIVITY, decibels. Why: the trim of the module covers 30 decibels.
pub const SENSITIVITY_RANGE: [f64; 2] = [-15.0, 15.0];
/// The range of MIXER LEVEL and MASTER LEVEL, decibels. The bottom is off. Why: the module has 10 decibels "in hand".
pub const LEVEL_RANGE: [f64; 2] = [-60.0, 10.0];

/// Gives the flow id of bus `bus` ("a" or "b") of a pre-mixer (M457.2, a → `wbs-premix-m457-2-a`).
///
/// Why: the worker, the API and the devices list must use the same id.
pub fn out_id(mixer: &str, bus: &str) -> String {
    format!("wbs-premix-{}-{bus}", mixer.to_ascii_lowercase().replace('.', "-"))
}
/// Gives the flow id of a master channel (`wbs-premix-master-a`, `-b`). Why: see `out_id`.
pub fn master_id(bus: &str) -> String {
    format!("wbs-premix-master-{bus}")
}
/// Gives the six output flows of the rack. Why: an input must not take an output of the rack (a loop).
fn own_flows() -> Vec<String> {
    let mut flows: Vec<String> = MIXERS.iter().flat_map(|mixer| [out_id(mixer, "a"), out_id(mixer, "b")]).collect();
    flows.extend(["a", "b"].map(master_id));
    flows
}

/// One input of an M457: its flow, its label, its trim, its level, its assign switches, its peaks and its gains.
#[derive(Clone)]
struct Input {
    flow: String,
    label: String,
    sensitivity_decibels: f64,
    level_decibels: f64,
    assigned_to_first_bus: bool,
    assigned_to_second_bus: bool,
    peak: Vec<f32>,
    /// The gains now (on the ramp): onto A, onto B.
    ramp_gains: [f64; 2],
}

impl Input {
    /// Makes an input as the module starts: no flow, 0 decibels, on bus A.
    fn new() -> Input {
        Input {
            flow: String::new(),
            label: String::new(),
            sensitivity_decibels: 0.0,
            level_decibels: 0.0,
            assigned_to_first_bus: true,
            assigned_to_second_bus: false,
            peak: room_for_peaks(),
            ramp_gains: [0.0; 2],
        }
    }
    /// Gives the target gains onto A and B: SENSITIVITY × LEVEL where assigned, 0 elsewhere. Why: the ramp moves to
    /// these gains.
    fn target(&self) -> [f64; 2] {
        let gain = sensitivity_gain(self.sensitivity_decibels) * level_gain(self.level_decibels);
        [if self.assigned_to_first_bus { gain } else { 0.0 }, if self.assigned_to_second_bus { gain } else { 0.0 }]
    }
}

/// One M457: its four inputs, the peaks of its two buses, its width and its last error.
struct Mixer {
    inputs: [Input; 4],
    peak: [Vec<f32>; 2],
    channels: usize,
    error: String,
}

/// One channel of the M457A master: MIX or EXTERNAL, the EXTERNAL flow and label, MASTER LEVEL, peaks and the gain
/// now (on the ramp).
#[derive(Clone)]
struct MasterChannelState {
    plays_external: bool,
    external_flow: String,
    external_label: String,
    level_decibels: f64,
    peak: Vec<f32>,
    ramp_gain: f64,
}

/// The whole rack: two M457s, the two master channels and the six transmitters.
///
/// Why: the API, the worker and the store share this one state under one lock.
struct Rack {
    mixers: [Mixer; 2],
    master: [MasterChannelState; 2],
    /// The six transmitters: M457 A, B, M457.2 A, B, MASTER A, B.
    transmitters: [Option<Arc<MxlFlow>>; 6],
    /// The channels that each transmitter must have. The worker says it, and the opener thread makes them (clerk.rs).
    wanted_widths: [usize; 6],
}

/// Gives an empty list of held peaks with room for the widest flow. Why: the audio thread then never makes it longer.
pub(crate) fn room_for_peaks() -> Vec<f32> {
    Vec::with_capacity(wbs_rackio::MAXIMUM_CHANNELS)
}

/// Gives the rack, and makes it as the modules start on the first call.
fn rack() -> &'static Mutex<Rack> {
    static RACK: OnceLock<Mutex<Rack>> = OnceLock::new();
    RACK.get_or_init(|| Mutex::new(Rack::new()))
}

impl Rack {
    /// Makes the rack as the modules start: no flows, every level at 0 decibels, every input on bus A.
    ///
    /// Why: `rack()` makes the one rack from it, and the tests make their own.
    fn new() -> Rack {
        let mixer = || Mixer { inputs: std::array::from_fn(|_| Input::new()), peak: [room_for_peaks(), room_for_peaks()], channels: 1, error: String::new() };
        let master_channel = || MasterChannelState {
            plays_external: false,
            external_flow: String::new(),
            external_label: String::new(),
            level_decibels: 0.0,
            peak: room_for_peaks(),
            ramp_gain: 0.0,
        };
        Rack { mixers: [mixer(), mixer()], master: [master_channel(), master_channel()], transmitters: Default::default(), wanted_widths: [1; 6] }
    }
}

/// Increases on each change of a receiver. Why: the worker then opens the receivers again.
static RECEIVER_REVISION: AtomicU64 = AtomicU64::new(0);

/// Set when `start` ran. Why: a second call must not start a second worker.
static STARTED: OnceLock<()> = OnceLock::new();

/// Brings back the rack as it was saved, and starts the worker: the receivers open and the six transmitters come on.
///
/// Why: plugin.rs calls it when the Tap starts.
pub fn start() {
    if STARTED.set(()).is_err() {
        return;
    }
    store::restore();
    RECEIVER_REVISION.fetch_add(1, Ordering::AcqRel);
    std::thread::Builder::new().name("premix".into()).spawn(worker::worker).ok();
    radio::start();
    wbs_rackio::manifest::register("premix", mix_manifest::manifests);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gain_law() {
        assert_eq!(level_gain(-60.0), 0.0, "the bottom is off");
        assert!((level_gain(0.0) - 1.0).abs() < 1e-12);
        assert!((20.0 * level_gain(10.0).log10() - 10.0).abs() < 1e-9, "10 dB in hand");
        assert!((20.0 * level_gain(99.0).log10() - 10.0).abs() < 1e-9, "no more than +10");
        assert!((20.0 * sensitivity_gain(-15.0).log10() + 15.0).abs() < 1e-9);
        assert!((20.0 * sensitivity_gain(40.0).log10() - 15.0).abs() < 1e-9, "the trim's 30 dB");
        let mut input = Input::new();
        input.sensitivity_decibels = 6.0;
        input.level_decibels = -6.0;
        input.assigned_to_second_bus = true;
        let targets = input.target();
        assert!((targets[0] - 1.0).abs() < 1e-9 && (targets[1] - 1.0).abs() < 1e-9, "on both buses at unity");
        input.assigned_to_first_bus = false;
        assert_eq!(input.target()[0], 0.0);
    }

    #[test]
    fn the_flows() {
        assert_eq!(out_id("M457.2", "a"), "wbs-premix-m457-2-a");
        assert_eq!(master_id("b"), "wbs-premix-master-b");
        assert_eq!(own_flows().len(), 6);
    }
}
