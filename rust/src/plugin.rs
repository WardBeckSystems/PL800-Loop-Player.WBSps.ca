// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Plugs the PL800s into the Tap: /api/loops, the devices, the signal path of each PL800 flow, and the parameters
//! for the registry.
//!
//! Why a separate file: the plugin contract of the Tap (`wbs_plugin`) is one job. Used by: lib.rs (`plug`).

use wbs_plugin::reply::loads_object;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The PL800 plugin. Why: the Tap host routes /api/loops to it.
struct LoopsPlugin;

/// The routes and devices of the PL800s. Why: the Tap host calls these for each request.
impl Plugin for LoopsPlugin {
    wbs_plugin::endpoints!();
    /// The plugin name: "loops".
    fn name(&self) -> &'static str {
        "loops"
    }

    /// The five PL800s. Why: GET /api/plugins lists them.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }

    /// Answers GET /api/loops.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        match path {
            "/api/loops" => Some(Ok(json_reply(&crate::status()))),
            _ => None,
        }
    }

    /// Answers POST /api/loops.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        match path {
            "/api/loops" => Some(loads_object(body).and_then(|body_fields| crate::post(&body_fields)).map(|reply| json_reply(&reply))),
            _ => None,
        }
    }
}

/// The application, as it declares itself (wbs_plugin::shape). Why: the PL800 loop players make these flows.
static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "LOOPS", model: "PL800", domain: wbs_plugin::shape::Domain::Playout, flows: &["wbs-loops-pl800-"] };

/// Plugs the loop players into the host, and starts them 3 s later.
///
/// Why: the Tap calls each plugin at the start. The players must wait until the MXL (Media eXchange Layer) engine is up.
pub fn plug() {
    wbs_plugin::register(&LoopsPlugin);
    wbs_plugin::path::provide(hop);
    wbs_plugin::shape::declare(&APP);
    wbs_plugin::params::declare(params());
    wbs_plugin::spawn_named("loops-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the signal path of a PL800 flow: its files, started on one TAI (International Atomic Time) sample. Its origin is the loop library.
///
/// Why: the path view and the signal map of the XTM (Ward-Beck XTM console) explain where each flow comes from.
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    let number: usize = flow.strip_prefix("wbs-loops-pl800-")?.parse().ok()?;
    (1..=crate::MODULE_COUNT).contains(&number).then(|| hop_of(&crate::state(), number - 1))
}

/// Gives the hop of PL800 `module_index` (0-based) from `state_now`: the files on its rows now (and the flow channels each takes
/// once decoded) are in its step, so the path (and the SDP (Session Description Protocol) that prints it) changes when a row is filled or emptied.
///
/// Why: `hop` and the test (host/tests/sdp_paths.rs, the SDP contract) use it.
fn hop_of(state_now: &crate::State, module_index: usize) -> wbs_plugin::path::Hop {
    let number = module_index + 1;
    let player = &state_now.players[module_index];
    let layout = player.group.layout();
    let references = &state_now.references;
    let rows: Vec<String> = (0..crate::multi::FILES)
        .filter(|&row_index| !player.rows[row_index].track.is_empty())
        .map(|row_index| match layout[row_index] {
            (first, count) if count > 0 => format!("ROW {} {} on ch {}-{}", row_index + 1, references.shown(&player.rows[row_index].track), first + 1, first + count),
            _ => format!("ROW {} {}", row_index + 1, references.shown(&player.rows[row_index].track)),
        })
        .collect();
    let held = if rows.is_empty() { "no file picked".to_string() } else { rows.join(", ") };
    wbs_plugin::path::Hop::new().origin(format!("loop: PL800 {number}")).step(format!("PL800 #{number} multi-track loop player: up to eight files off the loop library ({held}), started on one TAI sample, their channels one after another, 16 channels 48 kHz"))
}

/// Gives the parameters of the PL800s for the registry: for each, PLAYING and LOOP, the keys that change them, and the
/// track of each row.
///
/// Why: IS-07, IS-12, the API (Application Programming Interface) card and LOGIC read and set the players through these parameters.
pub fn params() -> Vec<wbs_plugin::params::Parameter> {
    use wbs_plugin::params::Parameter;
    const MODULE_NAME: &str = "loops";
    const ROUTE: &str = "/api/loops";
    let mut parameters = Vec::new();
    for module_index in 0..crate::MODULE_COUNT {
        let (path_prefix, label_prefix, status_prefix) = (format!("loops/{}", module_index + 1), format!("PL800 {}", module_index + 1), format!("/modules/{module_index}"));
        parameters.push(Parameter::boolean(MODULE_NAME, format!("{path_prefix}/playing"), format!("{label_prefix} · PLAYING")).read(ROUTE, format!("{status_prefix}/playing")));
        parameters.push(Parameter::action(MODULE_NAME, format!("{path_prefix}/play"), format!("{label_prefix} · PLAY / STOP")).write(ROUTE, format!(r#"{{"play": {module_index}}}"#)).on_air());
        parameters.push(Parameter::boolean(MODULE_NAME, format!("{path_prefix}/loop"), format!("{label_prefix} · LOOP")).read(ROUTE, format!("{status_prefix}/loop")));
        parameters.push(Parameter::action(MODULE_NAME, format!("{path_prefix}/loop/toggle"), format!("{label_prefix} · LOOP KEY")).write(ROUTE, format!(r#"{{"loop": {module_index}}}"#)));
        for row_index in 0..crate::multi::FILES {
            parameters.push(Parameter::text(MODULE_NAME, format!("{path_prefix}/{}/track", row_index + 1), format!("{label_prefix} ROW {} · TRACK", row_index + 1)).read(ROUTE, format!("{status_prefix}/files/{row_index}/name")));
        }
    }
    parameters
}

#[cfg(test)]
mod tests {
    /// The path of a PL800 flow follows the files on its rows: a file picked shows in it (with its channels), a row
    /// emptied leaves it.
    #[test]
    fn the_path_follows_what_is_added_and_taken() {
        use std::sync::Arc;
        let words = |state_now: &crate::State| super::hop_of(state_now, 2).steps.join(" | ");
        let mut state_now = crate::State::empty();
        let empty = words(&state_now);
        assert!(empty.contains("no file picked"), "{empty}");
        // row 2 of PL800 3 takes a decoded 6-channel bed (no disk: as the decoder leaves it)
        state_now.players[2].rows[1].track = "Beds/crowd51.wav".into();
        state_now.players[2].group.files[1] = Some(Arc::new(crate::multi::Wide { data: vec![vec![0.0; 480]; 6] }));
        let added = words(&state_now);
        assert!(added.contains("ROW 2 Beds/crowd51.wav on ch 1-6"), "{added}");
        // a second file goes after it
        state_now.players[2].rows[3].track = "Beds/stem.wav".into();
        state_now.players[2].group.files[3] = Some(Arc::new(crate::multi::Wide { data: vec![vec![0.0; 480]; 2] }));
        assert!(words(&state_now).contains("ROW 4 Beds/stem.wav on ch 7-8"), "{}", words(&state_now));
        // … and both are taken off again
        for row_index in [1, 3] {
            state_now.players[2].rows[row_index] = Default::default();
            state_now.players[2].group.files[row_index] = None;
        }
        assert_eq!(words(&state_now), empty);
        assert!(super::hop("wbs-loops-pl800-3").is_some() && super::hop("wbs-loops-pl800-6").is_none());
    }

    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let status = crate::status();
        for parameter in super::params() {
            if let Some((_, pointer)) = &parameter.get {
                assert!(status.pointer(pointer).is_some(), "{} reads nothing at {pointer}", parameter.path);
            }
            if parameter.set.is_some() {
                parameter.body(&serde_json::Value::Null).unwrap_or_else(|error| panic!("{error}"));
            }
        }
    }

    #[test]
    fn the_app_declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        let app = wbs_plugin::shape::app_of("wbs-loops-pl800-5").unwrap();
        assert_eq!((app.name, app.domain.name()), ("LOOPS", "PLAYOUT"), "wbs-loops-pl800-5");
    }
}
