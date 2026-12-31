# PL800 Multi-track Loop Player

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### PL800 Loop Player (five modules of eight files)

```mermaid
flowchart LR
    PL800__files(["8 FILES"])
    PL800__resample["RESAMPLE"]
    PL800__play[["PLAY"]]
    PL800__loop{{"LOOP"}}
    PL800__render(["SAMPLE LOCKED READ"])
    PL800__layout(("CHANNEL LAYOUT"))
    PL800__output(["PL800 OUT"])
    PL800__files --> PL800__resample
    PL800__resample --> PL800__render
    PL800__render --> PL800__layout
    PL800__layout --> PL800__output
    PL800__play -.-> PL800__render
    PL800__loop -.-> PL800__render
```

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **PL800 Loop Player** | EIGHT FILES STARTED ON ONE SAMPLE | [#carts-2](https://xtm.wbsps.ca/#carts-2) | new module | [wbs-loops](https://github.com/WardBeckSystems/PL800-Loop-Player.WBSps.ca/tree/main/rust/src) |
<!-- /made:top -->

Five multi-track loop players for the Ward-Beck XTM and the Ward-Beck Audio Tap, in PLAYOUT ▸ CARTS: PL800 1 and 2 in
bucket 1 (after the PL400 cart players), PL800 3 to 5 in bucket 2. TAI means International Atomic Time. MXL means Media
eXchange Layer. Each PL800 holds a group of up to **eight files of 1 … 16 channels**, kept wide, and
starts them all on **one TAI sample** (the MXL clock): crowd beds in 5.1 for a venue, an 8-track walk-in, stems that
must start on the same sample. The group loops without a seam, and goes out as **one 16-channel flow**.

From the DSP Modules Audit of 2026-12-13 (2026|59), item 2.11
([XTM.WBSps.ca#134](https://github.com/WardBeckSystems/XTM.WBSps.ca/issues/134)).

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

### PL800 Loop Player

#### What it is for

The PL800 starts up to eight sound files on the same sample and repeats them as one group. Use it for crowd beds, walk-in music or stems that must stay together.

#### How it works

Each of the eight rows holds one file with 1 to 16 channels. The rows fill one flow of 16 channels from top to bottom, at 48 kHz, and the numbers beside a row show its channels. The Audio Tap plays the group. A shorter file repeats under the longest one, and the loop has no gap. The Tap keeps the rows after a restart.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Top screw** | Reads the folder Music/Loops again. |
| 2 | **Eye** | Shows the level of the channels as a picture. |
| 3 | **Row screens 1 to 8** | Show the file of each row. A click opens the list with EMPTY, the folders and the files. The name is green while it plays. |
| 4 | **Channel numbers** | Show which channels of the flow the file takes. |
| 5 | **Time screen** | Shows the time of the group and its length. |
| 6 | **PLAY** | Starts all files from their first sample. Push it again to stop. It is lit while the group plays. |
| 7 | **LOOP** | Repeats the group. It is in at the start. Put it out while the group plays, and the group stops at the end of this pass. |

#### How to play a crowd bed

1. Copy the files into the folder Music/Loops.
2. Push the top screw.
3. Click the screen of row 1 and pick the file.
4. Make sure that LOOP is lit.
5. Push PLAY.

**Result:** The bed plays without a gap until you stop it.

#### How to start a set of stems together

1. Put the stems in one folder inside Music/Loops.
2. Push the top screw.
3. Click the screen of row 1 and pick the folder.
4. Read the channel numbers beside the rows.
5. Push PLAY and set the levels in your mixer.

**Result:** The stems fill the rows in the order of their names and start on one sample.

#### How to end a loop at the end of the music

1. Push LOOP while the group plays, so that it goes dark.
2. Let the group play to its end.

**Result:** The group stops by itself at the end of the pass.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| A row does not play, and its channels do not show. | The rows above it already use the 16 channels. | Set a row above it to EMPTY, or move the file to another PL800. |
| Voices count numbers when you did not pick a file. | PL800 1 and PL800 2 hold counting voices at the start. | Pick your own files, or set the rows to EMPTY. |
| A new file is not in the list. | The Tap did not read the folder again. | Push the top screw. |
| The face is dark and nothing moves. | The Audio Tap does not run on this computer. | Start the Ward-Beck Audio Tap. |

#### Good to know

- The bucket CARTS has five PL800 modules. Each one has its own flow.
<!-- /made:manual -->

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the PL800 Loop Player" height="560">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: CARTS in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number PL800 for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#carts-2](https://xtm.wbsps.ca/#carts-2). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

1. SET sound files in your folder Music/Loops.
2. PUSH the top screw to read that folder.
3. PICK a file on each red screen.
4. SET LOOP on to repeat the group.
5. PUSH PLAY. All files start together.
6. WATCH the time run. PLAY stays lit.
<!-- /made:use -->

Put your files in `~/Music/Loops` on the computer of the Audio Tap. Open **PLAYOUT → CARTS** in the XTM.

- On a new installation, PL800 1 and 2 loop sixteen built-in counting voices (the folder `WBS Count`). Track n says
  the number n. Pick other files on their rows to replace them.
- A folder in the row menu fills the rows from that row with the files of the folder, in name order.

- LOOP is on at the start. Turn it off to play the group one time.
- The files take the channels of the flow from the top row down. The numbers beside each screen show them.
- A shorter file repeats under the longest one.

The library of each row also lists the sample tracks (`SHLOCK/`). No row takes one by itself.

## Controls

| Control      | What it does |
|--------------|--------------|
| 8 rows       | each a red dot screen with its file; a click opens the loop library to pick another (or EMPTY). Beside it, in silk, the flow channels the file lands on (1-8, 9-16 …). Green while the group plays |
| time screen  | the time into the pass, and the pass (the longest file) |
| PLAY         | every file of the group from its first sample, together (50 ms ahead of now, on one TAI sample); again: stop |
| LOOP         | latched: the group starts again without a seam. Off while it plays: it ends the pass it is in |
| top screw    | RESCAN the loop library |

## Ins and outs

<!-- made:io -->
| Module |  | Flow | Channels | Rate |
|---|---|---|---|---|
| PL800 | out | `wbs-loops-pl800-<n>` | – | – |

Control by a protocol: each line of [Parameters](#parameters) has the same path in NMOS IS-12, NMOS IS-07 (a tally), Ember+ and SMPTE ST 2138. By RPC, `loops/1/playing` is `GetLoops1Playing`; by OSC, the address `/loops/1/playing`.
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. The answers below are from a Tap with no settings, cut where "…" stands. Send a body with `curl -s localhost:8467/<route> -d '<body>'`.

**`GET /api/loops`**

```json
{
  "running": true,
  "dir": "~/Music/Loops",
  "library": [],
  "modules": [
    {
      "flow": "wbs-loops-pl800-1",
      "playing": false,
      "loop": true,
      "pos_s": 0,
      "secs": 0,
      "…": "1 more key"
    },
    "… 4 more"
  ],
  "error": ""
}
```

**`POST /api/loops`**. The answer is the new state, as `GET` gives it.

```jsonc
{"loop":0}
```
<!-- /made:api -->

## Parameters

<!-- made:params -->
| Path | Label | Kind | Range | Unit | Step |  |
|---|---|---|---|---|---|---|
| `loops/<n>/playing`, n = 1 … 5 | PL800 1 · PLAYING | bool | true, false | – | – | get |
| `loops/<n>/play`, n = 1 … 5 | PL800 1 · PLAY / STOP | action | – | – | – | fire |
| `loops/<n>/loop`, n = 1 … 5 | PL800 1 · LOOP | bool | true, false | – | – | get |
| `loops/<n>/loop/toggle`, n = 1 … 5 | PL800 1 · LOOP KEY | action | – | – | – | fire |
| `loops/<n>/<m>/track`, n = 1 … 5; m = 1 … 8 | PL800 1 ROW 1 · TRACK | text | – | – | – | get |

All of them, with their values now: `GET /api/params`.
<!-- /made:params -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-loops`](https://github.com/WardBeckSystems/PL800-Loop-Player.WBSps.ca/tree/main/rust/src)

| Public item | What it does |
|---|---|
| `fn status() -> Value` | Gives the state for GET /api/loops. |
| `fn devices() -> Vec<wbs_plugin::Device>` | Gives the devices (GET /api/plugins): PL800 1 … 5. |
| `fn post(body_fields: &Map<String, Value>) -> Result<Value, String>` | Does one POST /api/loops: each key of the body that it knows, in a fixed order. |
| `const FILES: usize = 8` (`multi`) | The files in a group. |
| `const CHANNELS: usize = 16` (`multi`) | The channels of each PL800 flow. |
| `struct Wide` (`multi`) | One decoded file, kept wide: `data[ch][frame]` at the flow's rate. |
| `fn channel_count(&self) -> usize` (`multi`, `Wide`) | The channels of the file. |
| `fn frames(&self) -> usize` (`multi`, `Wide`) | The frames of the file. |
| `struct Group` (`multi`) | One group: its files, the TAI sample it starts on, and the sample it stops on (None: it loops on). |
| `fn layout(&self) -> [(usize, usize); FILES]` (`multi`, `Group`) | Gives the first flow channel and the channel count of each file (0 for an empty row or one past channel 16). |
| `fn longest(&self) -> u64` (`multi`, `Group`) | Gives the frames of the longest file (the group's loop when its files differ). |
| `fn play(&mut self, at: u64, looped: bool)` (`multi`, `Group`) | Starts the group on TAI sample `at`: looped, or once through its longest file. |
| `fn stop(&mut self)` (`multi`, `Group`) | Stops the group. |
| `fn set_loop(&mut self, looped: bool, now: u64)` (`multi`, `Group`) | Turns the loop on or off at TAI sample `now`. |
| `fn playing(&self, time: u64) -> bool` (`multi`, `Group`) | True while the group sounds at TAI sample `t` (started, and not past its stop). |
| `fn position(&self, time: u64) -> Option<u64>` (`multi`, `Group`) | Gives the place of the group in its pass at TAI sample `t`, in frames of its longest file (None: stopped). |
| `fn render(&self, at: u64, out: &mut [Vec<f64>])` (`multi`, `Group`) | Adds the group into `out` (CHANNELS planar buffers of one length) for TAI samples `at` … `at + n − 1`. |
| `fn start()` | Loads the rows and starts the write loop of the five PL800 flows. |
| `fn plug()` | Plugs the loop players into the host, and starts them 3 s later. |
| `fn library_folder() -> PathBuf` | Gives the library folder: WBS_LOOPS_DIR, else ~/Music/Loops. |
| `const SAMPLE_RATE: u32 = 48_000` | The sample rate of the PL800 flows, hertz. |
| `const MODULE_COUNT: usize = 5` | The number of PL800s in CARTS bucket 2. |
| `fn flow_id(module_index: usize) -> String` | Gives the MXL flow id of PL800 `m` (0-based): `wbs-loops-pl800-<m + 1>`. |

### Face

| Export | File | What it is |
|---|---|---|
| `const PL800_SCREEN_COLUMNS` | [web/PL800.ts](web/PL800.ts) | The characters of each row's screen. |
| `pl800Html(moduleIndex, rackBreak)` | [web/PL800.ts](web/PL800.ts) | Draws PL800 `moduleIndex` (0-based); `rackBreak`: it starts a new bucket. |
| `paintPl800(root, moduleIndex)` | [web/PL800.ts](web/PL800.ts) | Updates the screens and PLAY of PL800 `moduleIndex` after each answer of the TAP. |
| `const MODULE_COUNT` | [web/loops.ts](web/loops.ts) | The number of PL800s (CARTS bucket 2) and of rows on each. |
| `const FILES` | [web/loops.ts](web/loops.ts) | – |
| `const folders` | [web/loops.ts](web/loops.ts) | Gives the folders of the library that hold files (a stem set: one pick fills the rows), with their file count. |
| `const loops` | [web/loops.ts](web/loops.ts) | The one client of the PL800s. |

`data-*` handles (the code looks for them): `data-pl8-pick`, `data-pl8-play`, `data-pl8-time`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-pl8`, `data-pl8-eye`, `data-pl8-loop`, `data-pl8-rescan`, `data-rack-break`, `data-rack-units`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-loops` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/Loop-Player.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-loops = { path = "../../Loop-Player.WBSps.ca/rust" }
```

The example [rust/examples/use_it.rs](rust/examples/use_it.rs):

```rust
//! Plays two files of different length as one group, from one start sample, without the Tap, a clock or a disk.
//! Run it: `cargo run -p wbs-loops --example use_it`
use std::sync::Arc;
use wbs_loops::multi::{Group, Wide, CHANNELS};

fn main() {
    let mut group = Group::default();
    group.files[0] = Some(Arc::new(Wide { data: vec![vec![0.25; 480]; 6] })); // a 5.1 bed: channels 1-6
    group.files[1] = Some(Arc::new(Wide { data: vec![vec![0.5; 960]; 2] })); // a stereo stem: channels 7-8
    group.play(1_000, true); // start on sample 1000, looped
    let mut block = vec![vec![0.0f64; 480]; CHANNELS];
    group.render(1_240, &mut block); // adds samples 1240 to 1719
    assert_eq!((block[0][0], block[6][0], block[8][0]), (0.25, 0.5, 0.0));
    println!("layout {:?}, position {:?} of {} frames", group.layout(), group.position(1_240), group.longest());
}
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-loops
cargo run -p wbs-loops --example use_it

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

[rust/examples/use_it.rs](rust/examples/use_it.rs) plays a 5.1 bed and a stereo stem as one group, with no Tap and no
files. Run it in the checkout of the Audio Tap:

```sh
cargo run -p wbs-loops --example use_it
```

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-loops` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a face**: the XTM mounts this repo as `Loop-Player.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/views/carts-view.ts`):

  ```ts
  import { loops, folders, MODULE_COUNT as LOOP_MODS } from '../../Loop-Player.WBSps.ca/web/loops';
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

- **From another program:** `POST /api/loops` with `{"play": [0, 1]}` starts two PL800s on the same sample.
- **The engine alone:** `wbs_loops::multi` (`Group`, `Wide`) needs no Tap, disk or clock. You give it the sample number.
- **In another Tap build:** `wbs_loops::plug()` adds the routes, the devices and the players to the host.
- **The face:** `pl800Html(m)` and `paintPl800(root, m)` in [web/PL800.ts](web/PL800.ts) need the dot matrix and the styles
  of the XTM.

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs Loop-Player.WBSps.ca
```
<!-- /made:test -->

## How it works

- The **library** is a folder of audio files (`~/Music/Loops`, or `WBS_LOOPS_DIR`): WAV (also RF64 and BW64, the forms above 4 GB), AIFF, FLAC, MP3, AAC / M4A,
  ALAC, Ogg Vorbis. Each file is decoded into memory with all its channels (up to 16), at 48 kHz.
- The **engine** (`rust/src/multi.rs`) takes the place of every file from the TAI sample alone:
  `(t − start) mod length`. Nothing counts from block to block, so the files cannot drift apart, the sample after a
  loop's last is its first, and a file put into a playing group (its decode done) joins it in step. A shorter file goes
  round under the longest.
- The **flow**: the files' channels one after another (file 1 from channel 1, file 2 after it …), what passes channel
  16 left out; `wbs-loops-pl800-<n>`, 16 channels, 48 kHz, written on the TAI clock like every Tap transmitter.
- The rows and LOOP keys are kept in `loops.json` beside the Tap's log at each change.
- **A row follows its file.** `loops.json` keeps the path of each file (`tracks`) and beside it its address (`assets`:
  `{track, address: "urn:uuid:…"}`), made from the UUID (Universally Unique Identifier) in the file. A file that was moved or
  renamed is found again at RESCAN and at the start: in the library first, then the asset catalogue of the Tap is asked.
  Another file at the old place is not taken for it, and `error` says so. A file without a UUID keeps only its path. An
  older Tap reads the paths; an older list gets its addresses at the first start.

```text
GET  /api/loops  {running, dir, library: [{path, name, secs, ch}],
                  modules: [{flow, playing, loop, pos_s, secs, files: [{track, name, ch, first, count, secs, ready, error}]}], error}
POST /api/loops  {"play": m | [m, …]} (several PL800s start on the same sample)  {"stop": m}  {"loop": m}
                 {"assign": [m, row], "track": path}  {"assign_folder": [m, row], "folder": path}  {"rescan": true}
```

`m` is the PL800, 0 to 4. `row` is 0 to 7. `"track": ""` makes the row empty. `play` on a group that plays stops it.
`loop` changes LOOP to the other state.

Registry parameters (IS-07, IS-12, the API card, LOGIC): `loops/<n>/playing`, `play`, `loop`, `loop/toggle`,
`<row>/track`.

## Layout

- `rust/`: the Tap plugin, crate `wbs-loops` (a member of the Audio Tap's workspace, mounted at
  `modules/Loop-Player.WBSps.ca`; its own process `ward-beck-loops` when the Tap runs split).
- `web/PL800.ts`, `web/loops.ts`, `web/pl800.css`: the face and its client, for the XTM's CARTS view
  (`src/views/carts-view.ts` in the XTM).
- `rust/examples/use_it.rs`: a small program that uses the engine. `module.json`: the card of the module.
- `rust/samples/count/`: the built-in counting voices.
- [TEST.md](TEST.md), [test/module-test.json](test/module-test.json): the tests.

## MIDI 2.0

The draft profile is [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json) (generated): bucket
PLAYOUT, profile `7D 00 00 0F 01`. MIDI means Musical Instrument Digital Interface.

## Install and deploy

This repository does not install alone.

- **Engine:** build the Audio Tap, which contains this crate (`modules/Loop-Player.WBSps.ca`). Start the new Tap.
- **Face:** the XTM build (`npm run build` in the XTM) contains it. The XTM maintainer publishes the XTM with
  `python3 deploy.py`.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```

## Licence

Apache License 2.0. Copyright (c) 2016 Tony Kuzub, contributor and maintainer. Ward-Beck Systems is a trademark.
