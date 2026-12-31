// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The blocks of the M457 worker in a run that is the same each time, with noise in the inputs: each sample, its place and
//! the meters, compared with `tests/golden/recorded-blocks.json` (WardBeckSystems/WBSps.ca-Site-building-tools#64).
//!
//! The test gives the clock (wbs-pass-proof `TestClock`). The changes come while the clock stands still.
//!
//! A meant change of the sound: `WBS_GOLDEN_BLESS=1 cargo test -p wbs-premix recorded`, then commit the files. The whole
//! recording: `WBS_RECORD_FILE=<file>`.

use super::tests::rack_in_use;
use super::{RackClerk, Worker};
use crate::receivers::MOST_RECEIVERS;
use crate::{rack, Rack, MIXERS, RECEIVER_REVISION};
use serde_json::{json, Map, Value};
use std::sync::atomic::Ordering;
use std::time::Duration;
use wbs_pass_proof::{Noise, Recording, TestClock};
use wbs_rackio::block_loop::BlockWorker;
use wbs_rackio::lock;
use wbs_rackio::opener::Opener;

/// The time between two passes, and its frames at 48 kHz.
pub(crate) const STEP: Duration = Duration::from_millis(2);
pub(crate) const STEP_FRAMES: usize = 96;

/// The width of each source of the test, by its number.
const WIDTHS: [usize; 5] = [1, 2, 6, 1, 2];

/// Gives the name of source `source_index`.
fn source_name(source_index: usize) -> String {
    format!("test-premix-source-{}", source_index + 1)
}

/// Changes the rack as one POST /api/premix body does, without the save.
pub(super) fn post(body: Value) {
    let Value::Object(map): Value = body else { panic!("a body is an object") };
    crate::api::apply(&mut lock(rack()), crate::body::parse(&map).expect("a good body"));
}

/// The rack with its sources, driven by the test.
pub(super) struct Studio {
    pub(super) worker: Worker,
    clerk: RackClerk,
    sources: Vec<Noise>,
    recording: Recording,
    pass: usize,
}

impl Studio {
    /// Makes the rack as new, with sources of several widths.
    pub(super) fn new() -> Studio {
        *lock(rack()) = Rack::new();
        RECEIVER_REVISION.fetch_add(1, Ordering::AcqRel);
        TestClock::start_again();
        let mut sources: Vec<Noise> = WIDTHS.iter().enumerate().map(|(source_index, width)| Noise::new(&source_name(source_index), *width, 0.1 * (source_index + 1) as f64)).collect();
        sources.iter_mut().for_each(|source| source.write(STEP_FRAMES)); // their places are the clock's
        let worker = Worker::new(TestClock::now, Opener::new(MOST_RECEIVERS));
        Studio { worker, clerk: RackClerk::default(), sources, recording: Recording::new("wbs-premix-m"), pass: 0 }
    }

    /// Lets the worker take a change of the flows while the clock stands still. Three looks: the open flows, then the
    /// wish for another width, then the transmitters.
    pub(super) fn settle(&mut self) {
        for _look in 0..3 {
            self.worker.pass();
            self.look();
        }
        self.worker.pass();
        self.recording.take();
    }

    /// Does one look of the opener thread. Why: the test has no thread, so that each run is the same.
    pub(super) fn look(&mut self) {
        self.worker.receivers.opener.desk().look(TestClock::now(), &mut self.clerk);
    }

    /// Moves the clock one step on, and writes each source that `runs`.
    pub(super) fn feed(&mut self, runs: impl Fn(usize) -> bool) {
        TestClock::advance(STEP);
        self.pass += 1;
        for (source_index, source) in self.sources.iter_mut().enumerate() {
            // Each source rests one pass in seven, another one each time, and gives its frames on the next.
            let place = (self.pass + source_index) % 7;
            if runs(source_index) && place != 0 {
                source.write(if place == 1 { 2 * STEP_FRAMES } else { STEP_FRAMES });
            }
        }
    }

    /// Does `passes` recorded passes.
    pub(super) fn run(&mut self, passes: usize, runs: impl Fn(usize) -> bool) {
        for _pass in 0..passes {
            self.feed(&runs);
            self.worker.pass();
            self.look();
            self.recording.take();
        }
    }

    /// Patches six inputs and one EXTERNAL, on both buses and with several levels.
    pub(super) fn patch(&self) {
        for (mixer, input, source_index, sensitivity, level, assigned) in
            [(0, 1, 0, 0.0, 0.0, (true, false)), (0, 2, 1, 6.0, -3.0, (true, true)), (0, 4, 2, -10.0, 4.0, (false, true)), (1, 1, 3, 0.0, -60.0, (true, true)), (1, 2, 1, 1.5, -6.0, (true, false))]
        {
            post(json!({"id": MIXERS[mixer], "input": input, "flow": source_name(source_index), "sens_db": sensitivity, "level_db": level, "a": assigned.0, "b": assigned.1}));
        }
        post(json!({"id": "M457A", "ch": "a", "level_db": -2.0}));
        post(json!({"id": "M457A", "ch": "b", "ext": source_name(4), "source": "ext"}));
    }

    /// Makes the source `source_index` again, with `channels` channels, as its writer does.
    pub(super) fn make_again(&mut self, source_index: usize, channels: usize) {
        let before = std::mem::replace(&mut self.sources[source_index], Noise::new(&source_name(source_index), channels, 0.2));
        before.flow.close();
        self.sources[source_index].write(STEP_FRAMES); // its place is the clock's before the worker opens it
    }

    /// Changes the inputs: another flow, one that is not there, one taken away, and the master on both sources.
    pub(super) fn change(&self) {
        post(json!({"id": MIXERS[0], "input": 1, "flow": source_name(4)}));
        post(json!({"id": MIXERS[0], "input": 4, "flow": ""}));
        post(json!({"id": MIXERS[1], "input": 3, "flow": "test-missing"}));
        post(json!({"id": "M457A", "ch": "a", "source": "ext", "ext": source_name(2)}));
        post(json!({"id": "M457A", "ch": "b", "source": "mix"}));
    }

    /// Gives the digest of each output flow until now, and GET /api/premix as text: no reading of numbers can change it.
    fn result(&self) -> Value {
        json!({"flows": self.recording.digests(), "status": crate::status().to_string()})
    }
}

#[test]
fn the_recorded_blocks_are_the_same() {
    let _alone = rack_in_use();
    let mut results = Map::new();
    let mut studio = Studio::new();
    studio.settle();
    studio.run(30, |_| true); // no input: the wall clock
    studio.patch();
    studio.settle();
    studio.run(400, |_| true);
    results.insert("patched".into(), studio.result());

    // Moves of the controls, then two sources stop: the first is the clock. INPUT 2 is the clock from then on, and `change`
    // leaves it: no frames are due while the worker looks for the flows.
    post(json!({"id": MIXERS[0], "input": 1, "level_db": -10.0}));
    post(json!({"id": MIXERS[0], "input": 2, "sens_db": -4.0, "b": false}));
    post(json!({"id": MIXERS[1], "input": 1, "level_db": 3.0}));
    post(json!({"id": "M457A", "ch": "a", "level_db": -60.0}));
    studio.run(200, |_| true);
    studio.run(200, |source_index| source_index != 0 && source_index != 2);
    studio.run(100, |_| true);
    results.insert("moved".into(), studio.result());

    studio.change();
    studio.settle();
    studio.run(300, |_| true);
    results.insert("rewired".into(), studio.result());

    studio.recording.write_file();
    *lock(rack()) = Rack::new();
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/recorded-blocks.json");
    Recording::check(&golden, &Value::Object(results));
}
