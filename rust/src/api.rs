// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API of the PL800s: GET and POST /api/loops, and the devices list (GET /api/plugins).
//!
//! Why a separate file: the API reads and changes the state, but does not play audio itself.
//! Used by: lib.rs (re-exports `status`, `post`, `devices`), plugin.rs.

use crate::multi::FILES;
use crate::player::{lay, now_sample, STARTED};
use crate::store::{save, scan};
use crate::{flow_id, state, State, MODS, SR, STATE};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::atomic::Ordering;

/// How far ahead of now a PLAY starts the group, in samples (50 ms). Why: the write loop's next block must still be
/// before the start sample, so the first sample of every file is written, none cut.
const LEAD: u64 = SR / 20;

/// Gives the state for GET /api/loops.
///
/// Why: the PL800 faces of the XTM draw from this answer, and each POST answers with it.
pub fn status() -> Value {
    status_at(&state(), now_sample())
}

/// Gives the state of `s` at TAI sample `now`. Why: `status` and the tests.
fn status_at(s: &State, now: u64) -> Value {
    let name_of = |p: &str| s.library.iter().find(|i| i.path == p).map(|i| i.name.clone()).unwrap_or_else(|| Path::new(p).file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default());
    let lib = |p: &str| s.library.iter().find(|i| i.path == p).map(|i| (i.secs, i.ch)).unwrap_or((0.0, 0));
    let modules: Vec<Value> = s
        .mods
        .iter()
        .enumerate()
        .map(|(m, p)| {
            let lay = p.group.layout();
            let files: Vec<Value> = (0..FILES)
                .map(|f| {
                    let r = &p.rows[f];
                    let w = p.group.files[f].as_ref();
                    let (secs, ch) = w.map(|w| (w.frames() as f64 / SR as f64, w.ch())).unwrap_or_else(|| lib(&r.track));
                    json!({
                        "track": r.track, "name": if r.track.is_empty() { String::new() } else { name_of(&r.track) },
                        "ch": ch, "first": lay[f].0 + 1, "count": lay[f].1, "secs": secs, "ready": w.is_some(), "error": r.error,
                    })
                })
                .collect();
            json!({
                "flow": flow_id(m), "playing": p.group.playing(now), "loop": p.looped,
                "pos_s": p.group.position(now).map_or(0.0, |x| x as f64 / SR as f64),
                "secs": p.group.longest() as f64 / SR as f64, "files": files,
            })
        })
        .collect();
    json!({
        "running": STARTED.load(Ordering::Acquire),
        "dir": s.dir.to_string_lossy(),
        "library": s.library.iter().map(|i| json!({"path": i.path, "name": i.name, "secs": i.secs, "ch": i.ch})).collect::<Vec<_>>(),
        "modules": modules,
        "error": s.error,
    })
}

/// Gives the devices (GET /api/plugins): PL800 1 … 5. Why: the Tap lists each device of each plugin; fast, no scan.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let running = STARTED.load(Ordering::Acquire);
    match STATE.get() {
        Some(m) => devices_of(&m.lock().unwrap_or_else(|e| e.into_inner()), running),
        None => devices_of(&State::empty(), false),
    }
}

/// Makes the devices list from state `s`. Why: `devices` and the test use it.
fn devices_of(s: &State, running: bool) -> Vec<wbs_plugin::Device> {
    use wbs_plugin::Device;
    s.mods
        .iter()
        .enumerate()
        .map(|(m, p)| Device {
            id: format!("pl800-{}", m + 1),
            label: format!("PL800 {}", m + 1),
            kind: "player".into(),
            on: running && p.group.start.is_some(),
            writes: vec![flow_id(m)],
            endpoints: vec![format!("/api/loops#pl800-{}", m + 1)],
            extra: json!({"loop": p.looped, "tracks": p.rows.iter().map(|r| r.track.clone()).collect::<Vec<_>>()}),
            ..Default::default()
        })
        .collect()
}

/// Reads a PL800 number and checks its range. Why: play, stop and loop name a PL800 this way.
fn module(v: &Value) -> Result<usize, String> {
    let m = v.as_u64().ok_or("a PL800 (0-based)")? as usize;
    if m >= MODS {
        return Err(format!("no PL800 {m}: 0-{}", MODS - 1));
    }
    Ok(m)
}

/// Does one POST /api/loops: each key of the body that it knows, in a fixed order. Gives the new state, or the first
/// error.
///
/// Why: each key and pick on the PL800 faces comes here. Rows and LOOP keys are saved at once.
pub fn post(d: &Map<String, Value>) -> Result<Value, String> {
    if d.get("rescan").and_then(Value::as_bool) == Some(true) {
        let dir = state().dir.clone();
        let lib = scan(&dir); // outside the lock: it opens every file
        let mut s = state();
        s.library = lib;
        lay(&mut s);
    }
    let mut s = state();
    let now = now_sample();
    post_at(&mut s, d, now)?;
    Ok(status_at(&s, now))
}

/// Does the changes of `d` on `s` at TAI sample `now`. Why: `post` and the tests (no clock, no disk for the keys).
fn post_at(s: &mut State, d: &Map<String, Value>, now: u64) -> Result<(), String> {
    let mut changed = false;
    if let Some(v) = d.get("assign") {
        let a = v.as_array().filter(|a| a.len() == 2).ok_or("assign: [PL800, row]")?;
        let m = module(&a[0])?;
        let f = a[1].as_u64().filter(|f| (*f as usize) < FILES).ok_or("assign: a row 0-7")? as usize;
        let t = d.get("track").and_then(Value::as_str).ok_or("track: a library path (\"\" empties the row)")?.to_string();
        if !t.is_empty() && !s.library.iter().any(|i| i.path == t) {
            return Err(format!("{t} is not in the library"));
        }
        let p = &mut s.mods[m];
        if p.rows[f].track != t {
            p.rows[f] = crate::Row { track: t, error: String::new() };
            p.group.files[f] = None;
            s.autoplay[m] = false;
            lay(s);
            changed = true;
        }
    }
    if let Some(v) = d.get("assign_folder") {
        // a stem set: the folder's files (not its subfolders) in name order, from row f on, as far as the rows go
        let a = v.as_array().filter(|a| a.len() == 2).ok_or("assign_folder: [PL800, row]")?;
        let m = module(&a[0])?;
        let f0 = a[1].as_u64().filter(|f| (*f as usize) < FILES).ok_or("assign_folder: a row 0-7")? as usize;
        let dir = d.get("folder").and_then(Value::as_str).ok_or("folder: a library folder")?.trim_end_matches('/').to_string();
        let files: Vec<String> = s.library.iter().filter(|i| i.path.rsplit_once('/').map(|(p, _)| p) == Some(dir.as_str())).map(|i| i.path.clone()).collect();
        if files.is_empty() {
            return Err(format!("{dir}: no audio file in that folder"));
        }
        let p = &mut s.mods[m];
        for (f, t) in (f0..FILES).zip(files) {
            if p.rows[f].track != t {
                p.rows[f] = crate::Row { track: t, error: String::new() };
                p.group.files[f] = None;
            }
        }
        s.autoplay[m] = false;
        lay(s);
        changed = true;
    }
    if let Some(v) = d.get("loop") {
        let p = &mut s.mods[module(v)?];
        p.looped = !p.looped;
        p.group.set_loop(p.looped, now);
        changed = true;
    }
    if let Some(v) = d.get("stop") {
        s.mods[module(v)?].group.stop();
    }
    if let Some(v) = d.get("play") {
        // one PL800, or several started together on the same TAI sample
        let ms: Vec<usize> = match v.as_array() {
            Some(a) => a.iter().map(module).collect::<Result<_, _>>()?,
            None => vec![module(v)?],
        };
        let all_playing = ms.iter().all(|&m| s.mods[m].group.playing(now));
        for &m in &ms {
            let p = &mut s.mods[m];
            if all_playing {
                p.group.stop();
            } else if p.group.files.iter().all(Option::is_none) {
                return Err(format!("PL800 {}: no file ready: pick files on its rows", m + 1));
            } else {
                p.group.play(now + LEAD, p.looped);
            }
        }
    }
    if changed {
        save(s);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multi::Wide;
    use std::sync::Arc;

    /// Gives a state with two decoded 8-channel files on PL800 1 (no disk).
    fn two_files() -> State {
        let mut s = State::empty();
        for f in 0..2 {
            s.mods[0].rows[f].track = format!("bed{f}.wav");
            s.mods[0].group.files[f] = Some(Arc::new(Wide { data: vec![vec![0.1; 48_000]; 8] }));
        }
        s
    }

    #[test]
    fn play_starts_the_group_ahead_together_and_again_stops_it() {
        let mut s = two_files();
        let mut d = Map::new();
        d.insert("play".into(), json!([0]));
        post_at(&mut s, &d, 1_000_000).unwrap();
        assert_eq!(s.mods[0].group.start, Some(1_000_000 + LEAD));
        let st = status_at(&s, 1_000_000 + LEAD + 72_000);
        assert_eq!(st["modules"][0]["playing"], true);
        assert_eq!(st["modules"][0]["pos_s"], 0.5);
        assert_eq!(st["modules"][0]["files"][1]["first"], 9);
        assert_eq!(st["modules"][0]["files"][1]["count"], 8);
        post_at(&mut s, &d, 1_100_000).unwrap();
        assert_eq!(s.mods[0].group.start, None);
        // an empty PL800 refuses PLAY
        d.insert("play".into(), json!(1));
        assert!(post_at(&mut s, &d, 0).is_err());
        d.insert("play".into(), json!(9));
        assert!(post_at(&mut s, &d, 0).is_err());
    }

    #[test]
    fn a_folder_fills_the_rows_from_the_one_picked_in_name_order() {
        let mut s = State::empty();
        for n in ["Stems/b.wav", "Stems/a.wav", "Stems/sub/c.wav", "Other/d.wav"] {
            s.library.push(crate::LibItem { path: n.into(), name: n.into(), secs: 1.0, ch: 1 });
        }
        s.library.sort_by(|a, b| a.path.cmp(&b.path));
        let mut d = Map::new();
        d.insert("assign_folder".into(), json!([1, 6]));
        d.insert("folder".into(), json!("Stems"));
        post_at(&mut s, &d, 0).unwrap();
        let rows: Vec<&str> = s.mods[1].rows.iter().map(|r| r.track.as_str()).collect();
        assert_eq!(rows, ["", "", "", "", "", "", "Stems/a.wav", "Stems/b.wav"]);
        d.insert("folder".into(), json!("Nothing"));
        assert!(post_at(&mut s, &d, 0).is_err());
    }

    #[test]
    fn devices_list_five_players() {
        let v = devices_of(&State::empty(), false);
        assert_eq!(v.len(), MODS);
        assert_eq!(v[4].writes, vec!["wbs-loops-pl800-5".to_string()]);
    }
}
