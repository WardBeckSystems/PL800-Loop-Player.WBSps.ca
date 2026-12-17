# PL800 Multi-track Loop Player

Five multi-track loop players for the Ward-Beck XTM and the Ward-Beck Audio Tap, in PLAYOUT ▸ CARTS bucket 2 (beside the
PL400 cart players of bucket 1). Each PL800 holds a group of up to **eight files of 1 … 16 channels**, kept wide, and
starts them all on **one TAI sample** (the MXL clock): crowd beds in 5.1 for a venue, an 8-track walk-in, stems that
must start on the same sample. The group loops without a seam, and goes out as **one 16-channel flow**.

From the DSP Modules Audit of 2026-12-13 (2026|59), item 2.11
([XTM.WBSps.ca#134](https://github.com/WardBeckSystems/XTM.WBSps.ca/issues/134)).

## Controls

| Control      | What it does |
|--------------|--------------|
| 8 rows       | each a red dot screen with its file; a click opens the loop library to pick another (or EMPTY). Beside it, in silk, the flow channels the file lands on (1-8, 9-16 …). Green while the group plays |
| time screen  | the time into the pass, and the pass (the longest file) |
| PLAY         | every file of the group from its first sample, together (50 ms ahead of now, on one TAI sample); again: stop |
| LOOP         | latched: the group starts again without a seam. Off while it plays: it ends the pass it is in |
| top screw    | RESCAN the loop library |

## How to use

Put your files in `~/Music/Loops` on the computer of the Audio Tap. Open **PLAYOUT → CARTS** in the XTM, bucket 2.

- LOOP is on at the start. Turn it off to play the group one time.
- The files take the channels of the flow from the top row down. The numbers beside each screen show them.
- A shorter file repeats under the longest one.

## Build with it

[rust/examples/use_it.rs](rust/examples/use_it.rs) plays a 5.1 bed and a stereo stem as one group, with no Tap and no
files. Run it in the checkout of the Audio Tap:

```sh
cargo run -p wbs-loops --example use_it
```

## Reuse it

- **From another program:** `POST /api/loops` with `{"play": [0, 1]}` starts two PL800s on the same sample.
- **The engine alone:** `wbs_loops::multi` (`Group`, `Wide`) needs no Tap, disk or clock. You give it the sample number.
- **In another Tap build:** `wbs_loops::plug()` adds the routes, the devices and the players to the host.
- **The face:** `pl800Html(m)` and `paintPl800(root, m)` in [web/PL800.ts](web/PL800.ts) need the dot matrix and the styles
  of the XTM.

## How it works

- The **library** is a folder of audio files (`~/Music/Loops`, or `WBS_LOOPS_DIR`): WAV, AIFF, FLAC, MP3, AAC / M4A,
  ALAC, Ogg Vorbis. Each file is decoded into memory with all its channels (up to 16), at 48 kHz.
- The **engine** (`rust/src/multi.rs`) takes the place of every file from the TAI sample alone:
  `(t − start) mod length`. Nothing counts from block to block, so the files cannot drift apart, the sample after a
  loop's last is its first, and a file put into a playing group (its decode done) joins it in step. A shorter file goes
  round under the longest.
- The **flow**: the files' channels one after another (file 1 from channel 1, file 2 after it …), what passes channel
  16 left out; `wbs-loops-pl800-<n>`, 16 channels, 48 kHz, written on the TAI clock like every Tap transmitter.
- The rows and LOOP keys are kept in `loops.json` beside the Tap's log at each change.

```text
GET  /api/loops  {running, dir, library: [{path, name, secs, ch}],
                  modules: [{flow, playing, loop, pos_s, secs, files: [{track, name, ch, first, count, secs, ready, error}]}], error}
POST /api/loops  {"play": m | [m, …]} (several PL800s start on the same sample)  {"stop": m}  {"loop": m}
                 {"assign": [m, row], "track": path}  {"rescan": true}
```

Registry parameters (IS-07, IS-12, the API card, LOGIC): `loops/<n>/playing`, `play`, `loop`, `loop/toggle`,
`<row>/track`.

## Layout

- `rust/`: the Tap plugin, crate `wbs-loops` (a member of the Audio Tap's workspace, mounted at
  `modules/Loop-Player.WBSps.ca`; its own process `ward-beck-loops` when the Tap runs split).
- `web/PL800.ts`, `web/loops.ts`, `web/pl800.css`: the face and its client, for the XTM's CARTS view
  (`src/views/carts-view.ts` in the XTM).
- `rust/examples/use_it.rs`: a small program that uses the engine. `module.json`: the card of the module.
- [TEST.md](TEST.md), [test/module-test.json](test/module-test.json): the tests.

## Licence

Apache License 2.0. Copyright (c) 2016 Tony Kuzub, contributor and maintainer. Ward-Beck Systems is a trademark.
