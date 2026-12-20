// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The engine of one PL800: a group of up to eight wide files played from one TAI (International Atomic Time) start sample into one 16-channel
//! block.
//!
//! An absolute sample index drives it, as the Generators' 8-channel signals (`set_position`): the place of each file
//! at TAI sample `t` is `(t − start) mod its length`. Nothing counts up from block to block, so the files cannot drift
//! apart, a loop has no seam (the sample after the last is the first), and a file put into a playing group joins it
//! in step. The channels of the files sit one after another on the flow (file 1 from channel 1, file 2 after it …);
//! what passes channel 16 is left out.
//!
//! Why a separate file: the sample arithmetic is the whole promise of the module ("stems that must start on the same
//! sample"), and it is tested here without MXL (Media eXchange Layer), the disk or a clock. Used by: player.rs, api.rs.

use std::sync::Arc;

/// The files in a group. Why: the PL800 has eight rows.
pub const FILES: usize = 8;
/// The channels of each PL800 flow. Why: two 8-channel files, or a 5.1 bed and its stems, fit.
pub const CHANNELS: usize = 16;

/// One decoded file, kept wide: `data[ch][frame]` at the flow's rate.
pub struct Wide {
    /// The samples, one vector for each channel, all of one length.
    pub data: Vec<Vec<f32>>,
}

impl Wide {
    /// The channels of the file. Why: the layout gives each file this many flow channels.
    pub fn channel_count(&self) -> usize {
        self.data.len()
    }
    /// The frames of the file. Why: the loop length.
    pub fn frames(&self) -> usize {
        self.data.first().map_or(0, Vec::len)
    }
}

/// One group: its files, the TAI sample it starts on, and the sample it stops on (None: it loops on).
#[derive(Default, Clone)]
pub struct Group {
    /// The eight rows; None: an empty row.
    pub files: [Option<Arc<Wide>>; FILES],
    /// The TAI sample of the first frame; None: stopped.
    pub start: Option<u64>,
    /// The TAI sample where the group stops; None: it loops.
    pub stop_at: Option<u64>,
}

impl Group {
    /// Gives the first flow channel and the channel count of each file (0 for an empty row or one past channel 16).
    ///
    /// Why: the face shows where each file lands, and `render` writes it there.
    pub fn layout(&self) -> [(usize, usize); FILES] {
        let mut at = 0;
        std::array::from_fn(|file_index| match &self.files[file_index] {
            Some(wide) => {
                let first = at.min(CHANNELS);
                let count = wide.channel_count().min(CHANNELS - first);
                at += wide.channel_count();
                (first, count)
            }
            None => (at.min(CHANNELS), 0),
        })
    }

    /// Gives the frames of the longest file (the group's loop when its files differ). Why: a single play stops there.
    pub fn longest(&self) -> u64 {
        self.files.iter().flatten().map(|wide| wide.frames() as u64).max().unwrap_or(0)
    }

    /// Starts the group on TAI sample `at`: looped, or once through its longest file.
    ///
    /// Why: PLAY gives every file the same first sample.
    pub fn play(&mut self, at: u64, looped: bool) {
        self.start = Some(at);
        self.stop_at = if looped { None } else { Some(at + self.longest()) };
    }

    /// Stops the group. Why: STOP, and the write loop when a single play is over.
    pub fn stop(&mut self) {
        self.start = None;
        self.stop_at = None;
    }

    /// Turns the loop on or off at TAI sample `now`. Off: the group plays to the end of the pass it is in.
    ///
    /// Why: LOOP off while a bed plays lets it finish cleanly instead of cutting it.
    pub fn set_loop(&mut self, looped: bool, now: u64) {
        let Some(start) = self.start else { return };
        if looped {
            self.stop_at = None;
        } else if self.stop_at.is_none() {
            let length = self.longest().max(1);
            let elapsed = now.saturating_sub(start);
            self.stop_at = Some(start + (elapsed / length + 1) * length);
        }
    }

    /// True while the group sounds at TAI sample `t` (started, and not past its stop).
    pub fn playing(&self, time: u64) -> bool {
        self.start.is_some() && self.stop_at.is_none_or(|end| time < end)
    }

    /// Gives the place of the group in its pass at TAI sample `t`, in frames of its longest file (None: stopped).
    ///
    /// Why: the face shows the time into the loop.
    pub fn position(&self, time: u64) -> Option<u64> {
        let start = self.start?;
        let length = self.longest();
        (length > 0).then(|| time.saturating_sub(start) % length)
    }

    /// Adds the group into `out` (CHANNELS planar buffers of one length) for TAI samples `at` … `at + n − 1`.
    ///
    /// Why: the write loop calls it for each block it writes; the place of every file comes from `at` alone.
    pub fn render(&self, at: u64, out: &mut [Vec<f64>]) {
        let Some(start) = self.start else { return };
        let frame_count = out.first().map_or(0, Vec::len);
        let layout = self.layout();
        for (wide, &(first, count)) in self.files.iter().zip(&layout) {
            let Some(wide) = wide else { continue };
            let frames = wide.frames() as u64;
            if count == 0 || frames == 0 {
                continue;
            }
            // the first sample of the block that sounds: not before the start, not at or past the stop
            let first_frame = start.saturating_sub(at).min(frame_count as u64) as usize;
            let end_frame = self.stop_at.map_or(frame_count, |stop_at| stop_at.saturating_sub(at).min(frame_count as u64) as usize);
            if first_frame >= end_frame {
                continue;
            }
            let mut position = ((at + first_frame as u64 - start) % frames) as usize;
            let file_length = frames as usize;
            for frame_index in first_frame..end_frame {
                for channel in 0..count {
                    out[first + channel][frame_index] += wide.data[channel][position] as f64;
                }
                position += 1;
                if position == file_length {
                    position = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives a file of `ch` channels and `frames` frames of noise (xorshift from `seed`), each channel its own.
    fn noise(channel_count: usize, frames: usize, seed: u32) -> Arc<Wide> {
        let mut state = seed;
        Arc::new(Wide {
            data: (0..channel_count)
                .map(|_| {
                    (0..frames)
                        .map(|_| {
                            state ^= state << 13;
                            state ^= state >> 17;
                            state ^= state << 5;
                            (state as f32 / u32::MAX as f32) * 0.5 - 0.25
                        })
                        .collect()
                })
                .collect(),
        })
    }

    /// Renders `g` from TAI sample `from` for `total` samples in blocks of uneven sizes (as the write loop's, 1 … 4800).
    fn run(group: &Group, from: u64, total: usize) -> Vec<Vec<f64>> {
        let mut out: Vec<Vec<f64>> = (0..CHANNELS).map(|_| Vec::with_capacity(total)).collect();
        let (mut at, mut random) = (from, 12345u32);
        while at < from + total as u64 {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            let block_length = (1 + random as usize % 4800).min((from + total as u64 - at) as usize);
            let mut block = vec![vec![0.0; block_length]; CHANNELS];
            group.render(at, &mut block);
            for (channel, block_channel) in out.iter_mut().zip(block) {
                channel.extend(block_channel);
            }
            at += block_length as u64;
        }
        out
    }

    /// Gives the normalised cross-correlation of `a` and `b` at lag `lag` (b shifted later by lag).
    fn correlation(first: &[f64], second: &[f64], lag: i64) -> f64 {
        let (mut cross_sum, mut first_sum, mut second_sum) = (0.0, 0.0, 0.0);
        for (index, &first_sample) in first.iter().enumerate() {
            let lagged = index as i64 + lag;
            if lagged < 0 || lagged as usize >= second.len() {
                continue;
            }
            let second_sample = second[lagged as usize];
            cross_sum += first_sample * second_sample;
            first_sum += first_sample * first_sample;
            second_sum += second_sample * second_sample;
        }
        cross_sum / (first_sum * second_sum).sqrt().max(1e-30)
    }

    #[test]
    fn two_8_channel_files_stay_sample_aligned_for_10_loops() {
        // the done-when of XTM.WBSps.ca#134: the same stems in two 8-channel files (as a bed and its copy for a second
        // venue), started together on one TAI sample, a 1.5 s loop (72000 frames), played 10 times through, in uneven
        // blocks
        const LOOP_LENGTH: usize = 72_000;
        let first_file = noise(8, LOOP_LENGTH, 7);
        let second_file = Arc::new(Wide { data: first_file.data.clone() });
        let mut group = Group::default();
        group.files[0] = Some(first_file.clone());
        group.files[1] = Some(second_file);
        assert_eq!(group.layout()[0], (0, 8));
        assert_eq!(group.layout()[1], (8, 8));
        let start = 1_000_000_123u64;
        group.play(start, true);
        let out = run(&group, start - 500, LOOP_LENGTH * 10 + 500);
        for channel in 0..8 {
            let (first_channels, second_channels) = (&out[channel][500..], &out[8 + channel][500..]);
            // sample for sample the same, every loop, and the same as the file at (t − start) modulo LENGTH
            for (sample_index, (first_sample, second_sample)) in first_channels.iter().zip(second_channels).enumerate() {
                assert_eq!(first_sample, second_sample, "channel {} and {} differ at sample {sample_index}", channel + 1, channel + 9);
                assert_eq!(*first_sample, first_file.data[channel][sample_index % LOOP_LENGTH] as f64, "channel {} off the file at sample {sample_index}", channel + 1);
            }
            // nothing before the start
            assert!(out[channel][..500].iter().all(|sample| *sample == 0.0));
            // the correlation, loop by loop: 1 at lag 0, nothing at ±1
            for loop_index in 0..10 {
                let (first_loop, second_loop) = (&first_channels[loop_index * LOOP_LENGTH..(loop_index + 1) * LOOP_LENGTH], &second_channels[loop_index * LOOP_LENGTH..(loop_index + 1) * LOOP_LENGTH]);
                let correlation_at_zero = correlation(first_loop, second_loop, 0);
                assert!(correlation_at_zero > 0.999_999, "loop {loop_index}, channel {}: correlation {correlation_at_zero}", channel + 1);
                assert!(correlation(first_loop, second_loop, 1).abs() < 0.05 && correlation(first_loop, second_loop, -1).abs() < 0.05);
            }
        }
        // the seam: the first sample of each pass is the file's first sample, the last its last
        for loop_index in 1..10 {
            assert_eq!(out[0][500 + loop_index * LOOP_LENGTH], first_file.data[0][0] as f64);
            assert_eq!(out[0][500 + loop_index * LOOP_LENGTH - 1], first_file.data[0][LOOP_LENGTH - 1] as f64);
        }
    }

    #[test]
    fn a_file_put_in_a_playing_group_joins_in_step() {
        const LOOP_LENGTH: usize = 48_000;
        let file = noise(2, LOOP_LENGTH, 3);
        let mut group = Group::default();
        group.files[0] = Some(file.clone());
        group.play(10_000, true);
        let _ = run(&group, 10_000, 100_000);
        // a second copy arrives (its decode done) 2.3 loops in
        group.files[1] = Some(file.clone());
        let at = 10_000 + 110_400;
        let out = run(&group, at, 20_000);
        for sample_index in 0..20_000 {
            assert_eq!(out[0][sample_index], out[2][sample_index]);
            assert_eq!(out[1][sample_index], out[3][sample_index]);
        }
        assert_eq!(out[0][0], file.data[0][110_400 % LOOP_LENGTH] as f64);
    }

    #[test]
    fn once_plays_the_longest_through_and_loop_off_ends_the_pass() {
        let mut group = Group::default();
        group.files[0] = Some(noise(1, 1000, 1));
        group.files[1] = Some(noise(6, 1500, 2));
        group.play(0, false);
        assert!(group.playing(1499) && !group.playing(1500));
        let out = run(&group, 0, 2000);
        assert!(out[1][1499] != 0.0 && out[1][1500] == 0.0);
        // the shorter file goes round under the longest
        assert_eq!(out[0][1200], group.files[0].as_ref().unwrap().data[0][200] as f64);
        // looped, then LOOP off half-way through pass 3: it stops at the end of pass 3
        group.play(0, true);
        group.set_loop(false, 3750);
        assert_eq!(group.stop_at, Some(4500));
        group.set_loop(true, 4000);
        assert!(group.playing(1_000_000));
        group.stop();
        assert!(!group.playing(0));
        assert_eq!(group.position(0), None);
    }

    #[test]
    fn channels_past_16_are_left_out() {
        let mut group = Group::default();
        group.files[0] = Some(noise(6, 10, 1));
        group.files[1] = Some(noise(8, 10, 2));
        group.files[2] = Some(noise(4, 10, 3));
        group.files[3] = Some(noise(2, 10, 4));
        assert_eq!(group.layout()[..4], [(0, 6), (6, 8), (14, 2), (16, 0)]);
        group.play(0, true);
        let out = run(&group, 0, 10);
        assert_eq!(out[15][3], group.files[2].as_ref().unwrap().data[1][3] as f64);
    }
}
