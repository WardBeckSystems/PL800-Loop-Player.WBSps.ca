// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! What the loop players really play, told to the as-run log (WardBeckSystems/WBSps.ca-Site-building-tools#169): each row
//! of a group is one item, because it is one file.
//!
//! It looks at each group beside `Group::render` and changes nothing. The calls take no memory, open no file and never wait
//! (wbs_as_run).
//!
//! Used by: player.rs (`render_players`).

use crate::multi::{Wide, FILES};
use crate::{flow_id, Player, MODULE_COUNT, SAMPLE_RATE};
use std::sync::Arc;
use wbs_as_run::{time_of_sample, Airing, Event, Failure};

/// The name of this player in the as-run log.
pub(super) const PLAYER: &str = "loops";

/// One row: its airing, and what the next pass must find when nobody touched it.
struct Watched {
    airing: Airing,
    /// The address of the audio on air. It is only compared, never read.
    audio: usize,
    /// The TAI (International Atomic Time) sample that its group started on.
    start: u64,
}

/// All the rows of the PL800s.
pub(super) struct Watch(Vec<[Watched; FILES]>);

fn address(audio: &Option<Arc<Wide>>) -> usize {
    audio.as_ref().map_or(0, |audio| Arc::as_ptr(audio) as usize)
}

impl Watch {
    pub(super) fn new() -> Watch {
        let watched = |module_index| Watched { airing: Airing::new(PLAYER, &flow_id(module_index), SAMPLE_RATE), audio: 0, start: 0 };
        Watch((0..MODULE_COUNT).map(|module_index| std::array::from_fn(|_| watched(module_index))).collect())
    }

    /// Tells what PL800 `module_index` plays in the block of `frame_count` frames from the TAI sample `cursor`. Call it before
    /// the group is stopped at its end.
    pub(super) fn block(&mut self, module_index: usize, player: &Player, cursor: u64, frame_count: u64) {
        let layout = player.group.layout();
        // The samples of the block that sound, as `Group::render` counts them.
        let block_end = cursor + frame_count;
        let from = player.group.start.map_or(block_end, |start| start.max(cursor));
        let until = player.group.stop_at.map_or(block_end, |stop_at| stop_at.min(block_end));
        let is_over = player.group.stop_at.is_some_and(|stop_at| block_end >= stop_at);
        for (row_index, watched) in self.0[module_index].iter_mut().enumerate() {
            watched.before(player, row_index);
            if from < until {
                watched.sound(player, row_index, layout[row_index].1, from, until - from);
            }
            if is_over {
                watched.airing.finish(Event::Ended);
            }
        }
    }
}

impl Watched {
    /// Tells what was done to the row since the last block: STOP, PLAY again, another file.
    fn before(&mut self, player: &Player, row_index: usize) {
        let is_same = self.audio == address(&player.group.files[row_index]);
        if self.airing.is_running() && !(is_same && player.group.start == Some(self.start)) {
            self.airing.finish(if player.group.start.is_none() && is_same { Event::Stopped } else { Event::Cut });
        }
        if player.group.start.is_none() {
            self.airing.rest();
        }
    }

    /// The group sounds for `count` samples from the TAI sample `from`. The row has `channel_count` channels of the flow.
    fn sound(&mut self, player: &Player, row_index: usize, channel_count: usize, from: u64, count: u64) {
        let (row, time) = (&player.rows[row_index], time_of_sample(from, SAMPLE_RATE));
        match &player.group.files[row_index] {
            Some(audio) if audio.frames() == 0 => self.airing.fail(&row.track, Failure::NoAudio, time),
            Some(_) if channel_count == 0 => self.airing.fail(&row.track, Failure::NoChannel, time),
            Some(audio) => {
                if !self.airing.is_running() {
                    self.airing.start(&row.track, None, Some(audio.frames() as u64), time);
                    (self.audio, self.start) = (address(&player.group.files[row_index]), player.group.start.unwrap_or(from));
                }
                self.airing.play(count, time);
            }
            None if !row.track.is_empty() && !row.error.is_empty() => self.airing.fail(&row.track, Failure::NotReadable, time),
            // An empty row, or one that waits for its decoder.
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
