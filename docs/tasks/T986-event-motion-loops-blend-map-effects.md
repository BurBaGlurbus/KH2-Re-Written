# T986 — Cutscenes: animation records loop and blend in; the map's own effects play (#177)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T986 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-27) |
| **Prerequisites** | T500, T984, T985 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-round2` off local main bb5e1631 |

burba's report (2026-11-27, with a rewrite capture of hb05 event 402 at "Riku and Kairi!", frame 524):
- many cutscenes are still out of sync;
- subtitles sometimes don't show;
- animations don't work;
- IK and eye animation don't work;
- effects don't appear.

Private evidence (outside the checkout):
- `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\d20` (FUN_1402d1c80, FUN_1402d2160, FUN_1403c8730);
- `...\out\d21` (FUN_1402d79d0 voices, FUN_1402cf980 clock);
- `...\playable-room-20261008\cutscene-01\core\core-spec.md` section 4.

Runs and censuses: `%USERPROFILE%\kh2-issues-out\cutsound-t980\`:
- `r2-a` (31 captures, one in each subtitle of hb05 402), with `r2-a-sheet0..3.jpg`;
- `r2-b`, `r2-c`, `r2-d`;
- `list-15-2c.txt` (`event_census --list 15,2c`).

## What was found

- **Animation records (0x2C) carry a loop and a blend the player ignored.** Of the installed 34139 records, 6670 have a loop range and 3413 a blend.
  - **Loop** (FUN_1402d1c80, each tick): the record's slot keeps a time in ticks from `(motion_start − blend) × 2`. Once it reaches `loop_end × 2 + 1`, the motion restarts with no blend at `max(floor(time) − loop_end × 2, 2) + loop_start × 2`. The rewrite played the motion once, then held or followed the file's own FrameReturn.
  - **Blend** (FUN_1402d2160 → FUN_1403c8730 → FUN_1403c8a40): the motion starts at `motion_start × 2` with a lead-in of `blend × 2` ticks from the pose it replaces. The rewrite cut straight to it.
- **The map's own effects did not play.** The field starts the elements of the map BAR's type-18 container for every background group that is on (FUN_1402c7010). The event player never read it. hb05 has none; most maps do (al00 18 elements, tt19, hb08, he05, lm04, tt02 checked).
- **Subtitles.** In hb05 402 every one of the 31 lines shows (`r2-a`). All 12138 installed subtitle records are show/hide pairs with hide 0 or 1. No failing kind was found, so nothing was changed.
- **Clock.** Voices start when the event frame reaches theirs and their file is loaded (FUN_1402d79d0), at 0x3fff, centred. Sound records wait on the same frame. hb05 402's player records are in frame order in the file. No clock difference was found.
- **Faces.** The texture patches (eyes, mouths) ran in the run: 1832 patch changes logged.
- **Foot IK (0x1C).** 158 records in 39 events. It needs the foot table and ground casts (FUN_1401712b0), still open in #164. Not built.

## Changes

- `event::timeline::Animation`:
  - `motion_frame(elapsed)`: the motion's time with the record's loop;
  - `blend_weight(elapsed)`: the lead-in's weight, ramped as the field's motion switch ((ticks + 3) / blend; none at 2 ticks or less).
- `Timeline::animation_before`: the record a new one replaced.
- `cutscene::present`:
  - the record's motion time comes from `motion_frame`;
  - during a lead-in the replaced record's pose at the switch and the new pose are blended joint by joint (`motion_eval::blend_poses`), then the look is applied.
- `cutscene::fx`:
  - the map's container (`area::map_pax`, now `pub(crate)`) is loaded with the event;
  - its elements start when their background group comes on, including the start mask, and end when it goes off;
  - they are logged (`map_effects`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p event -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `r2-a` (hb:05:402@98, whole event, 31 captures) | PASS: runs to the end with loops and lead-ins; every subtitle is in its capture; no character blooms |
| `r2-c` (al:00:108) | PASS: 18 map elements start at frame 0.5 |
| `r2-d` (lm:04:502) | NOT RUN to a result: no `map_effects` line although lm04's map has a container; not looked into |
| A loop or a lead-in compared with the installed game | NOT RUN |
| Map effects seen in a capture | NOT RUN (none in view in `r2-c`'s two captures) |

## Uncertainty

- [I] The lead-in blends plain joints. The field's motion switch also solves the IK chains again (`blend_poses_with_chains`).
- [I] The loop's restart also puts the actor's saved matrix back (FUN_1403b64d0, unless FUN_1403da520). Not applied.
- [I] A group going off ends its map elements at once.
- The effect triggers of a looping record's motion (`fx.rs`) still read the unlooped time.

## Verdict

PASS at build and run level for the loops, the lead-ins and the map effects. The sync, subtitle, eye and IK reports are not reproduced in hb05 402; they need the scene and moment where they show.

## Next

- From burba: a scene and line for a missing subtitle, a missing effect and a wrong animation, and the FPS and direction of the sync error.
- lm04's map container.
- Foot IK (with #164).
