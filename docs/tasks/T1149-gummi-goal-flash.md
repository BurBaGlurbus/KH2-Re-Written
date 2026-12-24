# T1149 — Gummi flight: the goal's white flash clears the enemies, and the screen fades to white (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the Gummi flight only; no gate moves. Prerequisites: T901 (the goal sequence), T903. Build
identity: local `main` at `c9f46a77` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target
folder outside the checkout (another thread's uncommitted edits were in the working tree; this change touches none of
their files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\gh1` .. `gh13`: FUN_140231aa0, FUN_140231c20, FUN_1401f6050 and the five shot pools
it empties, FUN_140212ee0, the fader's starts FUN_14020f190/f220/f4f0/f580, its update FUN_14020f3b0 and draw
FUN_14020f630, FUN_140210730, the readers of DAT_140af95e0 and the constants at 0x140623ab0, 0x140623a80,
0x140585c80); the run `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\gg1` (route 1, level 1, autoplay).

## What was left

T901 and the flight's code: "[Not built] the goal HUD task (FUN_140231aa0)". The clear sequence's fade-out was a black
layer that rose in a straight line: "the gummi fade's own curve is not read".

## What the game does

- When the ship reaches its goal state, the clear sequence starts FUN_140231aa0. Its flag DAT_140af95e0 lets only one
  run at a time. It starts a task that does this:
  1. It fades the screen out to white over 10 ticks.
  2. It waits those 10 ticks.
  3. It empties the five pools of the enemies' gun shots.
  4. It destroys every object in the flight's enemy list.
  5. It fades the screen back in from white over 60 ticks, waits those, and ends.
- The task draws no HUD: it is a white flash that hides the enemies going.
- The screen fader:
  - It has two entry sets. The flight uses entry 0 of the second.
  - FUN_14020f4f0 fades in and FUN_14020f580 fades out, both white. FUN_14020f190 and FUN_14020f220 are the same in
    black.
  - Each start sets the length and restarts the time and the flags.
  - Each update moves the time on, held at the length. The cover's opacity is `1 − cos(t / length × π/2)`, turned
    over when fading in.
  - The cover is drawn at that × 128 of the PS2 alpha, with normal blending.
- The clear sequence's own fade-out (state 2) is FUN_14020f580 too, so it is white. The result's set-up (state 3)
  comes 30 ticks into that 60-tick fade. It then starts a white fade-in under the result screen.

## Changes

- `gummi::goal`:
  - `GoalTask` is the task's timeline.
  - `Fader` is the screen fader, with its curve.
- `gummi_flight`:
  - The ship's goal starts the task.
  - The task's clear step empties the enemies' shots in flight and removes every enemy at once. A removed enemy is not
    counted as destroyed.
  - The fader's white cover replaces the black straight-line fade.
  - The log gains `gummi_goal_task`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p gummi --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Route 1-1 autoplay (`gg1`) | PASS. The order of events: <br>• the goal at tick 8817; <br>• the ship's goal at 8878, with the flash starting; <br>• the clear at 8888; <br>• the state-2 fade-out at 8938; <br>• the task's end at 8948; <br>• the result at 8969 |
| On screen | PASS. <br>• At 8882 (capture 1) the screen is whitening over the enemy swarm. <br>• At 8920 (capture 3) it is fading back in, and only the keyhole is left. <br>• At 8965 (capture 5) the final fade has begun, white |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The task's first run is taken to come on the tick it starts. The fader's update is taken to follow it in the
  same tick.
- The log's `enemies_removed` (177 here) counts every enemy the flight made that wasn't destroyed or gone. That includes
  ones left behind earlier in the flight, which the game may already have removed.
- [I] The cover is drawn over the HUD. Where the fader's packet sits among the HUD's draws wasn't traced.
- The white fade-in under the result screen and the black fade-out when it is left belong to the result screen. The
  world map's result panel plays that here, and it doesn't fade.

## Verdict

PASS for the change: at the ship's goal, a white flash clears the enemies and their shots, and the clear sequence
fades to white on the game's curve.

## Next task

#142: program 241, the rank/item HUD, and the Gummi mode's own menus.
