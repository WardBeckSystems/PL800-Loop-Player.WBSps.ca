# Block diagrams: Loop-Player.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## PL800 Loop Player (five modules of eight files)

Read from: [rust/src/multi.rs](rust/src/multi.rs), [rust/src/player.rs](rust/src/player.rs), [rust/src/decode.rs](rust/src/decode.rs)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| 8 FILES | input | Files of the library, decoded to memory | `loops/N/N/track` |
| RESAMPLE | processor | To 48 kHz by linear interpolation | – |
| PLAY | control | All files start on one sample of the TAI (International Atomic Time) media clock | `loops/N/play` `loops/N/playing` |
| LOOP | switch | On: repeats; off: ends at the end of the longest file; a shorter file wraps on its own length | `loops/N/loop` `loops/N/loop/toggle` |
| SAMPLE LOCKED READ | generator | Position = time since start modulo each file's length | – |
| CHANNEL LAYOUT | mixer | The files take the next channels in turn, 16 in all; more are cut off | – |
| PL800 OUT | output | One 16 channel flow per module, unity gain, no meters | – |
