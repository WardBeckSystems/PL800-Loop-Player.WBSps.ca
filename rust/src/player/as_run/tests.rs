// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The loop players with the hook of the as-run log and without it: the same sound to the last bit, no memory, no file; and
//! what the log is told in each case.

use crate::multi::{Wide, CHANNELS};
use crate::player::{as_run::Watch, render_players};
use crate::{Player, Row, State, MODULE_COUNT};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use wbs_as_run::{Event, Failure, Note};
use wbs_pass_proof::{watch, Counting, Found};

#[global_allocator]
static COUNTING: Counting = Counting;

/// Gives the notes since the last call whose file is in the folder `folder`. The queue of the program is one: the notes
/// of the other tests are kept for them.
fn told(folder: &str) -> Vec<Note> {
    static RECEIVER: OnceLock<Mutex<(std::sync::mpsc::Receiver<Note>, Vec<Note>)>> = OnceLock::new();
    let mut kept = RECEIVER.get_or_init(|| Mutex::new((wbs_as_run::attach().unwrap(), Vec::new()))).lock().unwrap_or_else(PoisonError::into_inner);
    let (receiver, notes) = &mut *kept;
    notes.extend(receiver.try_iter());
    let (own, others) = notes.drain(..).partition(|note| note.item.as_str().starts_with(folder));
    *notes = others;
    own
}

fn noise(channel_count: usize, frames: usize) -> Option<Arc<Wide>> {
    let mut state = frames as u32 + 7;
    let mut channel = || {
        (0..frames)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as f32 / u32::MAX as f32 - 0.5
            })
            .collect()
    };
    Some(Arc::new(Wide { data: (0..channel_count).map(|_| channel()).collect() }))
}

fn put(player: &mut Player, row_index: usize, track: String, audio: Option<Arc<Wide>>) {
    player.rows[row_index] = Row { track, error: String::new() };
    player.group.files[row_index] = audio;
}

/// A single play of two files, a loop of two, and one that starts by itself.
fn rack(folder: &str, start: u64) -> State {
    let mut state = State { library_folder: Default::default(), library: Vec::new(), players: Default::default(), error: String::new(), autoplay: Default::default(), references: Default::default() };
    put(&mut state.players[0], 0, format!("{folder}/short.wav"), noise(2, 700));
    put(&mut state.players[0], 1, format!("{folder}/longest.wav"), noise(6, 2_000));
    state.players[0].group.play(start + 100, false);
    put(&mut state.players[1], 0, format!("{folder}/bed.wav"), noise(16, 900));
    put(&mut state.players[1], 1, format!("{folder}/no room.wav"), noise(2, 900));
    state.players[1].group.play(start, true);
    put(&mut state.players[2], 3, format!("{folder}/voice.wav"), noise(1, 5_000));
    state.autoplay[2] = true;
    state
}

fn silence(frames: usize) -> Vec<Vec<Vec<f64>>> {
    vec![vec![vec![0.0; frames]; CHANNELS]; MODULE_COUNT]
}

/// The pass as it was before the hook.
fn render_plain(state: &mut State, cursor: u64, frames: usize, outputs: &mut [Vec<Vec<f64>>]) {
    for ((player, output), auto) in state.players.iter_mut().zip(outputs.iter_mut()).zip(state.autoplay.iter_mut()) {
        if *auto && player.group.files.iter().any(Option::is_some) {
            *auto = false;
            player.group.play(cursor, player.looped);
        }
        player.group.render(cursor, output);
        if player.group.stop_at.is_some_and(|stop_at| cursor + frames as u64 >= stop_at) {
            player.group.stop();
        }
    }
}

#[test]
fn the_sound_is_the_same_with_the_hook_and_the_pass_takes_no_memory() {
    told("sound");
    let mut cursor = 48_000_000u64;
    let (mut hooked, mut plain) = (rack("sound", cursor), rack("sound", cursor));
    let mut hook = Watch::new();
    for (block, frames) in [1, 480, 4_800, 333, 1_000, 512, 64, 4_800, 2, 700].into_iter().enumerate() {
        match block {
            4 => [&mut hooked, &mut plain].map(|state| state.players[1].group.stop()),
            6 => [&mut hooked, &mut plain].map(|state| state.players[2].group.play(cursor + 7, true)),
            _ => [(), ()],
        };
        let (mut with, mut without) = (silence(frames), silence(frames));
        let found = watch(|| render_players(&mut hooked, &mut hook, cursor, frames, &mut with));
        assert_eq!(found, Found::NOTHING, "block {block}");
        render_plain(&mut plain, cursor, frames, &mut without);
        let bits = |outputs: &[Vec<Vec<f64>>]| -> Vec<u64> { outputs.iter().flatten().flatten().map(|sample| sample.to_bits()).collect() };
        assert!(bits(&with) == bits(&without), "block {block}");
        assert!(bits(&with).iter().any(|sample| *sample != 0), "it sounds");
        for (one, other) in hooked.players.iter().zip(&plain.players) {
            assert_eq!((one.group.start, one.group.stop_at), (other.group.start, other.group.stop_at));
        }
        cursor += frames as u64;
    }
    let events: Vec<(Event, u64)> = told("sound").iter().filter(|note| note.event != Event::Started).map(|note| (note.event, note.played_samples)).collect();
    assert_eq!(events, [(Event::Failed(Failure::NoChannel), 0), (Event::Ended, 2_000), (Event::Ended, 2_000), (Event::Stopped, 5_614), (Event::Cut, 7_126)]);
}

#[test]
fn each_way_that_a_row_ends_is_told() {
    told("ways");
    let second = 1_798_700_000u64;
    let mut cursor = (second + 37) * 48_000;
    let mut state = rack("ways", cursor);
    put(&mut state.players[2], 0, "ways/bad.wav".into(), None);
    state.players[2].rows[0].error = "NOT A SOUND".into();
    put(&mut state.players[2], 1, "ways/waits.wav".into(), None);
    put(&mut state.players[2], 2, "ways/empty.wav".into(), noise(1, 0));
    let mut hook = Watch::new();
    let mut pass = |state: &mut State| {
        render_players(state, &mut hook, cursor, 480, &mut silence(480));
        cursor += 480;
        told("ways")
    };
    let names = |notes: &[Note]| notes.iter().map(|note| (note.event, note.item.as_str().trim_start_matches("ways/").to_string(), note.played_samples)).collect::<Vec<_>>();
    let started = |item: &str| (Event::Started, item.to_string(), 0);
    let failed = |failure, item: &str| (Event::Failed(failure), item.to_string(), 0);

    let first = pass(&mut state);
    let expected = [started("short.wav"), started("longest.wav"), started("bed.wav"), failed(Failure::NoChannel, "no room.wav"), failed(Failure::NotReadable, "bad.wav"), failed(Failure::NoAudio, "empty.wav"), started("voice.wav")];
    assert_eq!(names(&first), expected);
    assert_eq!((first[0].output.as_str(), first[0].length_samples), (crate::flow_id(0).as_str(), Some(700)));
    assert_eq!((first[0].started, first[2].started), (second * 1_000_000_000 + 100 * 1_000_000_000 / 48_000, second * 1_000_000_000), "on the sample of the start");
    assert!(pass(&mut state).is_empty(), "a failure is told once");

    state.players[2].group.files[1] = noise(1, 9_000);
    state.players[1].group.files[0] = noise(16, 400);
    assert_eq!(names(&pass(&mut state)), [(Event::Cut, "bed.wav".into(), 960), started("bed.wav"), started("waits.wav")]);
    state.players[1].group.stop();
    let fourth = pass(&mut state);
    assert_eq!(names(&fourth), [(Event::Stopped, "bed.wav".into(), 480)]);
    assert!(fourth[0].is_through);
    let fifth = pass(&mut state);
    assert_eq!(names(&fifth), [(Event::Ended, "short.wav".into(), 2_000), (Event::Ended, "longest.wav".into(), 2_000)]);
    assert_eq!(fifth[1].until, second * 1_000_000_000 + 2_100 * 1_000_000_000 / 48_000);
}

#[test]
fn a_row_whose_file_moves_while_it_plays_is_one_airing() {
    told("moves");
    let mut cursor = 48_000_000u64;
    let mut state = rack("moves", cursor);
    let mut hook = Watch::new();
    let mut pass = |state: &mut State| {
        render_players(state, &mut hook, cursor, 480, &mut silence(480));
        cursor += 480;
        told("moves").into_iter().filter(|note| note.item.as_str().ends_with("bed.wav")).map(|note| (note.event, note.item.as_str().to_string(), note.played_samples)).collect::<Vec<_>>()
    };
    assert_eq!(pass(&mut state), [(Event::Started, "moves/bed.wav".into(), 0)]);
    crate::store::rename_tracks(&mut state, &std::collections::BTreeMap::from([("moves/bed.wav".to_string(), "moves/new/bed.wav".to_string())]));
    assert_eq!(state.players[1].rows[0].track, "moves/new/bed.wav");
    assert_eq!(pass(&mut state), [], "it plays on");
    state.players[1].group.stop();
    assert_eq!(pass(&mut state), [(Event::Stopped, "moves/bed.wav".into(), 960)]);
}
