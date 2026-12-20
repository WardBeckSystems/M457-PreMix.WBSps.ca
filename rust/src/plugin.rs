// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Plugs the PRE-MIXERS rack into the Tap: /api/premix, the devices, the signal path of each output, and the
//! parameters for the registry.
//!
//! Why a separate file: the plugin contract of the Tap (`wbs_plugin`) is one job. Used by: lib.rs (`plug`).

use wbs_plugin::reply::loads_obj;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The PRE-MIXERS plugin. Why: the Tap host routes /api/premix to it.
struct PremixPlugin;

/// The routes and devices of the rack. Why: the Tap host calls these for each request.
impl Plugin for PremixPlugin {
    wbs_plugin::endpoints!();
    /// The plugin name: "premix".
    fn name(&self) -> &'static str {
        "premix"
    }

    /// The M457s and the M457A. Why: GET /api/plugins lists them.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }

    /// Answers GET /api/premix.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        match path {
            "/api/premix" => Some(Ok(json_reply(&crate::status()))),
            _ => None,
        }
    }

    /// Answers POST /api/premix.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        match path {
            "/api/premix" => Some(loads_obj(body).and_then(|d| crate::post(&d)).map(|v| json_reply(&v))),
            _ => None,
        }
    }
}

/// The application, as it declares itself (wbs_plugin::shape). Why: the pre-mixers make these flows.
static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "PREMIX", model: "M457", domain: wbs_plugin::shape::Domain::Mixers, flows: &["wbs-premix-"] };
/// The application, as it declares itself (wbs_plugin::shape). Why: the master modules make the bucket's outputs (the longer prefix wins).
static MASTER: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "PREMIX MASTER", model: "M457A", domain: wbs_plugin::shape::Domain::Mixers, flows: &["wbs-premix-master-"] };

/// Plugs the pre-mixers into the host, and starts them 3 s later.
///
/// Why: the Tap calls each plugin at the start. The rack must wait until the MXL engine is up.
pub fn plug() {
    wbs_plugin::register(&PremixPlugin);
    wbs_plugin::path::provide(hop);
    wbs_plugin::shape::declare(&APP);
    wbs_plugin::shape::declare(&MASTER);
    wbs_plugin::params::declare(params());
    // The rack receives and transmits when the MXL engine is up.
    wbs_plugin::spawn_named("premix-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the signal path of an output of the rack (wbs_plugin::path): the inputs that each bus adds, and their settings.
///
/// Why: the path view of the XTM explains where each flow comes from.
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    if !flow.starts_with("wbs-premix-") {
        return None;
    }
    hop_in(&crate::status(), flow)
}

/// Gives the hop of `flow` from the state `st` (the GET /api/premix answer). Why: `hop` reads the live rack, the
/// tests a rack of their own.
fn hop_in(st: &serde_json::Value, flow: &str) -> Option<wbs_plugin::path::Hop> {
    use wbs_plugin::path::Hop;
    let db = |v: &serde_json::Value| format!("{:+.1} dB", v.as_f64().unwrap_or(0.0));
    for (id, m) in st["mixers"].as_object()? {
        for bus in ["a", "b"] {
            if crate::out_id(id, bus) != flow {
                continue;
            }
            let mut h = Hop::new();
            let mut on = Vec::new();
            for (k, i) in m["inputs"].as_array()?.iter().enumerate() {
                let f = i["flow"].as_str().unwrap_or("");
                if f.is_empty() || !i[bus].as_bool().unwrap_or(false) {
                    continue;
                }
                h = h.flow(f);
                on.push(format!("INPUT {} SENSITIVITY {} MIXER LEVEL {}", k + 1, db(&i["sens_db"]), db(&i["level_db"])));
            }
            let what = if on.is_empty() { "no input assigned".to_string() } else { on.join(", ") };
            let h = h.step(format!("{id} 4x2 Pre-Mixer: {what}, summed onto bus {}", bus.to_uppercase()));
            // No input assigned: the bus waits for one by design (idle on the signal map, XTM #25).
            return Some(if on.is_empty() { h.idle() } else { h });
        }
    }
    for bus in ["a", "b"] {
        if crate::master_id(bus) != flow {
            continue;
        }
        let c = &st["master"][bus];
        let b = bus.to_uppercase();
        let lvl = db(&c["level_db"]);
        return Some(if c["source"] == "ext" {
            Hop::new().flow(c["ext"].as_str().unwrap_or("")).step(format!("M457A Pre-Mixer Master {b}: EXTERNAL input, MASTER LEVEL {lvl}"))
        } else {
            Hop::new()
                .flow(crate::out_id("M457", bus))
                .flow(crate::out_id("M457.2", bus))
                .step(format!("M457A Pre-Mixer Master {b}: MIX of the two M457 bus {b}s, MASTER LEVEL {lvl}"))
        });
    }
    None
}

/// Gives the parameters of the PRE-MIX rack for the registry (wbs_plugin::params): the four inputs of each M457
/// (premix/<m457|m457-2>/<n>/…) and the two channels of the M457A master (premix/master/<a|b>/…).
///
/// Why: IS-07, IS-12, the API card and LOGIC read and set the rack through these parameters.
pub fn params() -> Vec<wbs_plugin::params::Param> {
    use wbs_plugin::params::Param;
    const M: &str = "premix";
    const A: &str = "/api/premix";
    let (s, l) = (crate::SENS_RANGE, crate::LEVEL_RANGE);
    let mut v = Vec::new();
    for id in crate::MIXERS {
        let key = id.to_lowercase().replace('.', "-");
        for n in 1..=4 {
            let (p, lb, r) = (format!("premix/{key}/{n}"), format!("{id} INPUT {n}"), format!("/mixers/{id}/inputs/{}", n - 1));
            let b = |k: &str| format!(r#"{{"id": "{id}", "input": {n}, "{k}": $v}}"#);
            v.push(Param::number(M, format!("{p}/sens"), format!("{lb} · SENSITIVITY"), s[0], s[1], "dB", 0.1).read(A, format!("{r}/sens_db")).write(A, b("sens_db")));
            v.push(Param::number(M, format!("{p}/level"), format!("{lb} · LEVEL"), l[0], l[1], "dB", 0.1).read(A, format!("{r}/level_db")).write(A, b("level_db")).on_air());
            v.push(Param::boolean(M, format!("{p}/a"), format!("{lb} · A")).read(A, format!("{r}/a")).write(A, b("a")).on_air());
            v.push(Param::boolean(M, format!("{p}/b"), format!("{lb} · B")).read(A, format!("{r}/b")).write(A, b("b")).on_air());
            v.push(Param::text(M, format!("{p}/input"), format!("{lb} · SOURCE")).read(A, format!("{r}/flow")).write(A, b("flow")).on_air());
        }
    }
    for ch in ["a", "b"] {
        let (p, lb, r) = (format!("premix/master/{ch}"), format!("M457A MASTER {}", ch.to_uppercase()), format!("/master/{ch}"));
        let b = |k: &str| format!(r#"{{"id": "M457A", "ch": "{ch}", "{k}": $v}}"#);
        v.push(Param::options(M, format!("{p}/source"), format!("{lb} · SOURCE"), &["mix", "ext"]).read(A, format!("{r}/source")).write(A, b("source")).on_air());
        v.push(Param::text(M, format!("{p}/ext"), format!("{lb} · EXT")).read(A, format!("{r}/ext")).write(A, b("ext")).on_air());
        v.push(Param::number(M, format!("{p}/level"), format!("{lb} · LEVEL"), l[0], l[1], "dB", 0.1).read(A, format!("{r}/level_db")).write(A, b("level_db")).on_air());
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let st = crate::status();
        for p in super::params() {
            let (_, ptr) = p.get.as_ref().unwrap();
            assert!(st.pointer(ptr).is_some(), "{} reads nothing at {ptr}", p.path);
            let probe = match &p.kind {
                wbs_plugin::params::Kind::Enum(o) => serde_json::json!(o[0]),
                wbs_plugin::params::Kind::Text => serde_json::json!(""),
                _ => serde_json::json!(0),
            };
            p.body(&probe).unwrap_or_else(|e| panic!("{e}"));
        }
    }

    /// The path of a bus and of the master follows what is added to the mix and taken from it (the SDP contract,
    /// host/tests/sdp_paths.rs: a=x-wbs-path must change with the mix).
    #[test]
    fn the_path_follows_what_is_added_and_taken() {
        use wbs_plugin::path::Input;
        let mut r = crate::Rack::new();
        let set = |r: &mut crate::Rack, body: serde_json::Value| crate::api::apply(r, crate::body::parse(body.as_object().unwrap()).unwrap());
        let on = |r: &crate::Rack, flow: &str, src: &str| {
            let st = serde_json::to_value(crate::api::reply(r)).unwrap();
            let h = super::hop_in(&st, flow).unwrap();
            (h.inputs.contains(&Input::Flow(src.into())), format!("{h:?}"))
        };
        let bus_b = crate::out_id("M457", "b");
        set(&mut r, serde_json::json!({"id": "M457", "input": 2, "flow": "in-2"}));
        let (has, w) = on(&r, &bus_b, "in-2");
        assert!(!has && w.contains("no input assigned"), "INPUT 2 on bus A only, not yet on B: {w}");
        // added to bus B
        set(&mut r, serde_json::json!({"id": "M457", "input": 2, "b": true}));
        let (has, w) = on(&r, &bus_b, "in-2");
        assert!(has && w.contains("INPUT 2"), "added to bus B: {w}");
        // taken from bus B
        set(&mut r, serde_json::json!({"id": "M457", "input": 2, "b": false}));
        let (has, w) = on(&r, &bus_b, "in-2");
        assert!(!has && !w.contains("INPUT 2"), "taken from bus B: {w}");
        // the master: MIX of the buses, then an EXTERNAL line, then MIX again
        let m = crate::master_id("a");
        assert!(on(&r, &m, &crate::out_id("M457", "a")).0, "MASTER A mixes the M457 bus A");
        set(&mut r, serde_json::json!({"id": "M457A", "ch": "a", "source": "ext", "ext": "line-1"}));
        let (has, w) = on(&r, &m, "line-1");
        assert!(has && w.contains("EXTERNAL") && !on(&r, &m, &crate::out_id("M457", "a")).0, "EXTERNAL in: {w}");
        set(&mut r, serde_json::json!({"id": "M457A", "ch": "a", "source": "mix"}));
        let (has, w) = on(&r, &m, "line-1");
        assert!(!has && w.contains("MIX"), "EXTERNAL taken out: {w}");
    }

    #[test]
    fn the_app_declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        wbs_plugin::shape::declare(&super::MASTER);
        let a = wbs_plugin::shape::app_of("wbs-premix-m457-2-a").unwrap();
        assert_eq!((a.name, a.domain.name()), ("PREMIX", "MIXERS"), "wbs-premix-m457-2-a");
        let a = wbs_plugin::shape::app_of("wbs-premix-master-b").unwrap();
        assert_eq!((a.name, a.domain.name()), ("PREMIX MASTER", "MIXERS"), "wbs-premix-master-b");
    }
}
