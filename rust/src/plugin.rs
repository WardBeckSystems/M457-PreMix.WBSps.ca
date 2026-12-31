// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Plugs the PRE-MIXERS rack into the Tap: /api/premix, the devices, the signal path of each output, and the
//! parameters for the registry.
//!
//! Why a separate file: the plugin contract of the Tap (`wbs_plugin`) is one job. Used by: lib.rs (`plug`).

use wbs_plugin::reply::loads_object;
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
        let mut devices = crate::devices();
        devices.extend(crate::radio::devices());
        devices
    }

    /// Answers GET /api/premix.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        match path {
            "/api/premix" => Some(Ok(json_reply(&crate::status()))),
            "/api/radiomix" => Some(Ok(json_reply(&crate::radio::status_all()))),
            _ => None,
        }
    }

    /// Answers POST /api/premix.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        match path {
            "/api/premix" => Some(loads_object(body).and_then(|object| crate::post(&object)).map(|reply| json_reply(&reply))),
            "/api/radiomix" => Some(loads_object(body).and_then(|object| crate::radio::post(&object)).map(|reply| json_reply(&reply))),
            _ => None,
        }
    }
}

/// The application, as it declares itself (wbs_plugin::shape). Why: the pre-mixers make these flows.
static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "PREMIX", model: "M457", domain: wbs_plugin::shape::Domain::Mixers, flows: &["wbs-premix-"] };
/// The application, as it declares itself (wbs_plugin::shape). Why: the master modules make the bucket's outputs (the longer prefix wins).
static RADIO: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "RADIO MIXER", model: "M450", domain: wbs_plugin::shape::Domain::Mixers, flows: &["wbs-radiomix-"] };
static MASTER: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "PREMIX MASTER", model: "M457A", domain: wbs_plugin::shape::Domain::Mixers, flows: &["wbs-premix-master-"] };

/// Plugs the pre-mixers into the host, and starts them 3 seconds later.
///
/// Why: the Tap calls each plugin at the start. The rack must wait until the MXL (Media eXchange Layer) engine is up.
pub fn plug() {
    wbs_plugin::register(&PremixPlugin);
    wbs_plugin::path::provide(hop);
    wbs_plugin::shape::declare(&APP);
    wbs_plugin::shape::declare(&MASTER);
    wbs_plugin::shape::declare(&RADIO);
    wbs_plugin::params::declare(params());
    // The rack receives and transmits when the MXL engine is up.
    wbs_plugin::spawn_named("premix-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the signal path of an output of the rack (wbs_plugin::path): the inputs that each bus adds, and their settings.
///
/// Why: the path view of the XTM (Ward-Beck XTM console) explains where each flow comes from.
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    if !flow.starts_with("wbs-premix-") {
        return None;
    }
    hop_in(&crate::status(), flow)
}

/// Gives the hop of `flow` from the state `state` (the GET /api/premix answer). Why: `hop` reads the live rack, the
/// tests a rack of their own.
fn hop_in(state: &serde_json::Value, flow: &str) -> Option<wbs_plugin::path::Hop> {
    use wbs_plugin::path::Hop;
    let decibels = |value: &serde_json::Value| format!("{:+.1} dB", value.as_f64().unwrap_or(0.0));
    for (id, mixer) in state["mixers"].as_object()? {
        for bus in ["a", "b"] {
            if crate::out_id(id, bus) != flow {
                continue;
            }
            let mut hop = Hop::new();
            let mut assigned = Vec::new();
            for (input_index, input) in mixer["inputs"].as_array()?.iter().enumerate() {
                let input_flow = input["flow"].as_str().unwrap_or("");
                if input_flow.is_empty() || !input[bus].as_bool().unwrap_or(false) {
                    continue;
                }
                hop = hop.flow(input_flow);
                assigned.push(format!(
                    "INPUT {} SENSITIVITY {} MIXER LEVEL {}",
                    input_index + 1,
                    decibels(&input["sens_db"]),
                    decibels(&input["level_db"])
                ));
            }
            let what = if assigned.is_empty() { "no input assigned".to_string() } else { assigned.join(", ") };
            let hop = hop.step(format!("{id} 4x2 Pre-Mixer: {what}, summed onto bus {}", bus.to_uppercase()));
            // No input assigned: the bus waits for one by design (idle on the signal map, XTM #25).
            return Some(if assigned.is_empty() { hop.idle() } else { hop });
        }
    }
    for bus in ["a", "b"] {
        if crate::master_id(bus) != flow {
            continue;
        }
        let channel = &state["master"][bus];
        let letter = bus.to_uppercase();
        let level = decibels(&channel["level_db"]);
        return Some(if channel["source"] == "ext" {
            Hop::new()
                .flow(channel["ext"].as_str().unwrap_or(""))
                .step(format!("M457A Pre-Mixer Master {letter}: EXTERNAL input, MASTER LEVEL {level}"))
        } else {
            Hop::new()
                .flow(crate::out_id("M457", bus))
                .flow(crate::out_id("M457.2", bus))
                .step(format!("M457A Pre-Mixer Master {letter}: MIX of the two M457 bus {letter}s, MASTER LEVEL {level}"))
        });
    }
    None
}

/// Gives the parameters of the PRE-MIX rack for the registry (wbs_plugin, params.rs): the four inputs of each M457
/// (premix/<m457|m457-2>/<input number>/…) and the two channels of the M457A master (premix/master/<a|b>/…).
///
/// Why: IS-07, IS-12 (the NMOS (Networked Media Open Specifications) event and control interfaces), the API
/// (application programming interface) card and LOGIC read and set the rack through these parameters.
pub fn params() -> Vec<wbs_plugin::params::Parameter> {
    use wbs_plugin::params::Parameter;
    const MODULE: &str = "premix";
    const ENDPOINT: &str = "/api/premix";
    let (sensitivity_range, level_range) = (crate::SENSITIVITY_RANGE, crate::LEVEL_RANGE);
    let mut parameters = Vec::new();
    for id in crate::MIXERS {
        let key = id.to_lowercase().replace('.', "-");
        for input_number in 1..=4 {
            let (path, label, pointer) = (
                format!("premix/{key}/{input_number}"),
                format!("{id} INPUT {input_number}"),
                format!("/mixers/{id}/inputs/{}", input_number - 1),
            );
            let body = |body_key: &str| format!(r#"{{"id": "{id}", "input": {input_number}, "{body_key}": $v}}"#);
            parameters.push(
                Parameter::number(MODULE, format!("{path}/sens"), format!("{label} · SENSITIVITY"), sensitivity_range[0], sensitivity_range[1], "dB", 0.1)
                    .read(ENDPOINT, format!("{pointer}/sens_db"))
                    .write(ENDPOINT, body("sens_db")),
            );
            parameters.push(
                Parameter::number(MODULE, format!("{path}/level"), format!("{label} · LEVEL"), level_range[0], level_range[1], "dB", 0.1)
                    .read(ENDPOINT, format!("{pointer}/level_db"))
                    .write(ENDPOINT, body("level_db"))
                    .on_air(),
            );
            parameters.push(Parameter::boolean(MODULE, format!("{path}/a"), format!("{label} · A")).read(ENDPOINT, format!("{pointer}/a")).write(ENDPOINT, body("a")).on_air());
            parameters.push(Parameter::boolean(MODULE, format!("{path}/b"), format!("{label} · B")).read(ENDPOINT, format!("{pointer}/b")).write(ENDPOINT, body("b")).on_air());
            parameters.push(
                Parameter::text(MODULE, format!("{path}/input"), format!("{label} · SOURCE")).read(ENDPOINT, format!("{pointer}/flow")).write(ENDPOINT, body("flow")).on_air(),
            );
        }
    }
    for channel in ["a", "b"] {
        let (path, label, pointer) = (format!("premix/master/{channel}"), format!("M457A MASTER {}", channel.to_uppercase()), format!("/master/{channel}"));
        let body = |body_key: &str| format!(r#"{{"id": "M457A", "ch": "{channel}", "{body_key}": $v}}"#);
        parameters.push(
            Parameter::options(MODULE, format!("{path}/source"), format!("{label} · SOURCE"), &["mix", "ext"])
                .read(ENDPOINT, format!("{pointer}/source"))
                .write(ENDPOINT, body("source"))
                .on_air(),
        );
        parameters.push(Parameter::text(MODULE, format!("{path}/ext"), format!("{label} · EXT")).read(ENDPOINT, format!("{pointer}/ext")).write(ENDPOINT, body("ext")).on_air());
        parameters.push(
            Parameter::number(MODULE, format!("{path}/level"), format!("{label} · LEVEL"), level_range[0], level_range[1], "dB", 0.1)
                .read(ENDPOINT, format!("{pointer}/level_db"))
                .write(ENDPOINT, body("level_db"))
                .on_air(),
        );
    }
    parameters
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let state = crate::status();
        for parameter in super::params() {
            let (_, pointer) = parameter.get.as_ref().unwrap();
            assert!(state.pointer(pointer).is_some(), "{} reads nothing at {pointer}", parameter.path);
            let probe = match &parameter.kind {
                wbs_plugin::params::Kind::Enum(options) => serde_json::json!(options[0]),
                wbs_plugin::params::Kind::Text => serde_json::json!(""),
                _ => serde_json::json!(0),
            };
            parameter.body(&probe).unwrap_or_else(|body_error| panic!("{body_error}"));
        }
    }

    /// The path of a bus and of the master follows what is added to the mix and taken from it (the SDP (Session
    /// Description Protocol) contract, host/tests/sdp_paths.rs: a=x-wbs-path must change with the mix).
    #[test]
    fn the_path_follows_what_is_added_and_taken() {
        use wbs_plugin::path::Input;
        let mut rack_state = crate::Rack::new();
        let set = |rack_state: &mut crate::Rack, body: serde_json::Value| {
            crate::api::apply(rack_state, crate::body::parse(body.as_object().unwrap()).unwrap())
        };
        let on = |rack_state: &crate::Rack, flow: &str, source: &str| {
            let state = serde_json::to_value(crate::api::reply(rack_state)).unwrap();
            let hop = super::hop_in(&state, flow).unwrap();
            (hop.inputs.contains(&Input::Flow(source.into())), format!("{hop:?}"))
        };
        let first_mixer_second_bus = crate::out_id("M457", "b");
        set(&mut rack_state, serde_json::json!({"id": "M457", "input": 2, "flow": "in-2"}));
        let (has, what) = on(&rack_state, &first_mixer_second_bus, "in-2");
        assert!(!has && what.contains("no input assigned"), "INPUT 2 on bus A only, not yet on B: {what}");
        // added to bus B
        set(&mut rack_state, serde_json::json!({"id": "M457", "input": 2, "b": true}));
        let (has, what) = on(&rack_state, &first_mixer_second_bus, "in-2");
        assert!(has && what.contains("INPUT 2"), "added to bus B: {what}");
        // taken from bus B
        set(&mut rack_state, serde_json::json!({"id": "M457", "input": 2, "b": false}));
        let (has, what) = on(&rack_state, &first_mixer_second_bus, "in-2");
        assert!(!has && !what.contains("INPUT 2"), "taken from bus B: {what}");
        // the master: MIX of the buses, then an EXTERNAL line, then MIX again
        let master_a = crate::master_id("a");
        assert!(on(&rack_state, &master_a, &crate::out_id("M457", "a")).0, "MASTER A mixes the M457 bus A");
        set(&mut rack_state, serde_json::json!({"id": "M457A", "ch": "a", "source": "ext", "ext": "line-1"}));
        let (has, what) = on(&rack_state, &master_a, "line-1");
        assert!(has && what.contains("EXTERNAL") && !on(&rack_state, &master_a, &crate::out_id("M457", "a")).0, "EXTERNAL in: {what}");
        set(&mut rack_state, serde_json::json!({"id": "M457A", "ch": "a", "source": "mix"}));
        let (has, what) = on(&rack_state, &master_a, "line-1");
        assert!(!has && what.contains("MIX"), "EXTERNAL taken out: {what}");
    }

    #[test]
    fn the_app_declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        wbs_plugin::shape::declare(&super::MASTER);
        let application = wbs_plugin::shape::app_of("wbs-premix-m457-2-a").unwrap();
        assert_eq!((application.name, application.domain.name()), ("PREMIX", "MIXERS"), "wbs-premix-m457-2-a");
        let application = wbs_plugin::shape::app_of("wbs-premix-master-b").unwrap();
        assert_eq!((application.name, application.domain.name()), ("PREMIX MASTER", "MIXERS"), "wbs-premix-master-b");
    }
}
