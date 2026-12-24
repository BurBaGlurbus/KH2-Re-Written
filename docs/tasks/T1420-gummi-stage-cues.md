# T1420: Gummi stage cues: scripted view turns, alerts, fades and voice lines (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode), with #164's Gummi items. |
| **Owner** | Gummi finish thread, 2026-12-19. |
| **Prerequisites** | T1326 (the field and its view modes), T826 (the stage script's zones), T1172 (the flight's sound). |
| **Build/source identity** | worktree branch `gummi-finish` off local main ee43beb5; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

The stage file's script section has seven tables (FUN_1401efb50). Tables 0 to 2 (zones, spawn groups, paths) were
built. Tables 3 to 6 are 16-byte cues: +2 the zone's group id, +4 kind, +5 sub, +6/+7 a level range, +8 a value.
When a zone starts, FUN_1401ec470 makes one object per matching cue. FUN_1401ee780 runs each list once in the same
frame, then frees it.

- **Table 3, gb::CAMERAC (FUN_1401ee3f0).** Only cues whose level range holds FUN_140151ae0 count. Kind 0, 1, 2 and 3
  name modes 0, 2, 1 and 3. While the ship is alive (FUN_1401ffdd0: +0x5d8 != 4), the field turns to that mode:
  - the next mode (FUN_1401ea120),
  - the mode before (FUN_1401ea150),
  - or the opposite mode (FUN_1401ea0d0, marked backwards when +5 is 0).

  It then sets the field's bit 3 (FUN_1401e9ef0). Nothing but the field's reset (FUN_1401e9a40) clears that bit, so
  from a stage's first camera cue on the pad cannot turn the view. Level-1 and level-2 stages all have a camera cue in
  zone 0, so their turns are all scripted. Level 3 has camera cues only in gm01c (levels 1..1, never taken) and gm08c
  (its last zone).
- **Table 4, gb::ALERT (FUN_1401f4370 / 4320 / 43c0 / 4410 by kind).** Only cues whose level range holds the level
  count. Each sets a bit of DAT_140aee5fc (DAT_140aeb5b0 + 0x304c) by the turn from the current mode to the cue's
  mode: 0x20 the next, 0x10 the opposite, 0x40 the one before.
  - FUN_1401f56d0 (run by the lock-on system FUN_1401f5000) owns three marks of SEQD 5, made in its state 1: groups
    0x22, 0x1f and 0x25, resting on 0x23, 0x20 and 0x26.
  - A bit plays its mark's flash (0x1b, 0x1a, 0x1c) and makes a pop (0x2a, 0x28, 0x2c) with sound 0xf36ad, 0xf36ab or
    0xf36ac.
  - The pop lasts 60 ticks (0x42700000). While the field turns (FUN_1401e9ae0) the timers are zeroed. A pop out of
    time plays its close group (0x29, 0x27, 0x2b) and is freed when that ends (FUN_1401f3b30).
- **Table 5, gb::FADEC.** A fade of the stage's own set (DAT_140af7408, param 3 clear). Kind 0 fades in and kind 1 out.
  Sub 0 is white and sub 1 black (FUN_14020f4f0 / FUN_14020f190 in, FUN_14020f580 / FUN_14020f220 out). The length
  is +8 as a float. Only routes 4 to 6 have them.
- **Table 6, gb::EX.** A kind other than 0 plays that line of the party's voice bank (FUN_140217c20 -> FUN_140212420
  at the ship). A value above 0 plays that sound (FUN_140212650), for example 0xf3733/0xf3734 on routes 4 to 6.

**FUN_140151ae0** returns DAT_140716c04. Only FUN_140151b50 writes it: mission select's decide (FUN_14024e9e0) stores
the row + 1, so it is the mission's level 1..3, not a game difficulty. The rewrite had it fixed at 1. That was harmless
for the spawn groups, which all range 1..4, but wrong for the cues and the low-HP heal rule (T1346: `difficulty < 2`).

## Changes [Rewrite]

- `data::gummi_stage::Cue` and `Stage::cues(k)` read tables 3 to 6.
- `gummi::enemy`:
  - `CueTable` and `Cue`;
  - `Script::cues`;
  - a zone's start emits `Event::Cue` for each of its cues. The camera and alert cues are filtered by the level range.
- `gummi::rail::Field`:
  - `cue_mode` maps a cue's kind to its mode;
  - `turn_to` gives the turn from the current mode;
  - `opposite_way(backwards)` is FUN_1401ea0d0 with its flag;
  - `scripted_turn` is FUN_1401ee3f0.
- `main::gummi_flight`:
  - `stage_cue` runs each cue and logs `gummi_cue`;
  - `stage_fader` / `stage_fade` hold the stage's fade, drawn in `draw_fade`;
  - `alert` holds the tick's alert bits;
  - the script and the prizes' low-HP rule take the flight's level in place of the fixed 1.
- `visual::gummi_hud::FlightHud::alert` handles the three marks and their pops. `gummi_flight::hud::tick` calls it,
  queues the pops' sounds and logs `gummi_alert`.

## Runs

| Run | Result |
|---|---|
| `cue1` (route 1-1, autoplay, to the goal) | 1 voice cue (line 21 at tick 683, played) and 9 camera cues. Turns ran 0→1 (2487), 1→2 (4371), 2→0 (5102), 0→2 (7876) and 2→0 (8420). Each turn followed its alert about 60 ticks earlier (`gummi_alert` bits 0x20, 0x20, 0x10, 0x10, 0x10, with sound 997035/997037). The flight reached the goal (tick 9491, score 38834). |
| `cue2` (captures 2440, 2470) | 2440 shows the red "ALERT!" pop and the left mark lit before the turn to the left-side view. The three bracket marks rest at the left, right and bottom edges. |

Run folder: `%USERPROFILE%\kh2-issues-out\gummi-finish\runs` (`gummi.sh <tag> <captures>`).

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- `cargo fmt --all --check`: PASS for the changed files (main's `test_room/summon.rs` is unformatted on main and was
  left alone).
- `cargo clippy --all-targets --locked -- -D warnings`: FAIL on main's own files (`data/worlds.rs` 2,
  `test_room/boss.rs`, `test_room/reaction_command.rs`, `world_map/made.rs`). `-p gummi -p visual -p main --no-deps`
  finds nothing in the changed files.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The stage fade's set (DAT_140af7408) is drawn under the first set's cover. Its own update and draw were not
  traced.
- [I] Nothing else is taken to clear the field's bit 3: every routine of the field module was read, but a write through
  another pointer was not ruled out.
- [I] The resting marks show from the HUD's first frame. In the game FUN_1401f5000's state 1 makes them when
  FUN_1401f4530 starts the lock-on system.
- [Not built] Bits 2, 4 and 8 of +0x304c: counts of the lock-on slots' flags 0x10/0x20/0x40, the marks' other use.
- [Not built] The voice line's place: FUN_140212420 passes the ship's place, but the flight's voice plays unplaced, as
  before.

## Verdict

PASS at build and unattended-run level (route 1-1). NOT RUN against the installed game.

## Next

The dodge's mirror (FUN_1401e9a90 callers) and the enemy routines that switch on the view mode.
