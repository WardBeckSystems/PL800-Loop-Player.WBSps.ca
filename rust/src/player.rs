// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The player side of the PL800s: decodes the rows' files and writes the five 16-channel flows on the TAI clock.
//!
//! Why a separate file: the audio (decode threads and the write loop) is one job, apart from the API and the disk.
//! Used by: lib.rs (`start`), api.rs (`lay`, `now_sample`, `STARTED`).

use crate::multi::{CHANNELS, FILES};
use crate::{decode, flow_id, state, State, MODS, SAMPLE_RATE, SR};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use wbs_mxl::{current_tai_ns, engine, MxlFlow};

/// The largest block that the write loop writes at one time: 100 ms of samples.
const MAX_BLOCK: u64 = SR / 10;
/// The length of the ring of each flow, in seconds.
const RING_S: usize = 2;

/// Gives the library paths that a thread decodes now. Why: a path is decoded only once at a time.
fn decoding() -> MutexGuard<'static, HashSet<String>> {
    static D: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    D.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// Gives the TAI clock as a sample count at SAMPLE_RATE. Why: the groups start and play at TAI sample positions.
pub(crate) fn now_sample() -> u64 {
    (current_tai_ns() as u128 * SR as u128 / 1_000_000_000) as u64
}

/// Gives each row the audio of its track: a copy another row holds, or a new decode thread (outside the lock). A row
/// whose track changed drops its old audio at once.
///
/// Why: each assign, load and rescan must reach the engine; a file that arrives joins its playing group in step.
pub(crate) fn lay(s: &mut State) {
    let mut want = Vec::new();
    for m in 0..MODS {
        for f in 0..FILES {
            let t = s.mods[m].rows[f].track.clone();
            if t.is_empty() {
                s.mods[m].group.files[f] = None;
                continue;
            }
            if s.mods[m].group.files[f].is_none() {
                s.mods[m].group.files[f] = s.decoded(&t);
            }
            if s.mods[m].group.files[f].is_none() {
                want.push(t);
            }
        }
    }
    for t in want {
        if !decoding().insert(t.clone()) {
            continue;
        }
        let full = s.dir.join(&t);
        std::thread::Builder::new()
            .name("loops-decode".into())
            .spawn(move || {
                let r = decode::decode(&full, SAMPLE_RATE);
                decoding().remove(&t);
                let mut s = state();
                let r = r.map(Arc::new);
                for p in s.mods.iter_mut() {
                    for f in 0..FILES {
                        if p.rows[f].track != t {
                            continue;
                        }
                        match &r {
                            Ok(w) => {
                                p.group.files[f] = Some(w.clone());
                                p.rows[f].error.clear();
                            }
                            Err(e) => p.rows[f].error = e.clone(),
                        }
                    }
                }
                if let Err(e) = r {
                    wbs_log::warn("loops", &e);
                }
            })
            .ok();
    }
}

/// True after `start` ran. Why: the API reports `running`, and the devices are on only while the players run.
pub(crate) static STARTED: AtomicBool = AtomicBool::new(false);

/// Loads the rows and starts the write loop of the five PL800 flows. A second call does nothing.
///
/// Why: plugin.rs calls it 3 s after the Tap starts, when the MXL engine is up.
pub fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    lay(&mut state());
    std::thread::Builder::new().name("loops".into()).spawn(write_loop).ok();
}

/// Opens the PL800 flows and writes them forever: each pass renders each playing group for the TAI samples from the
/// cursor to now, and writes the block at that TAI position. A single play that is over is stopped here.
///
/// Why: the PL800s are MXL transmitters; the router, the meters and AES67 take their audio from these flows. The
/// engine takes the place of every file from the TAI sample, so a late pass or a skipped block never shifts a file.
fn write_loop() {
    let e = engine();
    let flows: Vec<Arc<MxlFlow>> = (0..MODS)
        .map(|m| {
            let f = Arc::new(MxlFlow::new(&e.shm_base_dir(), &e.domain_id(), &flow_id(m), &format!("PL800 {}", m + 1), SAMPLE_RATE, CHANNELS, SR as usize * RING_S, 256, "generator"));
            f.ensure_open();
            wbs_mxl::register_flow(f.clone());
            f
        })
        .collect();
    wbs_log::info("loops", &format!("{MODS} PL800 loop players ready (library {})", crate::library_dir().display()));
    let mut cursor = now_sample().saturating_sub(SR / 100);
    // The pace: 5 ms while a player sounds (above -100 dBFS), 20 ms once all were silent for 4 s
    // (Ward-Beck-Audio-Tap#38). Why: the PL800s wrote silence 200 times a second with nothing playing. A pass renders from the TAI cursor, so a play that starts at rest
    // sounds at most one rest (20 ms) late, and in its place.
    let mut sound = Instant::now();
    loop {
        let now = now_sample();
        if now <= cursor || now - cursor > MAX_BLOCK * 4 {
            if now.abs_diff(cursor) > MAX_BLOCK * 4 {
                cursor = now.saturating_sub(SR / 100);
            }
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        let n = (now - cursor).min(MAX_BLOCK) as usize;
        let mut outs: Vec<Vec<Vec<f64>>> = (0..MODS).map(|_| vec![vec![0.0; n]; CHANNELS]).collect();
        {
            let mut s = state();
            let s = &mut *s;
            for ((p, out), auto) in s.mods.iter_mut().zip(outs.iter_mut()).zip(s.autoplay.iter_mut()) {
                // the counting voices start once a file is ready; the others join in step as they arrive
                if *auto && p.group.files.iter().any(Option::is_some) {
                    *auto = false;
                    p.group.play(cursor, p.looped);
                }
                p.group.render(cursor, out);
                if p.group.stop_at.is_some_and(|e| cursor + n as u64 >= e) {
                    p.group.stop();
                }
            }
        }
        let heard = outs.iter().any(|o| o.iter().any(|c| c.iter().any(|v| v.abs() > 1e-5)));
        for (f, out) in flows.iter().zip(outs) {
            wbs_mxl::write_planar_at(f, cursor, &out);
        }
        cursor += n as u64;
        if heard {
            sound = Instant::now();
        }
        std::thread::sleep(if sound.elapsed() >= Duration::from_secs(4) { Duration::from_millis(20) } else { Duration::from_millis(5) });
    }
}
