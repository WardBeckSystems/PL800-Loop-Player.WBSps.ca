// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The disk side of the PL800s: the library folder, its scan, and the rows and LOOP keys in loops.json.
//!
//! Why a separate file: the files on the disk are one job. Used by: lib.rs (`state`, `library_dir`), api.rs.

use crate::multi::FILES;
use crate::{decode, samples, LibraryItem, Player, State, MODULE_COUNT};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Gives the library folder: WBS_LOOPS_DIR, else ~/Music/Loops.
///
/// Why: the user puts the loop files in one folder. WBS_LOOPS_DIR lets a test or a second install use another one.
pub fn library_folder() -> PathBuf {
    if let Some(folder) = std::env::var_os("WBS_LOOPS_DIR") {
        return PathBuf::from(folder);
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    home.join("Music").join("Loops")
}

/// Gives the path of loops.json, next to the log of the Tap. Why: the rows stay with the other Tap state.
fn save_path() -> PathBuf {
    wbs_log::log_path().with_file_name("loops.json")
}

/// Lists each audio file in `dir` and its subfolders, sorted by path (case ignored). Makes `dir` if it is not there.
///
/// Why: the rows pick from these files. It opens each file for its length and width, so call it without the lock.
pub(crate) fn scan(folder: &Path) -> Vec<LibraryItem> {
    /// Adds the audio files under `d` to `out`, with paths relative to `root`.
    fn walk(root: &Path, folder: &Path, out: &mut Vec<LibraryItem>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| decode::EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())) {
                let relative = path.strip_prefix(root).unwrap_or(&path).components().map(|component| component.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
                let (seconds, channel_count) = decode::length_and_channels(&path);
                out.push(LibraryItem { seconds, channel_count, path: relative, name });
            }
        }
    }
    let _ = std::fs::create_dir_all(folder);
    let mut out = Vec::new();
    walk(folder, folder, &mut out);
    out.sort_by(|first, second| first.path.to_lowercase().cmp(&second.path.to_lowercase()));
    out
}

/// Reads the library and loops.json into a new state (nothing plays). Why: the first `state()` call.
pub(crate) fn load() -> State {
    let folder = library_folder();
    samples::seed(&folder);
    let library = scan(&folder);
    let saved = std::fs::read_to_string(save_path()).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or(Value::Null);
    let mut mods: [Player; MODULE_COUNT] = Default::default();
    for (player, saved_module) in mods.iter_mut().zip(saved.get("modules").and_then(Value::as_array).into_iter().flatten()) {
        player.looped = saved_module.get("loop").and_then(Value::as_bool).unwrap_or(true);
        for (row, track) in player.rows.iter_mut().zip(saved_module.get("tracks").and_then(Value::as_array).into_iter().flatten()).take(FILES) {
            row.track = track.as_str().unwrap_or("").to_string();
        }
    }
    // PL800 1 and 2 with nothing picked: the counting voices, looping and playing (samples.rs)
    let mut autoplay = [false; MODULE_COUNT];
    for set_index in 0..samples::SETS.len().min(MODULE_COUNT) {
        if mods[set_index].rows.iter().all(|row| row.track.is_empty()) {
            for (row, path) in mods[set_index].rows.iter_mut().zip(samples::set_paths(set_index)) {
                if library.iter().any(|item| item.path == path) {
                    row.track = path;
                }
            }
            mods[set_index].looped = true;
            autoplay[set_index] = true;
        }
    }
    State { library_folder: folder, library, players: mods, error: String::new(), autoplay }
}

/// Writes the rows and LOOP keys of every PL800 to loops.json.
///
/// Why: a group set up before a show must come back after a restart of the Tap.
pub(crate) fn save(state_now: &State) {
    let modules: Vec<Value> = state_now.players.iter().map(|player| json!({"loop": player.looped, "tracks": player.rows.iter().map(|row| row.track.clone()).collect::<Vec<_>>()})).collect();
    let path = save_path();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(error) = std::fs::write(&path, json!({"modules": modules}).to_string()) {
        wbs_log::warn("loops", &format!("{}: {error}", path.display()));
    }
}

impl State {
    /// Makes a state with no library. It reads nothing from the disk. Why: `devices()` answers fast before the scan.
    pub(crate) fn empty() -> State {
        State { library_folder: PathBuf::new(), library: Vec::new(), players: Default::default(), error: String::new(), autoplay: [false; MODULE_COUNT] }
    }
}
