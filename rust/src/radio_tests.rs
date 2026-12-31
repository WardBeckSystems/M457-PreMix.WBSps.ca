// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The blocks of one M450 worker in a run that is the same each time, compared with
//! `tests/golden/recorded-radio-blocks.json`, and the proof that a warm pass allocates nothing and opens no file
//! (WardBeckSystems/WBSps.ca-Site-building-tools#64). The test gives the clock, as recording_tests.rs.

use super::{RadioClerk, RadioWorker};
use crate::radio::radio;
use crate::worker::recording_tests::{STEP, STEP_FRAMES};
use serde_json::{json, Map, Value};
use wbs_pass_proof::{watch, Found, Noise, Recording, TestClock};
use wbs_rackio::block_loop::BlockWorker;
use wbs_rackio::lock;
use wbs_rackio::opener::Opener;

/// The M450 of the tests, counted from 0. Why: another test posts to the first two.
const INSTANCE: usize = 4;

/// Gives the name of source `source_index`.
fn source_name(source_index: usize) -> String {
    format!("test-radio-source-{}", source_index + 1)
}

/// The M450 with its sources, driven by the test.
struct Desk {
    worker: RadioWorker,
    clerk: RadioClerk,
    sources: Vec<Noise>,
    recording: Recording,
    pass: usize,
}

impl Desk {
    fn new() -> Desk {
        TestClock::start_again();
        let mut sources: Vec<Noise> = [1, 2, 6].iter().enumerate().map(|(source_index, width)| Noise::new(&source_name(source_index), *width, 0.2)).collect();
        sources.iter_mut().for_each(|source| source.write(STEP_FRAMES));
        let worker = RadioWorker::new(INSTANCE, TestClock::now, Opener::new(2));
        Desk { worker, clerk: RadioClerk::new(INSTANCE), sources, recording: Recording::new(&format!("wbs-radiomix-{}-", INSTANCE + 1)), pass: 0 }
    }

    fn look(&mut self) {
        self.worker.receivers.opener.desk().look(TestClock::now(), &mut self.clerk);
    }

    fn settle(&mut self) {
        for _look in 0..3 {
            self.worker.pass();
            self.look();
        }
        self.worker.pass();
        self.recording.take();
    }

    fn feed(&mut self, runs: impl Fn(usize) -> bool) {
        TestClock::advance(STEP);
        self.pass += 1;
        for (source_index, source) in self.sources.iter_mut().enumerate() {
            let place = (self.pass + source_index) % 7;
            if runs(source_index) && place != 0 {
                source.write(if place == 1 { 2 * STEP_FRAMES } else { STEP_FRAMES });
            }
        }
    }

    fn run(&mut self, passes: usize, runs: impl Fn(usize) -> bool) {
        for _pass in 0..passes {
            self.feed(&runs);
            self.worker.pass();
            self.look();
            self.recording.take();
        }
    }

    fn check(&mut self, passes: usize, when: &str) {
        for pass in 0..passes {
            self.feed(|_| true);
            let found = watch(|| {
                self.worker.pass();
            });
            assert_eq!(found, Found::NOTHING, "{when}, pass {pass}");
            self.look();
        }
    }

    fn patch(&self) {
        let mut state = lock(radio(INSTANCE));
        (state.first_input_flow, state.second_input_flow) = (source_name(0), source_name(1));
        state.revision += 1;
    }

    fn result(&self) -> Value {
        json!({"flows": self.recording.digests(), "status": crate::radio::status(INSTANCE).to_string()})
    }
}

/// Puts the M450 of the tests back as it starts.
fn clear() {
    let mut state = lock(radio(INSTANCE));
    state.first_input_flow.clear();
    state.second_input_flow.clear();
    state.first_input_label.clear();
    state.second_input_label.clear();
    (state.picks_second_input, state.phone, state.feeds_second_output, state.level_decibels) = (false, false, false, 0.0);
    state.revision += 1;
}

#[test]
fn the_recorded_blocks_are_the_same() {
    let _alone = crate::worker::tests::rack_in_use();
    clear();
    let mut results = Map::new();
    let mut desk = Desk::new();
    desk.settle();
    desk.run(30, |_| true);
    desk.patch();
    desk.settle();
    desk.run(200, |_| true);
    {
        let mut state = lock(radio(INSTANCE));
        (state.level_decibels, state.feeds_second_output, state.phone) = (-7.0, true, true);
    }
    desk.run(200, |_| true);
    results.insert("first input".into(), desk.result());

    lock(radio(INSTANCE)).picks_second_input = true;
    desk.settle();
    desk.run(200, |_| true);
    lock(radio(INSTANCE)).feeds_first_output = false;
    desk.run(200, |source_index| source_index != 0);
    desk.run(100, |source_index| source_index == 0);
    results.insert("second input".into(), desk.result());

    {
        let mut state = lock(radio(INSTANCE));
        state.second_input_flow = source_name(2);
        state.first_input_flow.clear();
        state.feeds_first_output = true;
        state.revision += 1;
    }
    desk.settle();
    desk.run(200, |_| true);
    results.insert("other flow".into(), desk.result());

    desk.recording.write_file();
    clear();
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/recorded-radio-blocks.json");
    Recording::check(&golden, &Value::Object(results));
}

#[test]
fn a_warm_pass_of_the_radio_allocates_nothing_and_opens_no_file() {
    let _alone = crate::worker::tests::rack_in_use();
    clear();
    let mut desk = Desk::new();
    desk.settle();
    desk.check(100, "with no input");
    desk.patch();
    desk.settle();
    desk.check(300, "with two inputs");
    // A post copies the state: the lists of the meters must keep their room.
    let body = json!({"n": INSTANCE + 1, "input": "b", "phone": true, "level_db": -3.0});
    crate::radio::post(body.as_object().expect("an object")).expect("a good body");
    desk.check(300, "after a post that picks a wider input");
    clear();
}
