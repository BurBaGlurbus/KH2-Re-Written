# T1173 — The Gummi flight's opening: the approach camera, the launch, the fades and the route's sound (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: the Gummi flight (#142); no gate moves. Prerequisites: T1170, T1172.
Build identity: local `main` at `7ef8b1b5` plus this change, Rust 1.99.0 Windows MSVC, a release build (another
thread's uncommitted edits were in the working tree; this change touches none of their files). Source: the selected
Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_1401e1ba0 (phases 3 to 8), FUN_14020fe90, FUN_14020fe80,
  FUN_14020ff40, FUN_1402102b0, FUN_1401e2750, FUN_1401e2700, FUN_1401e24c0, FUN_1401e3b00, FUN_1401e3340,
  FUN_1401aad20, FUN_1401aadc0, FUN_1403b6f20, FUN_14013fcc0, FUN_140142080, FUN_1401e2c40, FUN_1401e8610,
  FUN_1401e8a30, FUN_1401e7fd0, FUN_1401e8130, FUN_140212460, FUN_140212450, FUN_1402124d0, FUN_140212540,
  FUN_140212380, FUN_140212420, FUN_140217c60, FUN_1401ddde0, FUN_1402be790, FUN_1402be8a0, FUN_1402be8e0,
  FUN_1402c2830, FUN_140211b30, FUN_140211b50, FUN_140211b70, FUN_140211b80, FUN_140233a40, FUN_140206fa0, and the
  floats and tables at 0x1405b5330, 0x1405b5578, 0x1405b53a4, 0x140623bd4, 0x140623bf8, 0x140623bcc, 0x1405b4d44,
  0x1405b4d40, 0x1405b1c74, 0x140623c48 and 0x14072d4f0;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\go1` .. `go3` (`gummi.sh`).

## What was left

The flight began to fly at its first tick, with the HUD up and no opening.

## What the game does

- The battle manager's phases 4 and 5 run FUN_14020ff40 until it returns 0. Only then does the stage move
  (FUN_1401e8130) and the ship start (FUN_140200b50). Phase 6 waits 30 ticks, opens the HUD (FUN_140211b80) and
  goes to play (phase 8).
- FUN_14020ff40's states. Its timer counts each tick and restarts at each change but 6's.
  - 0: the camera's mode 2 (FUN_1401e2750), effect 0x32 of the battle container on the ship (it follows the ship
    each tick, FUN_1402102b0), and sound 0xf36ae (se997 #38), kept.
  - 1: after 120 ticks, the start banner (DAT_14072c5e8). With an unlock notice the opening goes to state 3 instead.
  - 2: once the banner is idle and 120 ticks have passed, the launch:
    - the first sound fades over 30 ticks (FUN_1402124d0);
    - sound 0xf36b0 (#40) plays;
    - a random party voice line plays (FUN_140217c60);
    - the banner closes;
    - the effect is released (+0x91).
    Then state 5.
  - 5: after 150 ticks, state 6.
  - 6: the screen fades to white over 40 ticks, the first sound fades again, and two sounds start:
    - the route's sound (FUN_140212460: se020 number route 1..9, the table at 0x14072d4f0);
    - the music (T1172).
  - 7: after 40 ticks:
    - the camera's rail mode (FUN_1401e2700);
    - the effect is freed;
    - the screen fades in over 60 ticks.
    Then done.
  - Decide skips the waits of states 1, 2 and 5. Skipped in state 2, it goes straight to 6 with the voice only.
- Mode 2's camera (FUN_1401e3340) runs after the rail camera. It turns the eye about the look point in the rail's
  frame, by a Y turn of ±π and a Z turn of ±π/3. Each sign is one draw of DAT_140783ca0 (FUN_1401e3b00). The turns
  move toward 0 at 0.7° and 0.15° a tick and stop there. Each rate falls by 0.95 a tick once its turn is inside 50° or
  40°. The eye starts 180 nearer and comes back out 1 a tick.
- The stage's set-up (FUN_1401e7fd0) runs the stage's update once in state 2, so the stage waits one unit along. At
  0 the rail camera's trail has no direction and puts the eye on the look point.
- FUN_140212450 fades the route's sound over 0x1e0 / 240 s (2 s) at the goal and on the ship's destruction.

## Changes

- `gummi::goal::Opening`: FUN_14020ff40's states and waits, with its steps.
- `gummi::rail::Approach`: mode 2's camera. `Orbit` and `Approach` share the eye's turn.
- `gummi_flight`:
  - The opening runs first. The stage starts one unit along and waits, and the ship waits too.
  - The steps start and stop the sounds (the first one under its own key), the effect (`fx`), the fades, the
    route's sound and the music.
  - The HUD opens 30 ticks after the opening.
  - The goal and the destruction fade the route's sound over 2 s.
  - The unattended input counts from the flight's start.
  - The logs are `gummi_opening` and `gummi_opening_view` (every 60 ticks).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p gummi -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| release build | PASS |
| `go1` / `go2`: route 1-1 with the stage at 0 | FAIL, then fixed. The screen was white through the opening: the eye sat on the look point (logged), so the approach had nothing to turn |
| `go3`: route 1-1, stage one unit along, `KH2RW_GUMMI_DESTROY=1400`, captures 5..470 | PASS. Start at 1, Launch at 243, FadeOut at 395, Play at 435. se997 #38 and #40 and se020 #1 were found and played, and the music started at 395. The captures show the warp effect (element 0x32) with the camera swinging round it, the white-out at 420 and the HUD coming in at 470. The ship is destroyed at 1400 and the sequence follows |
| Decide's skip | NOT RUN |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The skip reads bit 4 of FUN_14039b780(0) (Decide). It is taken as the flight pad's decide press.
- Not built:
  - the start banner (DAT_14072c5e8), taken as always idle;
  - the unlock notice (state 3, FUN_140233a40);
  - the party voice line (the voice bank FUN_140212380 loads).
- The flight draws no ship model, so the effect stands at the ship's place on the rail frame, as the hits' do.
- FUN_1401e7cd0 / FUN_1401e7df0 also pause the stage's map pieces during the opening (FUN_140206fa0). Here the
  stage's pieces are drawn as before.

## Verdict

PASS at run level; the skip and a side-by-side NOT RUN.

## Next

#142: the start banner and the voice line; state 5's return.
