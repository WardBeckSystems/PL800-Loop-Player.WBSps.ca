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

/// Plugs the loop players into the host, and starts them 3 s later.
///
/// Why: the Tap calls each plugin at the start. The players must wait until the MXL engine is up.
pub fn plug() {
    wbs_plugin::register(&LoopsPlugin);
    wbs_plugin::path::provide(hop);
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
    Some(wbs_plugin::path::Hop::new().origin(format!("loop: PL800 {n}")).step(format!("PL800 #{n} multi-track loop player: up to eight files off the loop library, started on one TAI sample, their channels one after another, 16 channels 48 kHz")))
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
}
