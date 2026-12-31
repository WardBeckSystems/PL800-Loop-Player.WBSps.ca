// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The disk side of the PL800s: the library folder, its scan, and the rows and LOOP keys in loops.json.
//!
//! Why a separate file: the files on the disk are one job. Used by: lib.rs (`state`, `library_dir`), api.rs.

use crate::multi::FILES;
use crate::{decode, samples, LibraryItem, Player, State, MODULE_COUNT};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use wbs_asset_address::{rename, replace_file, Followed, References, Seeker, ASSETS};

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
    load_from(folder, &save_path())
}

/// Reads the library in `folder` and the rows in the file `path`.
///
/// A list that an older Tap saved has only paths. Then the address of each file is put beside them at once, and nothing
/// else in the file changes: so the files are found again when they move before the next change of a row.
pub(crate) fn load_from(folder: PathBuf, path: &Path) -> State {
    let library = scan(&folder);
    let mut references = References::default();
    let mut has_new_addresses = false;
    let mut saved = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or(Value::Null);
    let mut mods: [Player; MODULE_COUNT] = Default::default();
    for (player, saved_module) in mods.iter_mut().zip(saved.get_mut("modules").and_then(Value::as_array_mut).into_iter().flatten()) {
        player.looped = saved_module.get("loop").and_then(Value::as_bool).unwrap_or(true);
        let paths: Vec<String> = saved_module.get("tracks").and_then(Value::as_array).into_iter().flatten().take(FILES).map(|track| track.as_str().unwrap_or("").to_string()).collect();
        let tracks = references.load(&folder, &paths, saved_module.get(ASSETS).unwrap_or(&Value::Null), library.iter().map(|item| item.path.as_str()));
        if let Some(fields) = saved_module.as_object_mut().filter(|fields| !fields.contains_key(ASSETS)) {
            let assets = references.saved(&tracks).1;
            if !assets.is_null() {
                fields.insert(ASSETS.into(), assets);
                has_new_addresses = true;
            }
        }
        for (row, track) in player.rows.iter_mut().zip(tracks) {
            row.track = track;
        }
    }
    if has_new_addresses {
        if let Err(error) = replace_file(path, &saved.to_string()) {
            wbs_log::warn("loops", &error);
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
    State { library_folder: folder, library, players: mods, error: String::new(), autoplay, references }
}

/// The text of loops.json. Each PL800 has its paths, as an older Tap reads them, and the address of each file beside them.
pub(crate) fn text_of(state_now: &State) -> String {
    let module = |player: &Player| {
        let (paths, assets) = state_now.references.saved(&player.rows.iter().map(|row| row.track.clone()).collect::<Vec<_>>());
        json!({"loop": player.looped, "tracks": paths, ASSETS: assets})
    };
    json!({"modules": state_now.players.iter().map(module).collect::<Vec<_>>()}).to_string()
}

/// Writes the rows and LOOP keys of every PL800 to loops.json.
///
/// Why: a group set up before a show must come back after a restart of the Tap.
pub(crate) fn save(state_now: &State) {
    let path = save_path();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(error) = replace_file(&path, &text_of(state_now)) {
        wbs_log::warn("loops", &error);
    }
}

/// Gives the track of every row that has one.
pub(crate) fn tracks(state_now: &State) -> Vec<String> {
    state_now.players.iter().flat_map(|player| &player.rows).filter(|row| !row.track.is_empty()).map(|row| row.track.clone()).collect()
}

/// Gives the rows the new text of each track in `followed`: its file moved, or is not found. A PL800 that plays goes on.
pub(crate) fn rename_tracks(state_now: &mut State, followed: &Followed) {
    for row in state_now.players.iter_mut().flat_map(|player| &mut player.rows) {
        rename(followed, &mut row.track);
    }
}

/// Asks the asset catalogue, on a thread of its own, for the files that are not in the library any more.
pub(crate) fn seek() {
    static SEEKER: Seeker = Seeker::new();
    let list = || {
        let state_now = crate::state();
        Some((state_now.library_folder.clone(), state_now.references.clone(), tracks(&state_now)))
    };
    SEEKER.seek("loops-seek", list, |_, references, followed| {
        let mut state_now = crate::state();
        state_now.references.absorb(references, &followed);
        rename_tracks(&mut state_now, &followed);
        crate::player::lay(&mut state_now);
        if !followed.is_empty() {
            save(&state_now);
        }
    });
}

impl State {
    /// Makes a state with no library. It reads nothing from the disk. Why: `devices()` answers fast before the scan.
    pub(crate) fn empty() -> State {
        State { library_folder: PathBuf::new(), library: Vec::new(), players: Default::default(), error: String::new(), autoplay: [false; MODULE_COUNT], references: References::default() }
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
