// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The mixing math of the PRE-MIXERS rack: the gain laws of SENSITIVITY and LEVEL, the width of a bus, and the
//! add of one input onto a bus.
//!
//! Why a separate file: the math is pure, with no audio input / output or state. The tests check it alone. Used by: lib.rs,
//! worker.rs.

use crate::{LEVEL_RANGE, SENSITIVITY_RANGE};
use wbs_rackio::MAXIMUM_CHANNELS as MAXIMUM_CHANNELS;

/// Gives the gain of a LEVEL in decibels. The bottom of the range is off; the top is +10 decibels. Why: MIXER LEVEL
/// and MASTER LEVEL use this law.
pub fn level_gain(level_decibels: f64) -> f64 {
    if level_decibels <= LEVEL_RANGE[0] { 0.0 } else { 10f64.powf(level_decibels.min(LEVEL_RANGE[1]) / 20.0) }
}
/// Gives the gain of a SENSITIVITY in decibels, held in SENSITIVITY_RANGE. Why: the trim of each input.
pub fn sensitivity_gain(sensitivity_decibels: f64) -> f64 {
    10f64.powf(sensitivity_decibels.clamp(SENSITIVITY_RANGE[0], SENSITIVITY_RANGE[1]) / 20.0)
}

/// Gives the width of a bus: the widest input on it, at least one channel, at most MAXIMUM_CHANNELS. Why: each
/// routing point is any number of channels.
pub fn width(input_channel_counts: impl Iterator<Item = usize>) -> usize {
    input_channel_counts.max().unwrap_or(1).clamp(1, MAXIMUM_CHANNELS)
}

/// Adds `source` × `gains` (one gain for each sample) into `destination`. A narrower source goes on the first
/// channels; a wider source is cut to the bus. Why: each input and each bus goes onto a bus this way.
pub fn add_into<Sample: Copy + Into<f64>>(destination: &mut [Vec<f64>], source: &[Vec<Sample>], gains: &[f64]) {
    for (destination_channel, source_channel) in destination.iter_mut().zip(source) {
        for ((output_sample, input_sample), gain) in destination_channel.iter_mut().zip(source_channel).zip(gains) {
            *output_sample += (*input_sample).into() * gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_widening() {
        assert_eq!(width(std::iter::empty()), 1, "a bus with nothing on it is mono");
        assert_eq!(width([2, 6, 1].into_iter()), 6, "as wide as the widest (5.1)");
        // A stereo input on a 5.1 bus goes on its first two channels.
        let mut bus = vec![vec![0.0; 3]; 6];
        add_into(&mut bus, &[vec![1.0; 3], vec![0.5; 3]], &[1.0, 1.0, 0.5]);
        assert_eq!(bus[0], vec![1.0, 1.0, 0.5]);
        assert_eq!(bus[1], vec![0.5, 0.5, 0.25]);
        assert!(bus[2..].iter().all(|channel| channel.iter().all(|sample| *sample == 0.0)));
        // A wider input on a narrower bus is cut to the bus.
        let mut mono = vec![vec![0.0; 1]];
        add_into(&mut mono, &[vec![1.0], vec![1.0]], &[1.0]);
        assert_eq!(mono, vec![vec![1.0]]);
    }
}
