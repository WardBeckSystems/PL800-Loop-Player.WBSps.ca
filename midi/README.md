# MIDI 2.0 profile: Loop-Player.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `tools/midi2_profiles.py`; do not edit by hand.

## Profile messages (universal System Exclusive sub-ID 2)

| Sub-ID | Message |
|---|---|
| `20` | Profile Inquiry |
| `21` | Reply to Profile Inquiry |
| `22` | Set Profile On |
| `23` | Set Profile Off |
| `24` | Profile Enabled Report |
| `25` | Profile Disabled Report |

## loops (bucket PLAYOUT, 15)

Profile `7D 00 00 0F 01`. Resources: ResourceList, DeviceInfo, State, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

| Parameter | Kind |
|---|---|
| `loops/N/N/track` | text |
| `loops/N/loop` | bool |
| `loops/N/loop/toggle` | action |
| `loops/N/play` | action |
| `loops/N/playing` | bool |
