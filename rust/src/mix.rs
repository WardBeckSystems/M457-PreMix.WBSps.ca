// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The mixing math of the PRE-MIXERS rack: the gain laws of SENSITIVITY and LEVEL, the width of a bus, and the
//! add of one input onto a bus.
//!
//! Why a separate file: the math is pure, with no audio I/O or state. The tests check it alone. Used by: lib.rs,
//! worker.rs.

use crate::{LEVEL_RANGE, SENS_RANGE};
use wbs_rackio::MAX_CHANNELS;

/// Gives the gain of a LEVEL in dB. The bottom of the range is off; the top is +10 dB. Why: MIXER LEVEL and MASTER
/// LEVEL use this law.
pub fn level_gain(db: f64) -> f64 {
    if db <= LEVEL_RANGE[0] { 0.0 } else { 10f64.powf(db.min(LEVEL_RANGE[1]) / 20.0) }
}
/// Gives the gain of a SENSITIVITY in dB, held in SENS_RANGE. Why: the trim of each input.
pub fn sens_gain(db: f64) -> f64 {
    10f64.powf(db.clamp(SENS_RANGE[0], SENS_RANGE[1]) / 20.0)
}

/// Gives the width of a bus: the widest input on it, min. one channel, max. MAX_CHANNELS. Why: each routing point is
/// N channels.
pub fn width(chans: impl Iterator<Item = usize>) -> usize {
    chans.max().unwrap_or(1).clamp(1, MAX_CHANNELS)
}

/// Adds `src` × `g` (one gain for each sample) into `dst`. A narrower source goes on the first channels; a wider
/// source is cut to the bus. Why: each input and each bus goes onto a bus this way.
pub fn add_into(dst: &mut [Vec<f64>], src: &[Vec<f64>], g: &[f64]) {
    for (d, s) in dst.iter_mut().zip(src) {
        for ((o, v), k) in d.iter_mut().zip(s).zip(g) {
            *o += v * k;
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
        assert!(bus[2..].iter().all(|c| c.iter().all(|v| *v == 0.0)));
        // A wider input on a narrower bus is cut to the bus.
        let mut mono = vec![vec![0.0; 1]];
        add_into(&mut mono, &[vec![1.0], vec![1.0]], &[1.0]);
        assert_eq!(mono, vec![vec![1.0]]);
    }
}
