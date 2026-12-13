// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The saved state of the PRE-MIXERS rack: premix.json next to the log of the Tap.
//!
//! Why a separate file: the disk is one job. Used by: api.rs (`save` after each POST), lib.rs (`restore` at the
//! start).

use crate::{rack, Chan, LEVEL_RANGE, MIXERS, SENS_RANGE};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use wbs_rackio::lock;

/// Gives the path of premix.json, next to the log of the Tap. Why: the rack stays with the other Tap state.
fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("premix.json")
}

/// Writes the inputs and the master to premix.json. A failure goes to the log.
///
/// Why: the rack must come back as it was after a restart of the Tap.
pub(crate) fn save() {
    let v = {
        let r = lock(rack());
        let mixers: Map<String, Value> = MIXERS
            .iter()
            .zip(&r.mixers)
            .map(|(id, m)| (id.to_string(), json!({"inputs": m.inputs.iter().map(|i| json!({"flow": i.flow, "sens_db": i.sens_db, "level_db": i.level_db, "a": i.a, "b": i.b})).collect::<Vec<_>>()})))
            .collect();
        let chan = |c: &Chan| json!({"source": if c.ext_source { "ext" } else { "mix" }, "ext": c.ext, "level_db": c.level_db});
        json!({"mixers": mixers, "master": {"a": chan(&r.master[0]), "b": chan(&r.master[1])}})
    };
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap_or_default()) {
        wbs_log::warn("premix", &format!("could not save {}: {e}", f.display()));
    }
}

/// Reads premix.json into the rack, with each value held in its range. Why: `start` brings back the rack.
pub(crate) fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return };
    let mut r = lock(rack());
    let f = |v: &Value, k: &str, d: f64| v.get(k).and_then(Value::as_f64).unwrap_or(d);
    for (m, id) in MIXERS.iter().enumerate() {
        let Some(ins) = v.pointer(&format!("/mixers/{id}/inputs")).and_then(Value::as_array) else { continue };
        for (k, x) in ins.iter().take(4).enumerate() {
            let i = &mut r.mixers[m].inputs[k];
            i.flow = x.get("flow").and_then(Value::as_str).unwrap_or_default().to_string();
            i.sens_db = f(x, "sens_db", 0.0).clamp(SENS_RANGE[0], SENS_RANGE[1]);
            i.level_db = f(x, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
            i.a = x.get("a").and_then(Value::as_bool).unwrap_or(true);
            i.b = x.get("b").and_then(Value::as_bool).unwrap_or(false);
        }
    }
    for (b, k) in ["a", "b"].iter().enumerate() {
        let Some(x) = v.pointer(&format!("/master/{k}")) else { continue };
        let c = &mut r.master[b];
        c.ext_source = x.get("source").and_then(Value::as_str) == Some("ext");
        c.ext = x.get("ext").and_then(Value::as_str).unwrap_or_default().to_string();
        c.level_db = f(x, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
    }
}
