// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Mixes a mono and a stereo input onto one bus, with the gain laws of the M457.
use wbs_premix::{add_into, level_gain, sensitivity_gain, width};

fn main() {
    let inputs = [vec![vec![0.5; 4]], vec![vec![0.25; 4]; 2]];
    // SENSITIVITY +6 decibels, MIXER LEVEL -6 decibels: unity. The bus is as wide as its widest input.
    let gain = sensitivity_gain(6.0) * level_gain(-6.0);
    let mut bus = vec![vec![0.0; 4]; width(inputs.iter().map(|input| input.len()))];
    for input in &inputs {
        add_into(&mut bus, input, &[gain; 4]); // one gain for each sample
    }
    println!("{} channels: {:?}", bus.len(), bus);
}
