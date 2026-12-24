# T987 — Cutscenes: a face record without an image shows the texture's own pixels; motion ranges ask for face animations (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T987 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-27) |
| **Prerequisites** | T500 (TEXA playback), T986 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-eyes` off local main d4205439 |

burba (2026-11-27): Donald's and Goofy's eyes are sometimes not correct; they sit at their default position.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`:
- `d22` (FUN_1403cd890, FUN_1401a8a20, FUN_1401c0580, FUN_1401c0310, FUN_1401c0750);
- `d23` (FUN_14040d810, the range trigger switch);
- `d24` (FUN_1401bfe60, FUN_1401c0160);
- `d25` (FUN_1401d2410, a draw that patches the texture);
- `texa-fns.txt` (the routines of kn::TEXAnmWork).

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\`: `eyes-a` and `eyes-b` (the patch tables of p_ex020 / p_ex030 printed), `eyes-c` (after), `eyes-compare.jpg`.

## What the exe does

- **A frame record's low nibble.** The draw asks FUN_1401bfe60 for the current record's pixels and patches the texture only when it gets some (FUN_1401d2410 → FUN_1401a05a0). FUN_1401bfe60 gives pixels only for nibble 0. For any other record nothing is patched, and the texture's own pixels show.
- **Durations.** Every record, nibble 0 or 1, lasts a random time in `dur_min..=dur_max` (FUN_14019bed0 in FUN_1401c0750 and FUN_1401c0310).
- **Donald (p_ex020) and Goofy (p_ex030)** have one face patch each (96×80 and 80×80 at (0,0)).
  - Their default animations (12 and 11) are: two blink images, then a nibble-1 record for 100..300 ticks, then a jump back.
  - The nibble-1 record carries image 0 in its image field. The rewrite painted that image for the whole wait.
- **Range trigger 0x17** (FUN_14040d810 → FUN_1403cd890 → FUN_1401a8a20 → FUN_1401c0580): each tick a motion is inside the range, every node whose id map holds the number plays that animation (flag 4) in place of its idle one. FUN_1401c0310 goes back to the idle one the first tick nothing asks. An animation that becomes current starts at its first record (FUN_1401c0750); one that already is current plays on.

## Changes

- `data::model_texture_play`:
  - `Shown` (a patch image, or the texture) and `Patch::shown_at`, with every record at its midpoint duration;
  - `copy_texture` / `restore` for the texture's own pixels under a patch;
  - `image_at` is unchanged for its other users.
- `cutscene::texa`:
  - each patch keeps the texture's own pixels (taken before the first paint) and puts them back for a record without an image;
  - each patch keeps its current animation and when it became current, so an idle command that names the animation already playing doesn't restart it;
  - range trigger 0x17 of the actor's motion overrides the idle animation while the motion is inside the range.
- `cutscene::load`: the 0x17 ranges of every event motion (`Loaded::texture_ranges`, in the load summary).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `eyes-c` (hb:05:402@98 to frame 800) against `r2-a` at frames 450 and 524 (`eyes-compare.jpg`) | PASS: Goofy's and Donald's eyes show the texture's own eyes between blinks (before: image 0, pupils up); the log shows `image: null` for the wait record; Sora's mouth is closed at 450 (Goofy's line) |
| A motion with a 0x17 range in an event | NOT RUN: hb05 402's motions have none (`texture_ranges` empty) |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The same record rule applies wherever `image_at` is still used (the world map's faces, the crown page). Not changed here.
- Range trigger 0x17 is not run in the field (#163 lists it).

## Verdict

PASS at build and run level for the record rule; the range trigger is NOT RUN in a scene that has one.
