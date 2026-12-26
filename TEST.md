# Test: PL800 Multi-track Loop Player

## Automated

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

The plugin (`rust/`, crate `wbs-loops` in the Audio Tap's workspace): `cargo test -p wbs-loops`.

- **two_8_channel_files_stay_sample_aligned_for_10_loops** (the done-when of XTM.WBSps.ca#134): two 8-channel files
  (the same stems), started together on one TAI sample, a 1.5 s loop played ten times through in blocks of uneven
  size (1 … 4800 samples, as the write loop's): channels 1-8 and 9-16 are equal sample for sample, each equals the file
  at `(t − start) mod length`, the correlation of each pair is 1.000000 at lag 0 and under 0.05 at ±1 in every loop,
  silence before the start, and each seam goes from the file's last sample to its first.
- **a_file_put_in_a_playing_group_joins_in_step**: a copy decoded 2.3 loops in plays equal to the first.
- **once_plays_the_longest_through_and_loop_off_ends_the_pass**, **channels_past_16_are_left_out**.
- **an_8_channel_file_keeps_its_8_channels**: an 8-channel WAV decodes with its 8 channels apart; a 6-channel
  44.1 kHz WAV comes out 6 channels at 48 kHz, one length.
- **play_starts_the_group_ahead_together_and_again_stops_it**, **devices_list_five_players**,
  **a_folder_fills_the_rows_from_the_one_picked_in_name_order**.
- **the_path_follows_what_is_added_and_taken**, **every_parameter_reads_a_value_and_its_body_parses**,
  **the_app_declares_itself**.
- **each_voice_is_eight_seconds_and_the_sets_name_them_in_order**: the built-in counting voices.

Face, from the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca), where this repo is a submodule):

```sh
node tools/module-test.mjs Loop-Player.WBSps.ca
```

It runs what [test/module-test.json](test/module-test.json) lists: links, the XTM opened headless on PLAYOUT ▸ CARTS
(PL800 1-2 in bucket 1 after the PL400s, 3-5 in bucket 2), and `/api/loops` when the Tap answers.

## By hand

Put two 8-channel WAV files of one length into `~/Music/Loops` on the Tap's machine. Open the XTM, PLAYOUT ▸ CARTS,
bucket 1.

1. On PL800 1, click the top screw (RESCAN), then pick the files on rows 1 and 2: each shows its name; 1-8 and 9-16
   beside them.
2. PLAY: the rows turn green, the time runs; route `wbs-loops-pl800-1` to sixteen meters: every channel moves.
3. Let it go round: no click at the seam.
4. LOOP off: it stops at the end of the pass.
5. With the same file on both rows, sum channel 1 against channel 9 out of phase: silence, loop after loop.

## Last test by hand

Not recorded.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```
