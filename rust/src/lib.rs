// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The PL800 Multi-track Loop Players of the Tap (the XTM (Ward-Beck XTM console)'s PLAYOUT ▸ CARTS rack 2).
//!
//! From the DSP (Digital Signal Processing) Modules Audit of 2026-12-13 (2026|59), item 2.11 (XTM.WBSps.ca#134): "synchronous multi-channel loop
//! playback … crowd beds in 5.1 for a venue, an 8-track walk-in, stems that must start on the same sample".
//!
//! - The LIBRARY is a folder of audio files (`~/Music/Loops`, or WBS_LOOPS_DIR), each kept with all its 1 … 16
//!   channels. The Tap reads it at the start and on RESCAN.
//! - Each PL800 holds a GROUP of up to eight files (its eight rows). PLAY starts every file of the group on one TAI (International Atomic Time)
//!   sample (the MXL (Media eXchange Layer) clock); LOOP loops the group seamlessly; a single play runs through the longest file.
//! - Each PL800 is one 16-channel 48 kHz MXL flow `wbs-loops-pl800-<n>`: the files' channels one after another (file
//!   1 from channel 1, file 2 after it …).
//! - The rows and LOOP keys are kept in loops.json, next to the Tap's log, at each change.
//!
//! ```text
//! GET  /api/loops  `{running, dir, library: [{path, name, secs, ch}],`
//!                   `modules: [{flow, playing, loop, pos_s, secs, files: [{track, name, ch, first, count, secs, ready, error}]}], error}`
//! POST /api/loops  {"play": m | [m, …]} (start together / stop)  {"stop": m}  {"loop": m}
//!                  {"assign": [m, f], "track": path}  {"assign_folder": [m, f], "folder": path}  {"rescan": true}
//!
//! A folder pick fills the rows from row f with the folder's files in name order (a stem set: 8 tracks or more go on
//! the next rows, as far as the 16 channels go). The counting voices (samples.rs) are in the library from the start, on
//! PL800 1 and 2, looping, until other files are picked there.
//! ```
//!
//! Files: multi.rs is the engine (tested without MXL). decode.rs reads the files wide. store.rs keeps the library and
//! loops.json. player.rs decodes and writes the flows. api.rs answers /api/loops. plugin.rs plugs it into the Tap.

mod api;
mod decode;
pub mod multi;
mod player;
mod plugin;
mod samples;
mod store;
pub use api::{devices, post, status};
pub use player::start;
pub use plugin::plug;
pub use store::library_folder;

use multi::{Group, Wide, FILES};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// The sample rate of the PL800 flows, hertz. Why: the decoder resamples each file to this rate.
pub const SAMPLE_RATE: u32 = 48_000;
/// SAMPLE_RATE as u64. Why: the TAI sample clock counts in u64.
const SAMPLES_PER_SECOND: u64 = SAMPLE_RATE as u64;
/// The number of PL800s in CARTS rack 2. Why: five two-wide players fill the rack of ten.
pub const MODULE_COUNT: usize = 5;

/// Gives the MXL flow id of PL800 `m` (0-based): `wbs-loops-pl800-<m + 1>`.
///
/// Why: the write loop, the API (Application Programming Interface), the devices list and the signal path must use the same id.
pub fn flow_id(module_index: usize) -> String {
    format!("wbs-loops-pl800-{}", module_index + 1)
}

/// One row of a PL800: its track (a library path), and its last error.
#[derive(Default, Clone)]
struct Row {
    track: String,
    error: String,
}

/// One PL800: its eight rows, its LOOP key, and the engine (whose files are the rows' decoded audio).
#[derive(Clone)]
struct Player {
    rows: [Row; FILES],
    looped: bool,
    group: Group,
}

impl Default for Player {
    /// A PL800 with empty rows and LOOP latched. Why: a bed is looped far more often than not.
    fn default() -> Player {
        Player { rows: Default::default(), looped: true, group: Group::default() }
    }
}

/// One file of the library: its path (relative to the library folder), its name, length in s and channels.
struct LibraryItem {
    path: String,
    name: String,
    seconds: f64,
    channel_count: usize,
}

/// The whole state: the library and the PL800s. Why: the API and the player share this one state under one lock.
struct State {
    library_folder: PathBuf,
    library: Vec<LibraryItem>,
    players: [Player; MODULE_COUNT],
    error: String,
    /// The PL800s to start as soon as a file is ready (the counting voices on a new install). Why: they "spin" from the start.
    autoplay: [bool; MODULE_COUNT],
    /// The address of each file of the rows (WardBeckSystems/WBSps.ca-Site-building-tools#149). A track whose file is not
    /// found is its address, not a path.
    references: wbs_asset_address::References,
}

impl State {
    /// Gives the decoded audio of `track` if a row already holds it. Why: two rows with one file share one copy.
    fn decoded(&self, track: &str) -> Option<Arc<Wide>> {
        self.players.iter().flat_map(|player| player.rows.iter().zip(&player.group.files)).find(|(row, wide)| row.track == track && wide.is_some()).and_then(|(_, wide)| wide.clone())
    }
}

/// The state. The first call reads the library and loops.json (store::load).
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

/// Locks the state, and reads it from the disk on the first call.
///
/// Why: the API and the write loop must see the same state. A poisoned lock still gives the state, so that one panic
/// does not stop the players.
fn state() -> MutexGuard<'static, State> {
    STATE.get_or_init(|| Mutex::new(store::load())).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
