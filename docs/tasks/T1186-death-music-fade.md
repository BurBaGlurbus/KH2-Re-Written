# T1186 — The music fades out when Sora falls, as the installed game does

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator ("when Sora dies, the music slowly fades
out until the game over screen appears", matching the original's timing and curve). Gate: development of the test
room only; no gate moves. Prerequisites: T140 (the game over), T1181 (its list; layout unchanged here). Build identity:
local `main` at `cc4f3155` plus this change, Rust 1.99.0 Windows MSVC, a release build (other threads' uncommitted
edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at the run; the install was only read.

Private evidence (outside the checkout):
- plain headless Ghidra 12.1.4 on the installed executable (project copy `ghidra-kh2-c5`, read-only), outputs in
  `%LOCALAPPDATA%/KH2FinalRewrite/research/bgm-death-20261205/out` (`d1`..`d5`, `a1`, `a2`, `v1.txt`, `v2.txt`);
- the T140 decompiles in `%LOCALAPPDATA%/KH2FinalRewrite/research/game-over-20261016/out`;
- the tour log and captures under the session scratch folder (`go-tour1.jsonl`, `go-tour1/`).

## Findings

- Sora's death handler FUN_140404d60 makes the game-over task (FUN_1403fcd20 -> FUN_1403fc7a0). Its constructor calls
  FUN_140155800 before it plays se000 sound 0x13: the field music manager is switched off (DAT_140abad18 saved and
  cleared), then FUN_1401dc100(0x3c0) and FUN_140155750.
- FUN_1401dc100(n) calls FUN_1401df310(slot, 0, n) for BGM slots 0 and 1, then FUN_1401df740(-100, -1, 0, 0, n)
  (FUN_140139470: buses 2, 5, 6, 7 and 8 get the same fade, FUN_14007fcc0) and FUN_1401df2f0.
- FUN_1401df310 (disassembly): volume = level / 16383.0, time = units / 240.0 * 1000.0 ms (constants at 0x1405b4b30,
  0x1405b4b20, 0x140623c08). So 0x3c0 = 4000 ms. With volume 0, FUN_1401388f0 calls FUN_1400818b0(sound, 4000), a stop
  after a fade: the stream sound's stop (vtable +0x20, FUN_1400bdc50) sets its volume to 0 over the time (vtable +0x70,
  FUN_1400be450 -> FUN_1400861a0) and ends when it is silent.
- FUN_1400861a0 sets a straight ramp (step = (target - current) / ms); the curve kind is the time's top 4 bits, 0 here,
  so FUN_140086260 returns the plain linear value. Music takes no volume curve (FUN_14007aab0, sound-engine spec 1.7).
  The fade is linear in amplitude from the track's level to 0 over 4.0 s.
- FUN_140155750 fades the room's ambient bed over 0x1e0 units (2 s) and forgets it.
- When the game over ends by Reraise or Mickey, FUN_140155790 restores the manager, starts slot 0's track from its top at
  0x3000 (FUN_1401dc2c0) and starts the ambient bed again (FUN_140155380). A Continue reloads the room, which starts both.

## Change

- `room_music`: while the game over runs, both music slots fade to 0 over `DEATH_FADE` (4.0 s) once, linearly, and stop;
  the field/battle switch is off. When the game over ends, the field track starts again from its top in field state.
- `game_over`: the room's ambient bed is taken at the fall (room_sound fades a changed bed over 2 s) and put back when
  the game over ends (Reraise, Mickey, Continue).
- The game-over screen, its list and its timing are unchanged.

## Checks

- `cargo fmt` on the two files, `cargo clippy -p main --locked -- -D warnings`: PASS.
- `cargo build --locked --release -p main`: PASS.
- `--game-over-tour` (arena-07): `game_over_start` at field tick 90, `bgm_death_fade` (4.0 s) at tick 91, the list at
  real tick 334 (5.6 s after the fall, so the music is silent 1.6 s before the screen), Continue, `game_over_end`, then
  `bgm_after_game_over` and `bgm_start` of the field track. PASS at run level by the log. The tour room has no ambient
  bed, so the ambient part was NOT RUN.
- No unit test covers room music (the suite was cut to two tests in T706); none added, none run.
- Listening by a person: NOT RUN.

## Uncertain

- The fade starts one tick after the fall here (the music system runs after the game-over tick).
- The SE buses 2, 5, 6, 7 and 8 also fade over 4 s in the exe; which sounds those buses carry was not traced, so they
  are left as they were.
- When the field track restarts after a Continue: here when the reload fade ends; in the game, when the reloaded room's
  music starts [inferred].

## Verdict

PASS at run level for the music fade. Next: trace the SE buses FUN_140139470 fades, and Drive-form KOs
(FUN_14040caa0), which this task does not cover.
