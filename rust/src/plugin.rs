// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Plugs the PL800s into the Tap: /api/loops, the devices, the signal path of each PL800 flow, and the parameters
//! for the registry.
//!
//! Why a separate file: the plugin contract of the Tap (`wbs_plugin`) is one job. Used by: lib.rs (`plug`).

use wbs_plugin::reply::loads_obj;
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
            "/api/loops" => Some(loads_obj(body).and_then(|d| crate::post(&d)).map(|v| json_reply(&v))),
            _ => None,
        }
    }
}

/// The application, as it declares itself (wbs_plugin::shape). Why: the PL800 loop players make these flows.
static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "LOOPS", model: "PL800", domain: wbs_plugin::shape::Domain::Playout, flows: &["wbs-loops-pl800-"] };

/// Plugs the loop players into the host, and starts them 3 s later.
///
/// Why: the Tap calls each plugin at the start. The players must wait until the MXL engine is up.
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

/// Gives the signal path of a PL800 flow: its files, started on one TAI sample. Its origin is the loop library.
///
/// Why: the path view and the signal map of the XTM explain where each flow comes from.
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    let n: usize = flow.strip_prefix("wbs-loops-pl800-")?.parse().ok()?;
    (1..=crate::MODS).contains(&n).then(|| hop_of(&crate::state(), n - 1))
}

/// Gives the hop of PL800 `m` (0-based) from state `s`: the files on its rows now (and the flow channels each takes
/// once decoded) are in its step, so the path (and the SDP that prints it) changes when a row is filled or emptied.
///
/// Why: `hop` and the test (host/tests/sdp_paths.rs, the SDP contract) use it.
fn hop_of(s: &crate::State, m: usize) -> wbs_plugin::path::Hop {
    let n = m + 1;
    let p = &s.mods[m];
    let lay = p.group.layout();
    let rows: Vec<String> = (0..crate::multi::FILES)
        .filter(|&f| !p.rows[f].track.is_empty())
        .map(|f| match lay[f] {
            (first, count) if count > 0 => format!("ROW {} {} on ch {}-{}", f + 1, p.rows[f].track, first + 1, first + count),
            _ => format!("ROW {} {}", f + 1, p.rows[f].track),
        })
        .collect();
    let held = if rows.is_empty() { "no file picked".to_string() } else { rows.join(", ") };
    wbs_plugin::path::Hop::new().origin(format!("loop: PL800 {n}")).step(format!("PL800 #{n} multi-track loop player: up to eight files off the loop library ({held}), started on one TAI sample, their channels one after another, 16 channels 48 kHz"))
}

/// Gives the parameters of the PL800s for the registry: for each, PLAYING and LOOP, the keys that change them, and the
/// track of each row.
///
/// Why: IS-07, IS-12, the API card and LOGIC read and set the players through these parameters.
pub fn params() -> Vec<wbs_plugin::params::Param> {
    use wbs_plugin::params::Param;
    const M: &str = "loops";
    const A: &str = "/api/loops";
    let mut v = Vec::new();
    for m in 0..crate::MODS {
        let (p, l, r) = (format!("loops/{}", m + 1), format!("PL800 {}", m + 1), format!("/modules/{m}"));
        v.push(Param::boolean(M, format!("{p}/playing"), format!("{l} · PLAYING")).read(A, format!("{r}/playing")));
        v.push(Param::action(M, format!("{p}/play"), format!("{l} · PLAY / STOP")).write(A, format!(r#"{{"play": {m}}}"#)).on_air());
        v.push(Param::boolean(M, format!("{p}/loop"), format!("{l} · LOOP")).read(A, format!("{r}/loop")));
        v.push(Param::action(M, format!("{p}/loop/toggle"), format!("{l} · LOOP KEY")).write(A, format!(r#"{{"loop": {m}}}"#)));
        for f in 0..crate::multi::FILES {
            v.push(Param::text(M, format!("{p}/{}/track", f + 1), format!("{l} ROW {} · TRACK", f + 1)).read(A, format!("{r}/files/{f}/name")));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    /// The path of a PL800 flow follows the files on its rows: a file picked shows in it (with its channels), a row
    /// emptied leaves it.
    #[test]
    fn the_path_follows_what_is_added_and_taken() {
        use std::sync::Arc;
        let words = |s: &crate::State| super::hop_of(s, 2).steps.join(" | ");
        let mut s = crate::State::empty();
        let empty = words(&s);
        assert!(empty.contains("no file picked"), "{empty}");
        // row 2 of PL800 3 takes a decoded 6-channel bed (no disk: as the decoder leaves it)
        s.mods[2].rows[1].track = "Beds/crowd51.wav".into();
        s.mods[2].group.files[1] = Some(Arc::new(crate::multi::Wide { data: vec![vec![0.0; 480]; 6] }));
        let added = words(&s);
        assert!(added.contains("ROW 2 Beds/crowd51.wav on ch 1-6"), "{added}");
        // a second file goes after it
        s.mods[2].rows[3].track = "Beds/stem.wav".into();
        s.mods[2].group.files[3] = Some(Arc::new(crate::multi::Wide { data: vec![vec![0.0; 480]; 2] }));
        assert!(words(&s).contains("ROW 4 Beds/stem.wav on ch 7-8"), "{}", words(&s));
        // … and both are taken off again
        for f in [1, 3] {
            s.mods[2].rows[f] = Default::default();
            s.mods[2].group.files[f] = None;
        }
        assert_eq!(words(&s), empty);
        assert!(super::hop("wbs-loops-pl800-3").is_some() && super::hop("wbs-loops-pl800-6").is_none());
    }

    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let st = crate::status();
        for p in super::params() {
            if let Some((_, ptr)) = &p.get {
                assert!(st.pointer(ptr).is_some(), "{} reads nothing at {ptr}", p.path);
            }
            if p.set.is_some() {
                p.body(&serde_json::Value::Null).unwrap_or_else(|e| panic!("{e}"));
            }
        }
    }

    #[test]
    fn the_app_declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        let a = wbs_plugin::shape::app_of("wbs-loops-pl800-5").unwrap();
        assert_eq!((a.name, a.domain.name()), ("LOOPS", "PLAYOUT"), "wbs-loops-pl800-5");
    }
}
