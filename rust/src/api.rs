// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API of the PRE-MIXERS rack: GET and POST /api/premix, and the devices list (GET /api/plugins).
//!
//! Why a separate file: the API reads and changes the rack, but does not play audio or touch the disk itself.
//! Used by: lib.rs (re-exports `status`, `post`, `devices`), plugin.rs.

use crate::store::save;
use crate::{master_id, out_id, own_flows, rack, LEVEL_RANGE, MIXERS, REV, SENS_RANGE};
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
    let r = lock(rack());
    let mixers: Map<String, Value> = MIXERS
        .iter()
        .zip(&r.mixers)
        .map(|(id, m)| {
            let inputs: Vec<Value> = m
                .inputs
                .iter()
                .map(|i| json!({"flow": i.flow, "label": i.label, "sens_db": i.sens_db, "level_db": i.level_db, "a": i.a, "b": i.b, "dbfs": db(&i.peak)}))
                .collect();
            (id.to_string(), json!({"id": id, "inputs": inputs, "out_a": out_id(id, "a"), "out_b": out_id(id, "b"),
                "a_dbfs": db(&m.peak[0]), "b_dbfs": db(&m.peak[1]), "channels": m.channels, "error": m.error}))
        })
        .collect();
    let chan = |k: usize, bus: &str| {
        let c = &r.master[k];
        json!({"source": if c.ext_source { "ext" } else { "mix" }, "ext": c.ext, "ext_label": c.ext_label, "level_db": c.level_db,
            "dbfs": db(&c.peak), "out_flow": master_id(bus), "out_label": format!("M457A MASTER {}", bus.to_uppercase())})
    };
    json!({"mixers": mixers, "master": {"a": chan(0, "a"), "b": chan(1, "b")}, "sens_range": SENS_RANGE, "level_range": LEVEL_RANGE})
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

/// Reads number `k` of a POST body and holds it in range `r`. None when the key is not there.
fn num(d: &Map<String, Value>, k: &str, r: [f64; 2]) -> Result<Option<f64>, String> {
    match d.get(k) {
        None => Ok(None),
        Some(v) => v.as_f64().map(|x| Some(x.clamp(r[0], r[1]))).ok_or_else(|| format!("{k} must be a number ({} … {})", r[0], r[1])),
    }
}

/// Does one POST /api/premix: an input of an M457, or a channel of the M457A. Saves premix.json and answers with the
/// whole state.
///
/// Why: each knob, key and pick of the MIX face comes here. A new flow tells the worker to open the receivers again.
pub fn post(d: &Map<String, Value>) -> Result<Value, String> {
    let id = d.get("id").and_then(Value::as_str).ok_or("id is missing (M457, M457.2, M457A)")?;
    let own = own_flows();
    let flow_of = |k: &str| -> Result<Option<String>, String> {
        let Some(v) = d.get(k) else { return Ok(None) };
        let v = v.as_str().ok_or(format!("{k} must be a flow id or \"\""))?.trim().to_string();
        if own.contains(&v) {
            return Err(format!("{id} cannot take the rack's own output {v}"));
        }
        Ok(Some(v))
    };
    if id == "M457A" {
        let k = match d.get("ch").and_then(Value::as_str) { Some("a") => 0, Some("b") => 1, _ => return Err("ch must be a or b".into()) };
        let ext = flow_of("ext")?;
        let mut r = lock(rack());
        let c = &mut r.master[k];
        if let Some(s) = d.get("source") {
            c.ext_source = match s.as_str() { Some("mix") => false, Some("ext") => true, _ => return Err("source must be mix or ext".into()) };
        }
        if let Some(e) = ext {
            if c.ext != e {
                c.ext = e;
                c.ext_label.clear();
                REV.fetch_add(1, Ordering::AcqRel);
            }
        }
        if let Some(l) = num(d, "level_db", LEVEL_RANGE)? {
            c.level_db = l;
        }
    } else {
        let m = MIXERS.iter().position(|x| *x == id).ok_or_else(|| format!("no pre-mixer '{id}' (M457, M457.2, M457A)"))?;
        let n = d.get("input").and_then(Value::as_u64).filter(|n| (1..=4).contains(n)).ok_or("input must be 1 … 4")? as usize - 1;
        let flow = flow_of("flow")?;
        let mut r = lock(rack());
        let i = &mut r.mixers[m].inputs[n];
        if let Some(f) = flow {
            if i.flow != f {
                i.flow = f;
                i.label.clear();
                i.peak.clear();
                REV.fetch_add(1, Ordering::AcqRel);
            }
        }
        if let Some(s) = num(d, "sens_db", SENS_RANGE)? {
            i.sens_db = s;
        }
        if let Some(l) = num(d, "level_db", LEVEL_RANGE)? {
            i.level_db = l;
        }
        for (k, b) in [("a", &mut i.a), ("b", &mut i.b)] {
            if let Some(v) = d.get(k) {
                *b = wbs_pyshim::truthy(v);
            }
        }
    }
    save();
    Ok(status())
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
