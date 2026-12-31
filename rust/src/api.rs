// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API (Application Programming Interface) of the PL800s: GET and POST /api/loops, and the devices list (GET /api/plugins).
//!
//! Why a separate file: the API reads and changes the state, but does not play audio itself.
//! Used by: lib.rs (re-exports `status`, `post`, `devices`), plugin.rs.

use crate::multi::FILES;
use crate::player::{lay, now_sample, STARTED};
use crate::store::{rename_tracks, save, scan, seek, tracks};
use crate::{flow_id, state, State, MODULE_COUNT, SAMPLES_PER_SECOND, STATE};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use wbs_asset_address::{identity_of, Address};

/// How far ahead of now a PLAY starts the group, in samples (50 milliseconds). Why: the write loop's next block must still be
/// before the start sample, so the first sample of every file is written, none cut.
const LEAD: u64 = SAMPLES_PER_SECOND / 20;

/// Gives the state for GET /api/loops.
///
/// Why: the PL800 faces of the XTM (Ward-Beck XTM console) draw from this answer, and each POST answers with it.
pub fn status() -> Value {
    status_at(&state(), now_sample())
}

/// Gives the state of `s` at TAI (International Atomic Time) sample `now`. Why: `status` and the tests.
fn status_at(state_now: &State, now: u64) -> Value {
    let samples = wbs_samples::tracks();
    // the files of the user, then the sample tracks (stereo) that no file of the user takes the place of
    let library: Vec<Value> = state_now.library.iter().map(|item| json!({"path": item.path, "name": item.name, "secs": item.seconds, "ch": item.channel_count}))
        .chain(samples.iter().filter(|track| !state_now.library.iter().any(|item| item.path == track.path)).map(|track| json!({"path": track.path, "name": track.name, "secs": 0.0, "ch": 2})))
        .collect();
    let name_of = |path: &str| state_now.library.iter().find(|item| item.path == path).map(|item| item.name.clone()).or_else(|| samples.iter().find(|track| track.path == path).map(|track| track.name.clone())).unwrap_or_else(|| Path::new(path).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default());
    let library_entry = |path: &str| state_now.library.iter().find(|item| item.path == path).map(|item| (item.seconds, item.channel_count)).unwrap_or((0.0, 0));
    let modules: Vec<Value> = state_now
        .players
        .iter()
        .enumerate()
        .map(|(module_index, player)| {
            let layout = player.group.layout();
            let files: Vec<Value> = (0..FILES)
                .map(|row_index| {
                    let row = &player.rows[row_index];
                    // A track whose file is not found is shown with the path that it had, and its `error` says so.
                    let track = state_now.references.shown(&row.track);
                    let wide = player.group.files[row_index].as_ref();
                    let (seconds, channel_count) = wide.map(|wide| (wide.frames() as f64 / SAMPLES_PER_SECOND as f64, wide.channel_count())).unwrap_or_else(|| library_entry(track));
                    json!({
                        "track": track, "name": if track.is_empty() { String::new() } else { name_of(track) },
                        "ch": channel_count, "first": layout[row_index].0 + 1, "count": layout[row_index].1, "secs": seconds, "ready": wide.is_some(), "error": row.error,
                    })
                })
                .collect();
            json!({
                "flow": flow_id(module_index), "playing": player.group.playing(now), "loop": player.looped,
                "pos_s": player.group.position(now).map_or(0.0, |position| position as f64 / SAMPLES_PER_SECOND as f64),
                "secs": player.group.longest() as f64 / SAMPLES_PER_SECOND as f64, "files": files,
            })
        })
        .collect();
    json!({
        "running": STARTED.load(Ordering::Acquire),
        "dir": state_now.library_folder.to_string_lossy(),
        "library": library,
        "samples": wbs_samples::status(),
        "modules": modules,
        "error": state_now.error,
    })
}

/// Gives the devices (GET /api/plugins): PL800 1 … 5. Why: the Tap lists each device of each plugin; fast, no scan.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let running = STARTED.load(Ordering::Acquire);
    match STATE.get() {
        Some(locked) => devices_of(&locked.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), running),
        None => devices_of(&State::empty(), false),
    }
}

/// Makes the devices list from state `s`. Why: `devices` and the test use it.
fn devices_of(state_now: &State, running: bool) -> Vec<wbs_plugin::Device> {
    use wbs_plugin::Device;
    state_now.players
        .iter()
        .enumerate()
        .map(|(module_index, player)| Device {
            id: format!("pl800-{}", module_index + 1),
            label: format!("PL800 {}", module_index + 1),
            kind: "player".into(),
            on: running && player.group.start.is_some(),
            writes: vec![flow_id(module_index)],
            endpoints: vec![format!("/api/loops#pl800-{}", module_index + 1)],
            extra: json!({"loop": player.looped, "tracks": player.rows.iter().map(|row| state_now.references.shown(&row.track)).collect::<Vec<_>>()}),
            ..Default::default()
        })
        .collect()
}

/// Reads a PL800 number and checks its range. Why: play, stop and loop name a PL800 this way.
fn module(value: &Value) -> Result<usize, String> {
    let module_index = value.as_u64().ok_or("a PL800 (0-based)")? as usize;
    if module_index >= MODULE_COUNT {
        return Err(format!("no PL800 {module_index}: 0-{}", MODULE_COUNT - 1));
    }
    Ok(module_index)
}

/// Does one POST /api/loops: each key of the body that it knows, in a fixed order. Gives the new state, or the first
/// error.
///
/// Why: each key and pick on the PL800 faces comes here. Rows and LOOP keys are saved at once.
pub fn post(body_fields: &Map<String, Value>) -> Result<Value, String> {
    // the page shows the CARTS rack, or RESCAN: fetch the sample tracks, and try again the rows that did not get theirs
    if body_fields.get("samples").or_else(|| body_fields.get("rescan")).and_then(Value::as_bool) == Some(true) {
        wbs_samples::request();
        let mut state_now = state();
        if state_now.players.iter().flat_map(|player| &player.rows).any(|row| !row.error.is_empty() && wbs_samples::is_sample(&row.track)) {
            lay(&mut state_now);
        }
    }
    if body_fields.get("rescan").and_then(Value::as_bool) == Some(true) {
        let folder = state().library_folder.clone();
        let library = scan(&folder); // outside the lock: it opens every file
        let (mut references, tracks) = {
            let state_now = state();
            (state_now.references.clone(), tracks(&state_now))
        };
        let followed = references.follow(&folder, library.iter().map(|item| item.path.as_str()), tracks.iter().map(String::as_str));
        let mut state_now = state();
        state_now.references.absorb(references, &followed);
        rename_tracks(&mut state_now, &followed);
        state_now.library = library;
        lay(&mut state_now);
        if !followed.is_empty() {
            save(&state_now);
        }
        seek();
    }
    let addresses = picked(body_fields);
    let mut state_now = state();
    let now = now_sample();
    post_at(&mut state_now, body_fields, &addresses, now)?;
    Ok(status_at(&state_now, now))
}

/// The address of each file that a request picks. A file without a UUID (Universally Unique Identifier) has none.
type Addresses = BTreeMap<String, Address>;

/// Gives the files of the library folder `folder` (not its subfolders) in name order.
fn files_of_folder(state_now: &State, folder: &str) -> Vec<String> {
    state_now.library.iter().filter(|item| item.path.rsplit_once('/').map(|(parent, _)| parent) == Some(folder)).map(|item| item.path.clone()).collect()
}

/// Gives the folder that `assign_folder` names. Why: it can end with a slash.
fn folder_of(body_fields: &Map<String, Value>) -> Option<&str> {
    body_fields.get("folder").and_then(Value::as_str).map(|folder| folder.trim_end_matches('/'))
}

/// Reads the address of each file that the request picks. It reads the head of each file, so it has no lock while it does.
fn picked(body_fields: &Map<String, Value>) -> Addresses {
    let (library_folder, mut tracks) = {
        let state_now = state();
        let files = folder_of(body_fields).filter(|_| body_fields.contains_key("assign_folder")).map(|folder| files_of_folder(&state_now, folder));
        (state_now.library_folder.clone(), files.unwrap_or_default())
    };
    tracks.extend(body_fields.get("track").and_then(Value::as_str).filter(|track| !track.is_empty()).map(String::from));
    let address = |track: String| identity_of(&library_folder.join(&track)).filter(|identity| !identity.is_quarantined).map(|identity| (track, identity.address));
    tracks.into_iter().filter_map(address).collect()
}

/// Puts `track` on a row. The other rows keep the file that they mean. Gives false when the row has it already.
fn assign(state_now: &mut State, (module_index, row_index): (usize, usize), track: String, addresses: &Addresses) -> bool {
    if !track.is_empty() {
        let followed = state_now.references.pick(&track, addresses.get(&track).cloned());
        rename_tracks(state_now, &followed);
    }
    let player = &mut state_now.players[module_index];
    let is_new = player.rows[row_index].track != track;
    if is_new {
        player.rows[row_index] = crate::Row { track, error: String::new() };
        player.group.files[row_index] = None;
    }
    is_new
}

/// Does the changes of `d` on `s` at TAI sample `now`. Why: `post` and the tests (no clock, no disk for the keys).
fn post_at(state_now: &mut State, body_fields: &Map<String, Value>, addresses: &Addresses, now: u64) -> Result<(), String> {
    let mut changed = false;
    if let Some(value) = body_fields.get("assign") {
        let pair = value.as_array().filter(|pair| pair.len() == 2).ok_or("assign: [PL800, row]")?;
        let module_index = module(&pair[0])?;
        let row_index = pair[1].as_u64().filter(|row_index| (*row_index as usize) < FILES).ok_or("assign: a row 0-7")? as usize;
        let track = body_fields.get("track").and_then(Value::as_str).ok_or("track: a library path (\"\" empties the row)")?.to_string();
        if !track.is_empty() && !state_now.library.iter().any(|item| item.path == track) && !wbs_samples::tracks().iter().any(|sample| sample.path == track) {
            return Err(format!("{track} is not in the library"));
        }
        if assign(state_now, (module_index, row_index), track, addresses) {
            state_now.autoplay[module_index] = false;
            lay(state_now);
            changed = true;
        }
    }
    if let Some(value) = body_fields.get("assign_folder") {
        // a stem set: the folder's files (not its subfolders) in name order, from row f on, as far as the rows go
        let pair = value.as_array().filter(|pair| pair.len() == 2).ok_or("assign_folder: [PL800, row]")?;
        let module_index = module(&pair[0])?;
        let first_row = pair[1].as_u64().filter(|row_index| (*row_index as usize) < FILES).ok_or("assign_folder: a row 0-7")? as usize;
        let folder = folder_of(body_fields).ok_or("folder: a library folder")?;
        let mut files = files_of_folder(state_now, folder);
        if folder == wbs_samples::FOLDER {
            files.extend(wbs_samples::tracks().into_iter().map(|sample| sample.path).filter(|path| !state_now.library.iter().any(|item| &item.path == path)));
        }
        if files.is_empty() {
            return Err(format!("{folder}: no audio file in that folder"));
        }
        for (row_index, track) in (first_row..FILES).zip(files) {
            assign(state_now, (module_index, row_index), track, addresses);
        }
        state_now.autoplay[module_index] = false;
        lay(state_now);
        changed = true;
    }
    if let Some(value) = body_fields.get("loop") {
        let player = &mut state_now.players[module(value)?];
        player.looped = !player.looped;
        player.group.set_loop(player.looped, now);
        changed = true;
    }
    if let Some(value) = body_fields.get("stop") {
        state_now.players[module(value)?].group.stop();
    }
    if let Some(value) = body_fields.get("play") {
        // one PL800, or several started together on the same TAI sample
        let module_indexes: Vec<usize> = match value.as_array() {
            Some(list) => list.iter().map(module).collect::<Result<_, _>>()?,
            None => vec![module(value)?],
        };
        let all_playing = module_indexes.iter().all(|&module_index| state_now.players[module_index].group.playing(now));
        for &module_index in &module_indexes {
            let player = &mut state_now.players[module_index];
            if all_playing {
                player.group.stop();
            } else if player.group.files.iter().all(Option::is_none) {
                return Err(format!("PL800 {}: no file ready: pick files on its rows", module_index + 1));
            } else {
                player.group.play(now + LEAD, player.looped);
            }
        }
    }
    if changed {
        save(state_now);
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
        let mut state_now = State::empty();
        for row_index in 0..2 {
            state_now.players[0].rows[row_index].track = format!("bed{row_index}.wav");
            state_now.players[0].group.files[row_index] = Some(Arc::new(Wide { data: vec![vec![0.1; 48_000]; 8] }));
        }
        state_now
    }

    #[test]
    fn play_starts_the_group_ahead_together_and_again_stops_it() {
        let mut state_now = two_files();
        let mut body_fields = Map::new();
        body_fields.insert("play".into(), json!([0]));
        post_at(&mut state_now, &body_fields, &Addresses::new(), 1_000_000).unwrap();
        assert_eq!(state_now.players[0].group.start, Some(1_000_000 + LEAD));
        let reply = status_at(&state_now, 1_000_000 + LEAD + 72_000);
        assert_eq!(reply["modules"][0]["playing"], true);
        assert_eq!(reply["modules"][0]["pos_s"], 0.5);
        assert_eq!(reply["modules"][0]["files"][1]["first"], 9);
        assert_eq!(reply["modules"][0]["files"][1]["count"], 8);
        post_at(&mut state_now, &body_fields, &Addresses::new(), 1_100_000).unwrap();
        assert_eq!(state_now.players[0].group.start, None);
        // an empty PL800 refuses PLAY
        body_fields.insert("play".into(), json!(1));
        assert!(post_at(&mut state_now, &body_fields, &Addresses::new(), 0).is_err());
        body_fields.insert("play".into(), json!(9));
        assert!(post_at(&mut state_now, &body_fields, &Addresses::new(), 0).is_err());
    }

    #[test]
    fn a_folder_fills_the_rows_from_the_one_picked_in_name_order() {
        let mut state_now = State::empty();
        for path in ["Stems/b.wav", "Stems/a.wav", "Stems/sub/c.wav", "Other/d.wav"] {
            state_now.library.push(crate::LibraryItem { path: path.into(), name: path.into(), seconds: 1.0, channel_count: 1 });
        }
        state_now.library.sort_by(|first, second| first.path.cmp(&second.path));
        let mut body_fields = Map::new();
        body_fields.insert("assign_folder".into(), json!([1, 6]));
        body_fields.insert("folder".into(), json!("Stems"));
        post_at(&mut state_now, &body_fields, &Addresses::new(), 0).unwrap();
        let rows: Vec<&str> = state_now.players[1].rows.iter().map(|row| row.track.as_str()).collect();
        assert_eq!(rows, ["", "", "", "", "", "", "Stems/a.wav", "Stems/b.wav"]);
        body_fields.insert("folder".into(), json!("Nothing"));
        assert!(post_at(&mut state_now, &body_fields, &Addresses::new(), 0).is_err());
    }

    #[test]
    fn devices_list_five_players() {
        let devices = devices_of(&State::empty(), false);
        assert_eq!(devices.len(), MODULE_COUNT);
        assert_eq!(devices[4].writes, vec!["wbs-loops-pl800-5".to_string()]);
    }
}
