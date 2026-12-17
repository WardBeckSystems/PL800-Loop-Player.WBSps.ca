// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The engine of one PL800: a group of up to eight wide files played from one TAI start sample into one 16-channel
//! block.
//!
//! An absolute sample index drives it, as the Generators' 8-channel signals (`set_position`): the place of each file
//! at TAI sample `t` is `(t − start) mod its length`. Nothing counts up from block to block, so the files cannot drift
//! apart, a loop has no seam (the sample after the last is the first), and a file put into a playing group joins it
//! in step. The channels of the files sit one after another on the flow (file 1 from channel 1, file 2 after it …);
//! what passes channel 16 is left out.
//!
//! Why a separate file: the sample arithmetic is the whole promise of the module ("stems that must start on the same
//! sample"), and it is tested here without MXL, the disk or a clock. Used by: player.rs, api.rs.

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
    pub fn ch(&self) -> usize {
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
        std::array::from_fn(|i| match &self.files[i] {
            Some(w) => {
                let first = at.min(CHANNELS);
                let n = w.ch().min(CHANNELS - first);
                at += w.ch();
                (first, n)
            }
            None => (at.min(CHANNELS), 0),
        })
    }

    /// Gives the frames of the longest file (the group's loop when its files differ). Why: a single play stops there.
    pub fn longest(&self) -> u64 {
        self.files.iter().flatten().map(|w| w.frames() as u64).max().unwrap_or(0)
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
        let Some(s) = self.start else { return };
        if looped {
            self.stop_at = None;
        } else if self.stop_at.is_none() {
            let l = self.longest().max(1);
            let rel = now.saturating_sub(s);
            self.stop_at = Some(s + (rel / l + 1) * l);
        }
    }

    /// True while the group sounds at TAI sample `t` (started, and not past its stop).
    pub fn playing(&self, t: u64) -> bool {
        self.start.is_some() && self.stop_at.is_none_or(|e| t < e)
    }

    /// Gives the place of the group in its pass at TAI sample `t`, in frames of its longest file (None: stopped).
    ///
    /// Why: the face shows the time into the loop.
    pub fn position(&self, t: u64) -> Option<u64> {
        let s = self.start?;
        let l = self.longest();
        (l > 0).then(|| t.saturating_sub(s) % l)
    }

    /// Adds the group into `out` (CHANNELS planar buffers of one length) for TAI samples `at` … `at + n − 1`.
    ///
    /// Why: the write loop calls it for each block it writes; the place of every file comes from `at` alone.
    pub fn render(&self, at: u64, out: &mut [Vec<f64>]) {
        let Some(s) = self.start else { return };
        let n = out.first().map_or(0, Vec::len);
        let lay = self.layout();
        for (w, &(first, count)) in self.files.iter().zip(&lay) {
            let Some(w) = w else { continue };
            let frames = w.frames() as u64;
            if count == 0 || frames == 0 {
                continue;
            }
            // the first sample of the block that sounds: not before the start, not at or past the stop
            let k0 = s.saturating_sub(at).min(n as u64) as usize;
            let k1 = self.stop_at.map_or(n, |e| e.saturating_sub(at).min(n as u64) as usize);
            if k0 >= k1 {
                continue;
            }
            let mut pos = ((at + k0 as u64 - s) % frames) as usize;
            let len = frames as usize;
            for k in k0..k1 {
                for c in 0..count {
                    out[first + c][k] += w.data[c][pos] as f64;
                }
                pos += 1;
                if pos == len {
                    pos = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives a file of `ch` channels and `frames` frames of noise (xorshift from `seed`), each channel its own.
    fn noise(ch: usize, frames: usize, seed: u32) -> Arc<Wide> {
        let mut s = seed;
        Arc::new(Wide {
            data: (0..ch)
                .map(|_| {
                    (0..frames)
                        .map(|_| {
                            s ^= s << 13;
                            s ^= s >> 17;
                            s ^= s << 5;
                            (s as f32 / u32::MAX as f32) * 0.5 - 0.25
                        })
                        .collect()
                })
                .collect(),
        })
    }

    /// Renders `g` from TAI sample `from` for `total` samples in blocks of uneven sizes (as the write loop's, 1 … 4800).
    fn run(g: &Group, from: u64, total: usize) -> Vec<Vec<f64>> {
        let mut out: Vec<Vec<f64>> = (0..CHANNELS).map(|_| Vec::with_capacity(total)).collect();
        let (mut at, mut r) = (from, 12345u32);
        while at < from + total as u64 {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            let n = (1 + r as usize % 4800).min((from + total as u64 - at) as usize);
            let mut b = vec![vec![0.0; n]; CHANNELS];
            g.render(at, &mut b);
            for (o, x) in out.iter_mut().zip(b) {
                o.extend(x);
            }
            at += n as u64;
        }
        out
    }

    /// Gives the normalised cross-correlation of `a` and `b` at lag `lag` (b shifted later by lag).
    fn corr(a: &[f64], b: &[f64], lag: i64) -> f64 {
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (i, &x) in a.iter().enumerate() {
            let j = i as i64 + lag;
            if j < 0 || j as usize >= b.len() {
                continue;
            }
            let y = b[j as usize];
            ab += x * y;
            aa += x * x;
            bb += y * y;
        }
        ab / (aa * bb).sqrt().max(1e-30)
    }

    #[test]
    fn two_8_channel_files_stay_sample_aligned_for_10_loops() {
        // the done-when of XTM.WBSps.ca#134: the same stems in two 8-channel files (as a bed and its copy for a second
        // venue), started together on one TAI sample, a 1.5 s loop (72000 frames), played 10 times through, in uneven
        // blocks
        const LEN: usize = 72_000;
        let a = noise(8, LEN, 7);
        let b = Arc::new(Wide { data: a.data.clone() });
        let mut g = Group::default();
        g.files[0] = Some(a.clone());
        g.files[1] = Some(b);
        assert_eq!(g.layout()[0], (0, 8));
        assert_eq!(g.layout()[1], (8, 8));
        let start = 1_000_000_123u64;
        g.play(start, true);
        let out = run(&g, start - 500, LEN * 10 + 500);
        for c in 0..8 {
            let (x, y) = (&out[c][500..], &out[8 + c][500..]);
            // sample for sample the same, every loop, and the same as the file at (t − start) mod LEN
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                assert_eq!(p, q, "channel {} and {} differ at sample {i}", c + 1, c + 9);
                assert_eq!(*p, a.data[c][i % LEN] as f64, "channel {} off the file at sample {i}", c + 1);
            }
            // nothing before the start
            assert!(out[c][..500].iter().all(|v| *v == 0.0));
            // the correlation, loop by loop: 1 at lag 0, nothing at ±1
            for l in 0..10 {
                let (xs, ys) = (&x[l * LEN..(l + 1) * LEN], &y[l * LEN..(l + 1) * LEN]);
                let r0 = corr(xs, ys, 0);
                assert!(r0 > 0.999_999, "loop {l}, channel {}: correlation {r0}", c + 1);
                assert!(corr(xs, ys, 1).abs() < 0.05 && corr(xs, ys, -1).abs() < 0.05);
            }
        }
        // the seam: the first sample of each pass is the file's first sample, the last its last
        for l in 1..10 {
            assert_eq!(out[0][500 + l * LEN], a.data[0][0] as f64);
            assert_eq!(out[0][500 + l * LEN - 1], a.data[0][LEN - 1] as f64);
        }
    }

    #[test]
    fn a_file_put_in_a_playing_group_joins_in_step() {
        const LEN: usize = 48_000;
        let a = noise(2, LEN, 3);
        let mut g = Group::default();
        g.files[0] = Some(a.clone());
        g.play(10_000, true);
        let _ = run(&g, 10_000, 100_000);
        // a second copy arrives (its decode done) 2.3 loops in
        g.files[1] = Some(a.clone());
        let at = 10_000 + 110_400;
        let out = run(&g, at, 20_000);
        for i in 0..20_000 {
            assert_eq!(out[0][i], out[2][i]);
            assert_eq!(out[1][i], out[3][i]);
        }
        assert_eq!(out[0][0], a.data[0][110_400 % LEN] as f64);
    }

    #[test]
    fn once_plays_the_longest_through_and_loop_off_ends_the_pass() {
        let mut g = Group::default();
        g.files[0] = Some(noise(1, 1000, 1));
        g.files[1] = Some(noise(6, 1500, 2));
        g.play(0, false);
        assert!(g.playing(1499) && !g.playing(1500));
        let out = run(&g, 0, 2000);
        assert!(out[1][1499] != 0.0 && out[1][1500] == 0.0);
        // the shorter file goes round under the longest
        assert_eq!(out[0][1200], g.files[0].as_ref().unwrap().data[0][200] as f64);
        // looped, then LOOP off half-way through pass 3: it stops at the end of pass 3
        g.play(0, true);
        g.set_loop(false, 3750);
        assert_eq!(g.stop_at, Some(4500));
        g.set_loop(true, 4000);
        assert!(g.playing(1_000_000));
        g.stop();
        assert!(!g.playing(0));
        assert_eq!(g.position(0), None);
    }

    #[test]
    fn channels_past_16_are_left_out() {
        let mut g = Group::default();
        g.files[0] = Some(noise(6, 10, 1));
        g.files[1] = Some(noise(8, 10, 2));
        g.files[2] = Some(noise(4, 10, 3));
        g.files[3] = Some(noise(2, 10, 4));
        assert_eq!(g.layout()[..4], [(0, 6), (6, 8), (14, 2), (16, 0)]);
        g.play(0, true);
        let out = run(&g, 0, 10);
        assert_eq!(out[15][3], g.files[2].as_ref().unwrap().data[1][3] as f64);
    }
}
