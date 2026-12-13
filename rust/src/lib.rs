// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The PRE-MIXERS rack of the Tap (the XTM's MIX tab): two M457 Pre-Mixer modules and the M457A Pre-Mixer Master,
//! after the Ward-Beck modules (1975|8).
//!
//!   M457   A 4 × 2 pre-mixer: four inputs. Each input has its SENSITIVITY (a trim over 30 dB, here −15 … +15 dB),
//!          its MIXER LEVEL (normally with 10 dB "in hand": −60 (off) … +10 dB), and two assign switches that put it
//!          on the A and / or B summing bus. The summing outputs of both buses come out (pins 14/R and 15/S of the
//!          module), for another pre-mixer or the master.
//!   M457A  The master: two identical channels, A and B. Each takes the summing bus of the pre-mixers (MIX) or an
//!          EXTERNAL 600 Ω line (its SW10), then a MASTER LEVEL into the output of the booster amplifier.
//!
//! Here each input is an MXL receiver (any flow, 1 … 64 channels), and each output is an MXL transmitter: bus A and
//! bus B of each M457 (wbs-premix-m457-a …) and A and B of the master (wbs-premix-master-a, -b). As each routing point
//! here, it is N channels: a bus is as wide as the widest input on it, and a narrower input goes on its first
//! channels. The gains move on a 10 ms ramp, so that a turn of a knob never makes a click.
//!
//! ```text
//! GET  /api/premix   {mixers: {M457, M457.2}: {id, inputs: [{flow, label, sens_db, level_db, a, b, dbfs}] ×4,
//!                    out_a, out_b, a_dbfs, b_dbfs, channels, error}, master: {a, b}: {source: mix|ext, ext, ext_label,
//!                    level_db, dbfs, out_flow, out_label}, sens_range, level_range}
//! POST /api/premix   {id: "M457"|"M457.2", input: 1…4, flow?, sens_db?, level_db?, a?, b?}
//!                    {id: "M457A", ch: "a"|"b", source?: "mix"|"ext", ext?, level_db?}
//! ```
//! The Tap keeps the rack in premix.json next to the log.
//!
//! Files: this file holds the state of the rack and the flow ids. mix.rs has the gain laws. worker.rs is the audio
//! thread. api.rs answers /api/premix. types.rs and body.rs are the typed reply and POST body (their JSON Schemas in
//! schema/ give the XTM face its types, XTM.WBSps.ca#22). store.rs keeps premix.json. plugin.rs plugs it all into the
//! Tap.

mod api;
#[cfg(test)]
mod api_tests;
pub mod body;
mod mix;
mod plugin;
mod store;
mod worker;
pub mod types;
pub use api::{devices, post, status};
pub use mix::{add_into, level_gain, sens_gain, width};
pub use plugin::plug;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use wbs_mxl::MxlFlow;

/// The ids of the two pre-mixers in the rack.
pub const MIXERS: [&str; 2] = ["M457", "M457.2"];
/// The range of SENSITIVITY, dB. Why: the trim of the module covers 30 dB.
pub const SENS_RANGE: [f64; 2] = [-15.0, 15.0];
/// The range of MIXER LEVEL and MASTER LEVEL, dB. The bottom is off. Why: the module has 10 dB "in hand".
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
    let mut v: Vec<String> = MIXERS.iter().flat_map(|m| [out_id(m, "a"), out_id(m, "b")]).collect();
    v.extend(["a", "b"].map(master_id));
    v
}

/// One input of an M457: its flow, its label, its trim, its level, its assign switches, its peaks and its gains.
#[derive(Clone)]
struct Input {
    flow: String,
    label: String,
    sens_db: f64,
    level_db: f64,
    a: bool,
    b: bool,
    peak: Vec<f32>,
    /// The gains now (on the ramp): onto A, onto B.
    g: [f64; 2],
}

impl Input {
    /// Makes an input as the module starts: no flow, 0 dB, on bus A.
    fn new() -> Input {
        Input { flow: String::new(), label: String::new(), sens_db: 0.0, level_db: 0.0, a: true, b: false, peak: Vec::new(), g: [0.0; 2] }
    }
    /// Gives the target gains onto A and B: SENSITIVITY × LEVEL where assigned, 0 elsewhere. Why: the ramp moves to
    /// these gains.
    fn target(&self) -> [f64; 2] {
        let k = sens_gain(self.sens_db) * level_gain(self.level_db);
        [if self.a { k } else { 0.0 }, if self.b { k } else { 0.0 }]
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
struct Chan {
    ext_source: bool,
    ext: String,
    ext_label: String,
    level_db: f64,
    peak: Vec<f32>,
    g: f64,
}

/// The whole rack: two M457s, the two master channels and the six transmitters.
///
/// Why: the API, the worker and the store share this one state under one lock.
struct Rack {
    mixers: [Mixer; 2],
    master: [Chan; 2],
    /// The six transmitters: M457 A, B, M457.2 A, B, MASTER A, B.
    outs: [Option<Arc<MxlFlow>>; 6],
}

/// Gives the rack, and makes it as the modules start on the first call.
fn rack() -> &'static Mutex<Rack> {
    static S: OnceLock<Mutex<Rack>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Rack::new()))
}

impl Rack {
    /// Makes the rack as the modules start: no flows, every level at 0 dB, every input on bus A.
    ///
    /// Why: `rack()` makes the one rack from it, and the tests make their own.
    fn new() -> Rack {
        let mixer = || Mixer { inputs: std::array::from_fn(|_| Input::new()), peak: Default::default(), channels: 1, error: String::new() };
        let chan = || Chan { ext_source: false, ext: String::new(), ext_label: String::new(), level_db: 0.0, peak: Vec::new(), g: 0.0 };
        Rack { mixers: [mixer(), mixer()], master: [chan(), chan()], outs: Default::default() }
    }
}

/// Increases on each change of a receiver. Why: the worker then opens the receivers again.
static REV: AtomicU64 = AtomicU64::new(0);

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
    REV.fetch_add(1, Ordering::AcqRel);
    std::thread::Builder::new().name("premix".into()).spawn(worker::worker).ok();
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
        assert!((20.0 * sens_gain(-15.0).log10() + 15.0).abs() < 1e-9);
        assert!((20.0 * sens_gain(40.0).log10() - 15.0).abs() < 1e-9, "the trim's 30 dB");
        let mut i = Input::new();
        i.sens_db = 6.0;
        i.level_db = -6.0;
        i.b = true;
        let t = i.target();
        assert!((t[0] - 1.0).abs() < 1e-9 && (t[1] - 1.0).abs() < 1e-9, "on both buses at unity");
        i.a = false;
        assert_eq!(i.target()[0], 0.0);
    }

    #[test]
    fn the_flows() {
        assert_eq!(out_id("M457.2", "a"), "wbs-premix-m457-2-a");
        assert_eq!(master_id("b"), "wbs-premix-master-b");
        assert_eq!(own_flows().len(), 6);
    }
}
