# T740 — Creator Kit: an attack's animation speed, and the list of animations

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. Fifth part of burba's creator tool ("adding new attacks, magic and abilities,
animation"). Gate: none advanced; rewrite design. Prerequisites: T736 to T739. Build identity: branch
`wt/creator-tool` at `6ba497da`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM,
read only.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`kit-speed\mods\sky`: the test mod; `speed-2` and
its `.jsonl` log; the output of the temporary check quoted below).

## What decides an animation's speed

- A motion's curves are keyed in key-time units, sixtieths of a second. The rewrite samples a pose at the tick
  itself (`clip_poses.rs`: key = the clip's first key + the tick); the header's frame window (first frame, last
  frame, frames a second, return frame) gives only the clip's length, `last x 60 / rate` ticks.
- A first attempt multiplied the rate word. The clip got shorter and the pose did not get faster, so the swing was
  cut off before it reached the enemy: no hit in the tour. That attempt is not in the commit.
- Tangents are slopes per unit of key time (`motion_eval::sample_curve` multiplies them by the key spacing).

## Changes

- `data::creations`: `AttackCreation::speed`; `retime_motion` (key times divided by the speed, tangents multiplied,
  the window's first, last and return frames divided; a motion stored frame by frame is refused) and `respeed`
  (the motion and every trigger frame of a slot), applied to the body's and the weapon's copies, after the recipe's
  hit windows are written, so recipes keep counting hit frames in the game's own animation; `motion_window`.
- `source/creator`: the recipe's `speed` (0.25 to 4), the schema, the guide's "Faster and slower", `game::
  animations` and `kh2create list animations` (each animation of Sora's set that the Keyblade's set has too, its
  length in sixtieths of a second, the attacks that play it).

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (unchanged by this task) | PASS (1 test) |
| Temporary check on the installed animation 165 at speed 2, run and then deleted: body set 190 curves x 8 times, weapon set 19 curves x 8 times, the copy at `t / 2` against the original at `t`: worst difference 0; window 0..38 becomes 0..19; body ranges halved; the weapon's hit window 8..30 becomes 4..15 | PASS |
| Level-up tour with that attack: it is chosen (record 60, motion 210), a second press is taken 40 ticks after the first where the same attack at the game's speed takes none before 100, and its hit lands 14 ticks into the swing (20 at the game's speed) | PASS |
| `kh2create check` with speed 9: the field, the range and what the numbers mean, exit 1 | PASS |
| `kh2create list animations`: 80 animations with lengths and the attacks that play them | PASS |
| The retimed attack looked at on screen; a speed below 1; an animation stored frame by frame (the refusal's wording) | NOT RUN |
| The synthetic test extended for `speed` | NOT RUN (the project keeps the suite to one or two tests; the retime was checked against the installed motion instead) |

## The command beside the launcher (added the same day)

`tools/Build-Launcher.ps1` (what `build.bat` runs) now also builds `kh2create` with the launcher's profile and
keeps `kh2create.exe` when it clears the output folder's other programs. `kh2create preview` finds the game beside
it as `KH2RW.exe` or as `KH2RW Launcher.exe`.
(Since T742 the Creator Kit's programs are built by `build-creator-tools.bat`, not by `build.bat`.)

| Check | Result |
| --- | --- |
| `tools\Build-Launcher.ps1 -Debug`: the output folder holds `KH2RW Launcher.exe` and `kh2create.exe` and no other program | PASS |
| `kh2create preview` from that folder, unattended: the launcher starts with only the test mod on and casts its spell | PASS |
| `build.bat` itself (the release build with the Skate 3 feature) | NOT RUN (a long build) |

## Uncertainty

- The retime moves key times and tangents only. A motion whose expressions read time, or whose effects and sounds
  are timed by something other than the triggers, would drift; none was looked for.
- Trigger parameters that are themselves lengths of time (a command lockout's ticks) are not scaled.
- The effect and sound triggers move with the frames, but a sound or effect keeps its own length.

Next: names in place of numbers in attack recipes; joining and importing animations (a writer for the motion's
key tables).
