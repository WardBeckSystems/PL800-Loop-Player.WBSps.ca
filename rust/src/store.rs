// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The disk side of the PL800s: the library folder, its scan, and the rows and LOOP keys in loops.json.
//!
//! Why a separate file: the files on the disk are one job. Used by: lib.rs (`state`, `library_dir`), api.rs.

use crate::multi::FILES;
use crate::{decode, samples, LibItem, Player, State, MODS};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Gives the library folder: WBS_LOOPS_DIR, else ~/Music/Loops.
///
/// Why: the user puts the loop files in one folder. WBS_LOOPS_DIR lets a test or a second install use another one.
pub fn library_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("WBS_LOOPS_DIR") {
        return PathBuf::from(d);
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
pub(crate) fn scan(dir: &Path) -> Vec<LibItem> {
    /// Adds the audio files under `d` to `out`, with paths relative to `root`.
    fn walk(root: &Path, d: &Path, out: &mut Vec<LibItem>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| decode::EXTS.contains(&x.to_ascii_lowercase().as_str())) {
                let rel = p.strip_prefix(root).unwrap_or(&p).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let (secs, ch) = decode::info(&p);
                out.push(LibItem { secs, ch, path: rel, name });
            }
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    out
}

/// Reads the library and loops.json into a new state (nothing plays). Why: the first `state()` call.
pub(crate) fn load() -> State {
    let dir = library_dir();
    samples::seed(&dir);
    let library = scan(&dir);
    let v = std::fs::read_to_string(save_path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    let mut mods: [Player; MODS] = Default::default();
    for (p, j) in mods.iter_mut().zip(v.get("modules").and_then(Value::as_array).into_iter().flatten()) {
        p.looped = j.get("loop").and_then(Value::as_bool).unwrap_or(true);
        for (r, t) in p.rows.iter_mut().zip(j.get("tracks").and_then(Value::as_array).into_iter().flatten()).take(FILES) {
            r.track = t.as_str().unwrap_or("").to_string();
        }
    }
    // PL800 1 and 2 with nothing picked: the counting voices, looping and playing (samples.rs)
    let mut autoplay = [false; MODS];
    for k in 0..samples::SETS.len().min(MODS) {
        if mods[k].rows.iter().all(|r| r.track.is_empty()) {
            for (r, p) in mods[k].rows.iter_mut().zip(samples::set_paths(k)) {
                if library.iter().any(|i| i.path == p) {
                    r.track = p;
                }
            }
            mods[k].looped = true;
            autoplay[k] = true;
        }
    }
    State { dir, library, mods, error: String::new(), autoplay }
}

/// Writes the rows and LOOP keys of every PL800 to loops.json.
///
/// Why: a group set up before a show must come back after a restart of the Tap.
pub(crate) fn save(s: &State) {
    let mods: Vec<Value> = s.mods.iter().map(|p| json!({"loop": p.looped, "tracks": p.rows.iter().map(|r| r.track.clone()).collect::<Vec<_>>()})).collect();
    let path = save_path();
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&path, json!({"modules": mods}).to_string()) {
        wbs_log::warn("loops", &format!("{}: {e}", path.display()));
    }
}

impl State {
    /// Makes a state with no library. It reads nothing from the disk. Why: `devices()` answers fast before the scan.
    pub(crate) fn empty() -> State {
        State { dir: PathBuf::new(), library: Vec::new(), mods: Default::default(), error: String::new(), autoplay: [false; MODS] }
    }
}
