// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API of the PRE-MIXERS rack: GET and POST /api/premix, and the devices list (GET /api/plugins).
//!
//! Why a separate file: the API reads and changes the rack, but does not play audio or touch the disk itself.
//! Used by: lib.rs (re-exports `status`, `post`, `devices`), plugin.rs.

use crate::body::{parse, Bus, MixerId, PreMixPost};
use crate::store::save;
use crate::{master_id, out_id, rack, types, Rack, LEVEL_RANGE, MIXERS, REV, SENS_RANGE};
use serde_json::{json, Map, Value};
use std::sync::atomic::Ordering;
use wbs_rackio::lock;

/// Gives peaks in dBFS, rounded to 0.1 dB, −120 for silence. Why: the faces show dBFS.
fn db(v: &[f32]) -> Vec<f64> {
    v.iter().map(|p| if *p > 1e-6 { (20.0 * p.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the state for GET /api/premix: both M457s, the master, and the ranges.
///
/// Why: the MIX face of the XTM draws from this answer, and each POST answers with it.
pub fn status() -> Value {
    serde_json::to_value(reply(&lock(rack()))).unwrap_or(Value::Null)
}

/// Gives the typed reply of rack `r` (types.rs). Why: `status` sends it, and the tests compare it with the old JSON.
pub(crate) fn reply(r: &Rack) -> types::PreMix {
    let mixers = MIXERS
        .iter()
        .zip(&r.mixers)
        .map(|(id, m)| {
            let inputs = m
                .inputs
                .iter()
                .map(|i| types::PreIn { flow: i.flow.clone(), label: i.label.clone(), sens_db: i.sens_db, level_db: i.level_db, a: i.a, b: i.b, dbfs: db(&i.peak) })
                .collect();
            let mixer = types::Mixer { id: id.to_string(), inputs, out_a: out_id(id, "a"), out_b: out_id(id, "b"), a_dbfs: db(&m.peak[0]), b_dbfs: db(&m.peak[1]), channels: m.channels, error: m.error.clone() };
            (id.to_string(), mixer)
        })
        .collect();
    let chan = |k: usize, bus: &str| {
        let c = &r.master[k];
        types::MasterCh {
            source: if c.ext_source { types::Source::Ext } else { types::Source::Mix },
            ext: c.ext.clone(),
            ext_label: c.ext_label.clone(),
            level_db: c.level_db,
            dbfs: db(&c.peak),
            out_flow: master_id(bus),
            out_label: format!("M457A MASTER {}", bus.to_uppercase()),
        }
    };
    types::PreMix { mixers, master: types::Master { a: chan(0, "a"), b: chan(1, "b") }, sens_range: SENS_RANGE, level_range: LEVEL_RANGE }
}

/// Gives the devices of the rack (GET /api/plugins): the two M457 pre-mixers and the M457A master.
///
/// Why: the Tap lists each device of each plugin. The call is fast: it reads the rack under its lock.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let r = lock(rack());
    let mut v: Vec<wbs_plugin::Device> = MIXERS
        .iter()
        .zip(&r.mixers)
        .enumerate()
        .map(|(k, (id, m))| wbs_plugin::Device {
            id: id.to_string(),
            label: format!("{id} PRE-MIXER"),
            kind: "pre-mixer".into(),
            on: r.outs[2 * k].is_some() || r.outs[2 * k + 1].is_some(),
            writes: vec![out_id(id, "a"), out_id(id, "b")],
            reads: m.inputs.iter().filter(|i| !i.flow.is_empty()).map(|i| i.flow.clone()).collect(),
            endpoints: vec![format!("/api/premix#{id}")],
            extra: json!({"channels": m.channels, "error": m.error}),
        })
        .collect();
    v.push(wbs_plugin::Device {
        id: "M457A".into(),
        label: "M457A PRE-MIXER MASTER".into(),
        kind: "pre-mixer-master".into(),
        on: r.outs[4].is_some() || r.outs[5].is_some(),
        writes: vec![master_id("a"), master_id("b")],
        // Each channel reads the buses of the pre-mixers, or its EXTERNAL line.
        reads: ["a", "b"]
            .iter()
            .zip(&r.master)
            .flat_map(|(bus, c)| if c.ext_source { vec![c.ext.clone()] } else { MIXERS.iter().map(|m| out_id(m, bus)).collect() })
            .filter(|f| !f.is_empty())
            .collect(),
        endpoints: vec!["/api/premix#M457A".into()],
        extra: json!({"a": {"source": if r.master[0].ext_source { "ext" } else { "mix" }, "level_db": r.master[0].level_db},
                      "b": {"source": if r.master[1].ext_source { "ext" } else { "mix" }, "level_db": r.master[1].level_db}}),
    });
    v
}

/// Does one POST /api/premix: an input of an M457, or a channel of the M457A. Saves premix.json and answers with the
/// whole state.
///
/// Why: each knob, key and pick of the MIX face comes here. `body::parse` reads the whole body first, so a bad key
/// changes nothing. A new flow tells the worker to open the receivers again.
pub fn post(d: &Map<String, Value>) -> Result<Value, String> {
    apply(&mut lock(rack()), parse(d)?);
    save();
    Ok(status())
}

/// Applies a typed POST body to rack `r`. Why: `post` and the tests share it.
pub(crate) fn apply(r: &mut Rack, body: PreMixPost) {
    match body {
        PreMixPost::Master(m) => {
            let c = &mut r.master[if m.ch == Bus::A { 0 } else { 1 }];
            if let Some(s) = m.source {
                c.ext_source = s == types::Source::Ext;
            }
            if let Some(e) = m.ext {
                if c.ext != e {
                    c.ext = e;
                    c.ext_label.clear();
                    REV.fetch_add(1, Ordering::AcqRel);
                }
            }
            if let Some(l) = m.level_db {
                c.level_db = l;
            }
        }
        PreMixPost::Input(s) => {
            let i = &mut r.mixers[if s.id == MixerId::M457 { 0 } else { 1 }].inputs[s.input - 1];
            if let Some(f) = s.flow {
                if i.flow != f {
                    i.flow = f;
                    i.label.clear();
                    i.peak.clear();
                    REV.fetch_add(1, Ordering::AcqRel);
                }
            }
            if let Some(v) = s.sens_db {
                i.sens_db = v;
            }
            if let Some(v) = s.level_db {
                i.level_db = v;
            }
            if let Some(v) = s.a {
                i.a = v;
            }
            if let Some(v) = s.b {
                i.b = v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_two_pre_mixers_and_the_master() {
        let d = devices();
        assert_eq!(d.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["M457", "M457.2", "M457A"]);
        assert_eq!(d[1].writes, ["wbs-premix-m457-2-a", "wbs-premix-m457-2-b"]);
        assert_eq!(d[2].kind, "pre-mixer-master");
    }
}
