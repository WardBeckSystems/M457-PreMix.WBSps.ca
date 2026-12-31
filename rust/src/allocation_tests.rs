// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The proof that a warm pass of the M457 worker allocates nothing, frees nothing and opens no file, and what comes one
//! look of the opener thread later (WardBeckSystems/WBSps.ca-Site-building-tools#64). The looks run between the passes, not
//! counted.

use super::recording_tests::{post, Studio};
use super::tests::rack_in_use;
use crate::{rack, Rack, MIXERS};
use serde_json::json;
use std::time::{Duration, Instant};
use wbs_pass_proof::{watch, Counting, Found};
use wbs_rackio::block_loop::BlockWorker;
use wbs_rackio::lock;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Checks `passes` passes, each by itself.
fn check(studio: &mut Studio, passes: usize, when: &str) {
    for pass in 0..passes {
        studio.feed(|_| true);
        let found = watch(|| {
            studio.worker.pass();
        });
        assert_eq!(found, Found::NOTHING, "{when}, pass {pass}");
        studio.look();
    }
}

#[test]
fn a_warm_pass_allocates_nothing_and_opens_no_file() {
    let _alone = rack_in_use();
    let mut studio = Studio::new();
    studio.settle();
    check(&mut studio, 100, "with no input");
    studio.patch();
    studio.settle();
    // Longer than a second of real time: the reader marks are due in it.
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(1200) {
        check(&mut studio, 50, "with six receivers");
    }
    studio.change();
    check(&mut studio, 600, "after a change of the receivers and the widths");
    *lock(rack()) = Rack::new();
}

/// An input that its writer makes again comes back after the next look of the opener thread. Until then it is silent and
/// stays the clock, and its buses keep their width. A bus of a new width goes on at the old one until then.
#[test]
fn an_input_and_a_bus_that_come_later_leave_no_gap_in_the_others() {
    let _alone = rack_in_use();
    let mut studio = Studio::new();
    studio.patch();
    studio.settle();
    studio.run(100, |_| true);
    assert_eq!(studio.worker.lead.at(), Some(0));
    let written = |slot: usize| lock(rack()).transmitters[slot].as_ref().map(|flow| (flow.channel_count, flow.write_sequence())).expect("the transmitter is there");
    let before = [written(0), written(2)];
    studio.make_again(0, 4);
    post(json!({"id": MIXERS[1], "input": 2, "a": false}));
    studio.feed(|_| true);
    studio.worker.pass();
    assert!(studio.worker.receivers.each[0].reader.is_none() && studio.worker.lead.at() == Some(0), "the flow opens now, and is still the clock");
    assert_eq!([written(0).0, written(2).0], [before[0].0, before[1].0], "the widths stay until the opener thread looks");
    studio.look();
    studio.run(3, |_| true);
    assert!(studio.worker.receivers.each[0].reader.is_some() && studio.worker.lead.at() == Some(0));
    assert_eq!([written(0).0, written(2).0], [4, 1], "the new widths");
    *lock(rack()) = Rack::new();
}

/// The error of a flow that is not there goes away with the flow.
#[test]
fn a_problem_ends_with_its_flow() {
    let _alone = rack_in_use();
    let mut studio = Studio::new();
    post(json!({"id": MIXERS[1], "input": 3, "flow": "test-missing"}));
    studio.settle();
    assert_eq!(lock(rack()).mixers[1].error, "INPUT 3: test-missing not found");
    post(json!({"id": MIXERS[1], "input": 3, "flow": ""}));
    studio.settle();
    assert_eq!(lock(rack()).mixers[1].error, "");
    *lock(rack()) = Rack::new();
}
