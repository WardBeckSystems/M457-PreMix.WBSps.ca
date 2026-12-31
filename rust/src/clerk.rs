// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The work around the receivers and the transmitters of the PRE-MIXERS rack that is not for the audio thread: the labels,
//! the error texts, and the transmitters that are made again. It runs on the opener thread (wbs_rackio opener.rs).
//!
//! Why a separate file: worker.rs is the audio loop, which opens no file and allocates nothing
//! (WardBeckSystems/WBSps.ca-Site-building-tools#64).

use crate::receivers::{close_transmitter, joined, new_transmitter, settle, MOST_RECEIVERS};
use crate::{master_id, out_id, rack, Rack, MIXERS};
use wbs_rackio::lock;
use wbs_rackio::opener::{Clerk, Tried};

/// The clerk of the rack: what is wrong with each receiver.
#[derive(Default)]
pub(crate) struct RackClerk {
    problems: [String; MOST_RECEIVERS],
}

/// Gives the name of receiver `place` on the face (0-7: the inputs, 8-9: the EXTERNALs).
fn name_of(place: usize) -> String {
    if place < 8 {
        format!("INPUT {}", place % 4 + 1)
    } else {
        format!("EXTERNAL {}", ["A", "B"][place - 8])
    }
}

/// Gives the flow and the label of receiver `place`.
fn receiver_state(rack_state: &mut Rack, place: usize) -> (&String, &mut String) {
    if place < 8 {
        let input = &mut rack_state.mixers[place / 4].inputs[place % 4];
        (&input.flow, &mut input.label)
    } else {
        let channel = &mut rack_state.master[place - 8];
        (&channel.external_flow, &mut channel.external_label)
    }
}

impl Clerk for RackClerk {
    /// Notes the labels of the flows that were opened and what is wrong with the others, and makes the transmitters that
    /// are due.
    fn settle(&mut self, tried: &mut [Tried]) {
        for entry in tried.iter_mut().filter(|entry| entry.is_new) {
            let (label, problem) = settle(entry, &name_of(entry.place));
            self.problems[entry.place] = problem;
            let mut rack_state = lock(rack());
            let (flow, label_now) = receiver_state(&mut rack_state, entry.place);
            if let Some(label) = label.filter(|_| *flow == entry.source) {
                *label_now = label;
            }
        }
        self.tell_errors();
        make_transmitters();
    }
}

impl RackClerk {
    /// Sets the error of each M457. The problems of the EXTERNALs go on the error of M457.2.
    fn tell_errors(&mut self) {
        let mut rack_state = lock(rack());
        for (place, problem) in self.problems.iter_mut().enumerate() {
            if receiver_state(&mut rack_state, place).0.is_empty() {
                problem.clear();
            }
        }
        rack_state.mixers[0].error = joined(&self.problems[..4]);
        rack_state.mixers[1].error = joined(&self.problems[4..]);
    }
}

/// Gives the id and the label of transmitter `slot` (0-3: the buses, 4-5: the master).
fn transmitter_name(slot: usize) -> (String, String) {
    let bus = ["a", "b"][slot % 2];
    if slot >= 4 {
        return (master_id(bus), format!("M457A MASTER {}", bus.to_uppercase()));
    }
    // The label tells what it is, not the model: PRE MIX OUT A / B (the second pre-mixer: PRE MIX 2 OUT A / B).
    let number = if slot < 2 { "" } else { " 2" };
    (out_id(MIXERS[slot / 2], bus), format!("PRE MIX{number} OUT {}", bus.to_uppercase()))
}

/// Makes (again) each transmitter that has another width than the worker wants (`Rack::wanted_widths`).
///
/// Why: a bus is as wide as its widest input. No flow is made or closed under the lock of the rack. The worker writes the
/// transmitters under that lock, so it never writes one that was taken out here.
pub(crate) fn make_transmitters() {
    for slot in 0..6 {
        let (channel_count, before) = {
            let mut rack_state = lock(rack());
            let wanted = rack_state.wanted_widths[slot];
            let transmitter = &mut rack_state.transmitters[slot];
            if transmitter.as_ref().is_some_and(|transmitter| transmitter.channel_count == wanted) {
                continue;
            }
            (wanted, transmitter.take())
        };
        if let Some(transmitter) = before {
            close_transmitter(transmitter);
        }
        let (id, label) = transmitter_name(slot);
        let transmitter = new_transmitter(&id, &label, channel_count);
        wbs_log::information("premix", &format!("writing {id} ({channel_count} ch)"));
        lock(rack()).transmitters[slot] = Some(transmitter);
    }
}
