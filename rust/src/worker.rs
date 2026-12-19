// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The audio worker of the PRE-MIXERS rack: one thread reads the ten receivers, mixes the four buses and the two
//! master channels, and writes the six transmitters.
//!
//! Why a separate file: the audio thread is one job, apart from the API and the saved state. Used by: lib.rs
//! (`start`).

use crate::mix::{add_into, level_gain, sens_gain, width};
use crate::{master_id, out_id, rack, MIXERS, REV};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::lead::Lead;
use wbs_rackio::pace::{loud64, Pace, MIXER_REST};
use wbs_rackio::{lock, peaks, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// The rate of the rack, Hz. Why: an input at another rate is reported as an error.
const RATE: u32 = 48000;
/// The time constant of the gain ramp, s. Why: a turn of a knob must never make a click.
const RAMP_S: f64 = 0.01;

/// One receiver: its flow id, its reader, and the ring position read to.
struct In {
    src: String,
    r: Option<Reader>,
    cursor: usize,
}

impl In {
    /// Gives the samples ready to read (max. MAX_BLOCK; a receiver that falls behind skips forward). A lost flow
    /// closes the reader.
    fn avail(&mut self) -> usize {
        let Some(r) = &self.r else { return 0 };
        let Some(head) = r.head() else {
            self.r = None;
            return 0;
        };
        let len = r.len().max(1);
        let mut a = (head + len - self.cursor) % len;
        if a > MAX_BLOCK {
            self.cursor = (head + len - MAX_BLOCK) % len;
            a = MAX_BLOCK;
        }
        a
    }
    /// Lets all but the newest `n` samples go. Why: what waited in a receiver while it was not the clock is old audio.
    fn keep(&mut self, n: usize) {
        if let Some((h, len)) = self.r.as_ref().and_then(|r| r.head().map(|h| (h, r.len().max(1)))) {
            self.cursor = (h + len - n.min(len)) % len;
        }
    }
    /// Reads `n` samples of each channel as f64, and moves the cursor on.
    fn take(&mut self, n: usize) -> Vec<Vec<f64>> {
        let Some(r) = &self.r else { return Vec::new() };
        let len = r.len().max(1);
        let c = r.read(self.cursor, n);
        self.cursor = (self.cursor + n) % len;
        c.into_iter().map(|ch| ch.into_iter().map(f64::from).collect()).collect()
    }
    /// Gives the channel count of the open flow, or None.
    fn channels(&self) -> Option<usize> {
        self.r.as_ref().map(|r| r.channels())
    }
}

/// Gives the receivers that the rack wants: 8 inputs (M457 1-4, M457.2 1-4), then the two EXTERNALs of the master.
fn wanted() -> Vec<String> {
    let r = lock(rack());
    r.mixers.iter().flat_map(|m| m.inputs.iter().map(|i| i.flow.clone())).chain(r.master.iter().map(|c| c.ext.clone())).collect()
}

/// Gives transmitter `slot` (0-3: the buses, 4-5: the master) with `ch` channels. It makes the flow again when the
/// width changes.
///
/// Why: a bus is as wide as its widest input, so the width can change at each pass.
fn ensure_out(slot: usize, ch: usize) -> Arc<MxlFlow> {
    let mut r = lock(rack());
    if let Some(f) = &r.outs[slot] {
        if f.channel_count == ch {
            return f.clone();
        }
        wbs_mxl::unregister_flow(&f.flow_id);
        f.close();
    }
    let (id, label) = match slot {
        0..=3 => {
            let (m, b) = (MIXERS[slot / 2], ["a", "b"][slot % 2]);
            // The label tells what it is, not the model: PRE MIX OUT A / B (the second pre-mixer: PRE MIX 2 OUT A / B).
            let n = if slot < 2 { String::new() } else { " 2".into() };
            (out_id(m, b), format!("PRE MIX{n} OUT {}", b.to_uppercase()))
        }
        _ => {
            let b = ["a", "b"][slot - 4];
            (master_id(b), format!("M457A MASTER {}", b.to_uppercase()))
        }
    };
    let e = engine();
    let f = Arc::new(MxlFlow::new(&e.shm_base_dir(), &e.domain_id(), &id, &label, RATE, ch, RATE as usize * RING_S, 256, "rack"));
    wbs_mxl::register_flow(f.clone());
    wbs_log::info("premix", &format!("writing {id} ({ch} ch)"));
    r.outs[slot] = Some(f.clone());
    f
}

/// Gives the samples to mix now (0: wait): a receiver that gives samples in real time is the clock, else the wall clock
/// (wbs_rackio lead.rs).
///
/// Why: the first open receiver was the clock. When it was fed by the pre-mixer's own output, the mixer waited for itself
/// for good (Ward-Beck-Audio-Tap#52).
fn frames(ins: &mut [In], lead: &mut Lead, now: Instant) -> usize {
    let avail: Vec<Option<usize>> = ins.iter_mut().map(|i| if i.r.is_some() { Some(i.avail()) } else { None }).collect();
    let was = lead.at();
    let n = lead.frames(&avail, MAX_BLOCK, now);
    if let Some(i) = lead.at().filter(|_| lead.at() != was) {
        ins[i].keep(n);
    }
    n
}

/// The loop of the rack: opens the receivers again after each change (and each second while one is missing), mixes
/// each M457 onto its buses, the buses or EXTERNAL onto the master, and writes the six transmitters.
///
/// Why: one thread for the whole rack keeps the buses and the master on the same samples. A receiver that runs
/// in real time is the clock; with none, the wall clock is the clock (`frames`).
pub(crate) fn worker() {
    let mut rev = u64::MAX;
    let mut ins: Vec<In> = Vec::new();
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut lead = Lead::new(RATE, Instant::now());
    // The pace: 2 ms (5 ms on the wall clock) while sound comes in or goes out, 20 ms once all was silent for 4 s
    // (Ward-Beck-Audio-Tap#38). Why: with nothing routed the pre-mixer mixed silence 200 times a second.
    let mut pace = Pace::new(Instant::now(), Duration::from_millis(2), MIXER_REST);
    let step = 1.0 - (-1.0 / (RAMP_S * RATE as f64)).exp();
    loop {
        let now_rev = REV.load(Ordering::Acquire);
        if now_rev != rev {
            rev = now_rev;
            pace.wake(Instant::now()); // a change by the user runs at the short pace at once
            let want = wanted();
            if ins.len() != want.len() {
                ins = want.iter().map(|s| In { src: s.clone(), r: None, cursor: 0 }).collect();
            }
            for (i, w) in ins.iter_mut().zip(&want) {
                if i.src != *w {
                    *i = In { src: w.clone(), r: None, cursor: 0 };
                }
            }
            tries = Instant::now() - Duration::from_secs(10);
        }
        if ins.iter().any(|i| !i.src.is_empty() && i.r.is_none()) && tries.elapsed() >= Duration::from_secs(1) {
            tries = Instant::now();
            let mut why: [Vec<String>; 3] = Default::default();
            for (k, i) in ins.iter_mut().enumerate() {
                if i.src.is_empty() || i.r.is_some() {
                    continue;
                }
                let name = if k < 8 { format!("INPUT {}", k % 4 + 1) } else { format!("EXTERNAL {}", ["A", "B"][k - 8]) };
                match Reader::open(&i.src) {
                    Some(rd) if (1..=MAX_CHANNELS).contains(&rd.channels()) => {
                        if rd.rate() != RATE {
                            why[(k / 4).min(2)].push(format!("{name}: {} Hz (the bucket runs at 48 kHz)", rd.rate()));
                        }
                        i.cursor = rd.head().unwrap_or(0);
                        let label = rd.label();
                        let mut r = lock(rack());
                        if k < 8 { r.mixers[k / 4].inputs[k % 4].label = label } else { r.master[k - 8].ext_label = label }
                        drop(r);
                        i.r = Some(rd);
                    }
                    Some(rd) => why[(k / 4).min(2)].push(format!("{name}: {} channels (1 … {MAX_CHANNELS})", rd.channels())),
                    None => why[(k / 4).min(2)].push(format!("{name}: {} not found", i.src)),
                }
            }
            let mut r = lock(rack());
            for m in 0..2 {
                r.mixers[m].error = why[m].join("; ");
            }
            if !why[2].is_empty() {
                let e = why[2].join("; ");
                r.mixers[1].error = if r.mixers[1].error.is_empty() { e } else { format!("{}; {e}", r.mixers[1].error) };
            }
        }
        let n = frames(&mut ins, &mut lead, Instant::now());
        if n == 0 {
            if lock(rack()).outs.iter().all(Option::is_none) {
                for s in 0..6 {
                    ensure_out(s, 1);
                }
            }
            std::thread::sleep(if pace.resting(Instant::now()) { MIXER_REST } else { Duration::from_millis(5) });
            continue;
        }
        let blocks: Vec<Vec<Vec<f64>>> = ins.iter_mut().map(|i| if i.r.is_some() { let a = i.avail().min(n); let mut b = i.take(a); for c in &mut b { c.resize(n, 0.0); } b } else { Vec::new() }).collect();
        let widths: Vec<Option<usize>> = ins.iter().map(In::channels).collect();
        // The widths of the buses.
        let (bus_w, master_w) = {
            let r = lock(rack());
            let bw: Vec<usize> = (0..4)
                .map(|s| {
                    let (m, b) = (s / 2, s % 2);
                    width((0..4).filter(|&k| { let i = &r.mixers[m].inputs[k]; if b == 0 { i.a } else { i.b } }).filter_map(|k| widths[m * 4 + k]))
                })
                .collect();
            let mw: Vec<usize> = (0..2).map(|b| if r.master[b].ext_source { widths[8 + b].unwrap_or(1) } else { bw[b].max(bw[2 + b]) }).collect();
            (bw, mw)
        };
        let outs: Vec<Arc<MxlFlow>> = (0..6).map(|s| ensure_out(s, if s < 4 { bus_w[s] } else { master_w[s - 4] })).collect();
        let mut buses: Vec<Vec<Vec<f64>>> = (0..6).map(|s| vec![vec![0.0; n]; if s < 4 { bus_w[s] } else { master_w[s - 4] }]).collect();
        {
            let mut r = lock(rack());
            for m in 0..2 {
                r.mixers[m].channels = bus_w[m * 2].max(bus_w[m * 2 + 1]);
                for k in 0..4 {
                    let blk = &blocks[m * 4 + k];
                    let inp = &mut r.mixers[m].inputs[k];
                    if blk.is_empty() {
                        inp.peak.clear();
                        continue;
                    }
                    let sens = sens_gain(inp.sens_db);
                    let pre: Vec<Vec<f32>> = blk.iter().map(|c| c.iter().map(|v| (v * sens) as f32).collect()).collect();
                    peaks(&pre, &mut inp.peak);
                    let t = inp.target();
                    for b in 0..2 {
                        let mut g = Vec::with_capacity(n);
                        let mut x = inp.g[b];
                        for _ in 0..n {
                            x += (t[b] - x) * step;
                            g.push(x);
                        }
                        inp.g[b] = x;
                        if t[b] > 0.0 || x > 1e-6 {
                            add_into(&mut buses[m * 2 + b], blk, &g);
                        }
                    }
                }
            }
            for b in 0..2 {
                let src: Vec<Vec<f64>> = if r.master[b].ext_source {
                    blocks[8 + b].clone()
                } else {
                    let mut s = vec![vec![0.0; n]; master_w[b]];
                    let ones = vec![1.0; n];
                    add_into(&mut s, &buses[b], &ones);
                    add_into(&mut s, &buses[2 + b], &ones);
                    s
                };
                let c = &mut r.master[b];
                let t = level_gain(c.level_db);
                let mut g = Vec::with_capacity(n);
                let mut x = c.g;
                for _ in 0..n {
                    x += (t - x) * step;
                    g.push(x);
                }
                c.g = x;
                add_into(&mut buses[4 + b], &src, &g);
            }
            for s in 0..4 {
                let f: Vec<Vec<f32>> = buses[s].iter().map(|c| c.iter().map(|v| *v as f32).collect()).collect();
                peaks(&f, &mut r.mixers[s / 2].peak[s % 2]);
            }
            for b in 0..2 {
                let f: Vec<Vec<f32>> = buses[4 + b].iter().map(|c| c.iter().map(|v| *v as f32).collect()).collect();
                peaks(&f, &mut r.master[b].peak);
            }
        }
        for (f, b) in outs.iter().zip(&buses) {
            wbs_mxl::write_planar(f, b);
        }
        // On the wall clock (no receiver runs) a pass each 5 ms is enough.
        // Sound in or out keeps the short pace; at rest one pass each 20 ms.
        let wait = pace.after(blocks.iter().any(|b| loud64(b)) || buses.iter().any(|b| loud64(b)), Instant::now());
        std::thread::sleep(if wait == MIXER_REST || lead.at().is_some() { wait } else { Duration::from_millis(5) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first input is fed by the output of the pre-mixer itself: the output runs on, in real time, with and
    /// without another input (Ward-Beck-Audio-Tap#52).
    #[test]
    fn an_input_fed_by_its_own_output_does_not_stop_the_mixer() {
        let dir = std::env::temp_dir().join(format!("wbs-premix-loop-{}", std::process::id()));
        let flow = |id: &str| {
            let f = Arc::new(MxlFlow::new(&dir.to_string_lossy(), "dom", id, id, 48000, 1, 480_000, 256, "rack"));
            f.set_clock_locked(false);
            f.birth();
            f
        };
        let (out, src) = (flow("out"), flow("src"));
        let mut ins: Vec<In> = [&out, &src].iter().map(|f| In { src: f.flow_id.clone(), r: Some(Reader::Own((*f).clone())), cursor: 0 }).collect();
        let t0 = Instant::now();
        let mut lead = Lead::new(48000, t0);
        let mut all = 0;
        // 5 s in steps of 5 ms; the other input comes after the first second.
        for k in 1..=1000u64 {
            if k > 200 {
                wbs_mxl::write_planar(&src, &[vec![0.5; 240]]);
            }
            let n = frames(&mut ins, &mut lead, t0 + Duration::from_millis(5 * k));
            for i in ins.iter_mut() {
                let a = i.avail().min(n);
                i.cursor = (i.cursor + a) % 480_000;
            }
            if n > 0 {
                wbs_mxl::write_planar(&out, &[vec![0.0; n]]);
            }
            all += n;
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(all.abs_diff(5 * 48000) < 12_000, "{all} frames in 5 s");
    }

    /// With no receiver, no part of a sample is lost at a pass. Why: the six outputs slipped behind the media clock, so
    /// that they had a gap again and again (Ward-Beck-Audio-Tap#52).
    #[test]
    fn without_an_input_no_part_of_a_sample_is_lost() {
        let t0 = Instant::now();
        let mut lead = Lead::new(RATE, t0);
        let pass = Duration::from_micros(5063);
        let all: usize = (1..=10_000).map(|k| frames(&mut [], &mut lead, t0 + pass * k)).sum();
        let want = (pass.as_secs_f64() * 10_000.0 * RATE as f64) as usize;
        assert!(all.abs_diff(want) <= 1, "{all} of {want}");
    }
}
