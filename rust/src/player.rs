// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The player side of the PL800s: decodes the rows' files and writes the five 16-channel flows on the TAI (International Atomic Time) clock.
//!
//! Why a separate file: the audio (decode threads and the write loop) is one job, apart from the API (Application Programming Interface) and the disk.
//! Used by: lib.rs (`start`), api.rs (`lay`, `now_sample`, `STARTED`).

mod as_run;

use crate::multi::{CHANNELS, FILES};
use crate::{decode, flow_id, state, State, MODULE_COUNT, SAMPLE_RATE, SAMPLES_PER_SECOND};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use wbs_mxl::{current_tai_nanoseconds, engine, MxlFlow};

/// The largest block that the write loop writes at one time: 100 milliseconds of samples.
const MAXIMUM_BLOCK: u64 = SAMPLES_PER_SECOND / 10;
/// The length of the ring of each flow, in seconds.
const RING_SECONDS: usize = 2;

/// Runs `decode`, and gives an error when it panics. Why: a damaged file can make a decoder panic. The track then stayed
/// marked as "decoding", and nothing loaded it again.
fn guarded<Decoded>(decode: impl FnOnce() -> Result<Decoded, String>) -> Result<Decoded, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(decode)).unwrap_or_else(|_| Err("the decoder failed: the file is damaged".into()))
}

/// Gives the library paths that a thread decodes now. Why: a path is decoded only once at a time.
fn decoding() -> MutexGuard<'static, HashSet<String>> {
    static DECODING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    DECODING.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gives the TAI clock as a sample count at SAMPLE_RATE. Why: the groups start and play at TAI sample positions.
pub(crate) fn now_sample() -> u64 {
    (current_tai_nanoseconds() as u128 * SAMPLES_PER_SECOND as u128 / 1_000_000_000) as u64
}

/// Gives each row the audio of its track: a copy another row holds, or a new decode thread (outside the lock). A row
/// whose track changed drops its old audio at once.
///
/// Why: each assign, load and rescan must reach the engine; a file that arrives joins its playing group in step.
pub(crate) fn lay(state_now: &mut State) {
    let mut want = Vec::new();
    for module_index in 0..MODULE_COUNT {
        for row_index in 0..FILES {
            let track = state_now.players[module_index].rows[row_index].track.clone();
            if track.is_empty() {
                state_now.players[module_index].group.files[row_index] = None;
                continue;
            }
            if state_now.players[module_index].group.files[row_index].is_none() {
                state_now.players[module_index].group.files[row_index] = state_now.decoded(&track);
            }
            if state_now.players[module_index].group.files[row_index].is_none() {
                match state_now.references.problem(&track) {
                    Some(problem) => state_now.players[module_index].rows[row_index].error = problem,
                    None => {
                        state_now.players[module_index].rows[row_index].error.clear();
                        want.push(track);
                    }
                }
            }
        }
    }
    for track in want {
        if !decoding().insert(track.clone()) {
            continue;
        }
        let full = state_now.library_folder.join(&track);
        std::thread::Builder::new()
            .name("loops-decode".into())
            .spawn(move || {
                // a file of the user comes first; a sample track comes from memory
                let decoded = guarded(|| {
                    if !full.is_file() && wbs_samples::is_sample(&track) {
                        wbs_samples::fetch(&track).and_then(|file| decode::decode_bytes(file, &full, SAMPLE_RATE))
                    } else {
                        decode::decode(&full, SAMPLE_RATE)
                    }
                });
                decoding().remove(&track);
                let mut state_now = state();
                let decoded = decoded.map(Arc::new);
                for player in state_now.players.iter_mut() {
                    for row_index in 0..FILES {
                        if player.rows[row_index].track != track {
                            continue;
                        }
                        match &decoded {
                            Ok(wide) => {
                                player.group.files[row_index] = Some(wide.clone());
                                player.rows[row_index].error.clear();
                            }
                            Err(error) => player.rows[row_index].error = error.clone(),
                        }
                    }
                }
                if let Err(error) = decoded {
                    wbs_log::warn("loops", &error);
                }
            })
            .ok();
    }
}

/// True after `start` ran. Why: the API reports `running`, and the devices are on only while the players run.
pub(crate) static STARTED: AtomicBool = AtomicBool::new(false);

/// Loads the rows and starts the write loop of the five PL800 flows. A second call does nothing.
///
/// Why: plugin.rs calls it 3 s after the Tap starts, when the MXL (Media eXchange Layer) engine is up.
pub fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    wbs_as_run::open(as_run::PLAYER, crate::library_folder());
    lay(&mut state());
    crate::store::seek();
    std::thread::Builder::new().name("loops".into()).spawn(write_loop).ok();
}

/// Renders each PL800 into its block for `frame_count` samples from the TAI sample `cursor`, tells `watch` what was played, and
/// stops a single play that is over.
fn render_players(state_now: &mut State, watch: &mut as_run::Watch, cursor: u64, frame_count: usize, outputs: &mut [Vec<Vec<f64>>]) {
    for (module_index, ((player, out), auto)) in state_now.players.iter_mut().zip(outputs.iter_mut()).zip(state_now.autoplay.iter_mut()).enumerate() {
        // the counting voices start once a file is ready; the others join in step as they arrive
        if *auto && player.group.files.iter().any(Option::is_some) {
            *auto = false;
            player.group.play(cursor, player.looped);
        }
        player.group.render(cursor, out);
        watch.block(module_index, player, cursor, frame_count as u64);
        if player.group.stop_at.is_some_and(|stop_at| cursor + frame_count as u64 >= stop_at) {
            player.group.stop();
        }
    }
}

/// Opens the PL800 flows and writes them forever: each pass renders each playing group for the TAI samples from the
/// cursor to now, and writes the block at that TAI position. A single play that is over is stopped here.
///
/// Why: the PL800s are MXL transmitters; the router, the meters and AES67 take their audio from these flows. The
/// engine takes the place of every file from the TAI sample, so a late pass or a skipped block never shifts a file.
fn write_loop() {
    let mxl_engine = engine();
    let flows: Vec<Arc<MxlFlow>> = (0..MODULE_COUNT)
        .map(|module_index| {
            let flow = Arc::new(MxlFlow::new(&mxl_engine.shared_memory_base_folder(), &mxl_engine.domain_id(), &flow_id(module_index), &format!("PL800 {}", module_index + 1), SAMPLE_RATE, CHANNELS, SAMPLES_PER_SECOND as usize * RING_SECONDS, 256, "generator"));
            flow.ensure_open();
            wbs_mxl::register_flow(flow.clone());
            flow
        })
        .collect();
    wbs_log::information("loops", &format!("{MODULE_COUNT} PL800 loop players ready (library {})", crate::library_folder().display()));
    let mut cursor = now_sample().saturating_sub(SAMPLES_PER_SECOND / 100);
    // The pace: 5 milliseconds while a player sounds (above -100 dBFS), 20 milliseconds once all were silent for 4 s
    // (Ward-Beck-Audio-Tap#38). Why: the PL800s wrote silence 200 times a second with nothing playing. A pass renders from the TAI cursor, so a play that starts at rest
    // sounds at most one rest (20 milliseconds) late, and in its place.
    let mut sound = Instant::now();
    let mut watch = as_run::Watch::new();
    loop {
        let now = now_sample();
        if now <= cursor || now - cursor > MAXIMUM_BLOCK * 4 {
            if now.abs_diff(cursor) > MAXIMUM_BLOCK * 4 {
                cursor = now.saturating_sub(SAMPLES_PER_SECOND / 100);
            }
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        let frame_count = (now - cursor).min(MAXIMUM_BLOCK) as usize;
        let mut outputs: Vec<Vec<Vec<f64>>> = (0..MODULE_COUNT).map(|_| vec![vec![0.0; frame_count]; CHANNELS]).collect();
        render_players(&mut state(), &mut watch, cursor, frame_count, &mut outputs);
        let heard = outputs.iter().any(|output| output.iter().any(|channel| channel.iter().any(|sample| sample.abs() > 1e-5)));
        for (flow, out) in flows.iter().zip(outputs) {
            wbs_mxl::write_planar_at(flow, cursor, &out);
        }
        cursor += frame_count as u64;
        if heard {
            sound = Instant::now();
        }
        std::thread::sleep(if sound.elapsed() >= Duration::from_secs(4) { Duration::from_millis(20) } else { Duration::from_millis(5) });
    }
}

#[cfg(test)]
mod decoder_tests {
    use super::*;

    #[test]
    fn a_decoder_that_panics_gives_an_error() {
        assert_eq!(guarded(|| Ok(1)), Ok(1));
        assert!(guarded::<u8>(|| panic!("damaged")).unwrap_err().contains("damaged"));
    }
}
