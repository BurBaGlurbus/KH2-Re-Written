# T1521: Test aid: a story run faster than real time (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1521 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1497, T1515 |
| **Build/source identity** | KH2RW from local main at e6aec24e plus this change (and other threads' uncommitted work in the same checkout); no exe reading in this task |

## What it is

The unattended run of the whole story took 5 to 6 hours, about half of it waiting for ticks at
60 a second and most of the rest loading. The owner asked for the game itself to run faster
in the test.

## Change

Test aid only: `KH2RW_STORY_SPEED=<n>` or `max`. Without it nothing here runs.

- `source/audio/src/test_pace.rs` (new), `source/visual/src/frame_limit.rs`: every frame is
  exactly one simulation tick, and frames come `n` times as fast or as fast as the PC can. What
  a tick does is the same as in play. `host.rs` keeps it across every hand-over between the
  field, events, the title, the world map, the Gummi flight and the ending.
- Bound to ticks for the test, being bound to real time in play:
  - the game's clocks read from the frame time (fades, the loading screen, clean-up);
  - sound: no device is opened, and each tick every output mixes a 60th of a second and drops
    it, so voices, jingles and movies with sound end on the tick they would in play.
- Kept at 1x, because they wait on a worker thread: the loading screen, any screen held black
  for a load and the read of a mission's script. So the work takes no more ticks than in play.
- Left on real time: movies with no sound of their own. (The run skips its events, so none was
  met.) A few reads that finish in the background with nothing waiting for them (enemy sound
  and effect banks, Drive kits, the rooms next door) land some ticks later than in play.
- `source/visual/src/test_draw.rs` (new): ten pictures a second are drawn, not one a tick.
  Windows holds a covered window to the monitor's rate, which held the ticks too. The other
  frames leave the window out of the renderer, and the world is handed to the renderer every
  other frame only (never while frames are held at 1x); the game's systems run every frame. It
  logs a `test pace:` line every ten seconds with the speed reached and where the time went.
- Loading, for the test: checked 1 MiB package chunks are kept for the whole run, so the same
  data is not hashed again at each load (`probe_source.rs`; each read is still made from the
  file and compared). The story walk is made once a run, not at each world map visit
  (`story_drive::walk`).
- `KH2RW_TEST_NO_HD=1` (its own switch): maps, models and effects are read as if they had no
  remaster pictures, which are a large part of each load (`replacement_payload.rs`,
  `model_inspection.rs`, `object_effect.rs`, `path_lookup.rs`). The menus and the HUD keep
  theirs, having no original to fall back to. A run with it says nothing about how remaster
  textures load or look.
- One picture a room is kept and none of the other parts.


## Measured

Steps 200 to 246 of the walk (30 distinct steps with fights, a mission, 32 named events, five
world map visits and two Gummi flights), the same stretch each time, one game at a time:

| Run | What | To step 246 |
| --- | --- | --- |
| `slowC` | 1x | 1439 s |
| `fastD` | `max`, before the every-other-frame hand-over and the no-HD switch | 637 s (2.3x) |
| `fastG` | `max`, all of it, T1523 too | 483 s (3.0x) |
| `fastH` | the same with T1524 (party loaded), quieter PC | about 365 s (3.9x) |

`fastH` went on from step 200 to 716 in 3534 s. The times vary with what else the PC does:
`fastC`, with other builds running, was slower than 1x.

## Checks

| Check | Result |
| --- | --- |
| The same 32 named events in the same order in all four runs | PASS |
| Story flags of the saves kept at the same places, 1x against fast | PASS, 0 bytes differ |
| Other bytes of those saves | 8 to 20 differ: checksum, munny, play time, HP, EXP and kill counters, an item count |
| How each step was done | played 51 to 55, stood in 13 to 17; the fights at steps 200, 209, 214, 218, 227 and 240 went differently |
| Error lines | 0 in every run |
| Normal game without the variables | the changed code is behind `test_pace::on()` or its own variable; a run by hand NOT RUN |
| `rustfmt --check` on the touched files, `cargo clippy` on `data`, `audio`, `visual`, `main` | PASS for the touched code. `-D warnings` over the workspace FAILS on older code in `worlds.rs`, not touched here |
| Test suite | NOT RUN (project rule) |

Evidence: private run folders `slowC`, `fastC`, `fastD`, `fastG`, `fastH` (outside the checkout).

## Uncertainty

- The builds held other threads' uncommitted work; this commit alone was not built.
- `UNTIL` and the time limit of the private run script did not close `fastG` and `fastH` on
  time; that is the script, not the game.

## Verdict

PASS as a test aid. Next: T1522.
