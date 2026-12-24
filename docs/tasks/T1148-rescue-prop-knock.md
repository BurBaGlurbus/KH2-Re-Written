# T1148 — A Blustery Rescue: a prop Sora hits slides away, and a broken one goes once it stops (#198)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the 100 Acre Wood minigames in the test room only; no gate moves. Prerequisites: T490, T1136. Build identity:
local `main` at `a412b073` plus this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder
outside the checkout (another thread's uncommitted edits were in the working tree; this change touches none of their
files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\pk1` .. `pk7`: FUN_14055a520, FUN_1403d4960, FUN_1403d4570, FUN_140559b60,
FUN_1403ba190, FUN_14055aa30, the writers of +0xde0 and the constants at 0x140623cb0, 0x140623c48, 0x1406239f8); the
runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\pk1` and `pk2` (`.local\test-room\minigame-po06.json`,
`KH2RW_POOH_TOUR=1`, `KH2RW_POOH_TOUR_HIT=1`).

## What was left

#198: "knocked props aren't pushed". T490: "a knocked prop is not pushed (FUN_1403d4960 is not read)".

## What the game does

- A prop's hit callback (FUN_14055a520), on a hit by Sora:
  - It counts the hit. It plays the prop's hit motion or breaks the prop, as before.
  - It then ends in FUN_1403d4960 with a direction and the prop's knock strength (+0xde0):
    - 0x65b and the honey pot (0x65d) are pushed along +x (DAT_140623cb0 = (1, 0, 0)).
    - The other props are pushed from the attacker's place to theirs, on the course plane (z dropped). A negative
      strength gives no push.
- FUN_14055aa30 sets the strength from the minigame record: +0x90 for the other props, +0x94 for 0x65b, +0x98 for the
  pot.
- FUN_1403d4960 normalises the direction and sets the speed to (strength + the class's bonus) × 0.1.
- The movement step (FUN_1403d4570) moves the prop by direction × speed each frame. The speed falls ×0.9 a frame and the
  slide ends below 1.
- While the slide runs (+0xd30 > 0), the prop's drift (FUN_140559b60) waits and the prop only follows the scroll.
- A broken prop (+0xde8) is removed by FUN_140559b60 once its slide is over.

## Changes

- `minigame::pooh::objects::blustery_rescue`:
  - `PropTuning` reads the three knock strengths.
  - `PropKnock` is the slide.
  - `BlownProp` holds one, and its step follows the scroll alone while it runs.
- `pooh_room`:
  - Each hit by Sora starts the slide.
  - A broken prop is drawn until its slide ends.
  - The log gains `blustery_rescue_prop_knock` and `blustery_rescue_prop_knock_end`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p minigame --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| po06 tour with hits (`pk1`, `pk2`) | PASS. Three plain props (0x65a, strength 300) are hit and broken. Prop 33, hit at tick 1511 at (−2545, −390), slides on (−0.98, 0.18) from speed 30 and stops at 1545 at (−2716, −339), the scroll included. Prop 32, hit at 1914, slides on (0.47, −0.88) to 1948 |
| On screen | PASS. At 1530 (`pk2` capture 19) the struck stump slides away to the left of Sora, with its prize ring. Before this change it was gone at 1511 |
| 0x65b and the honey pot's push along +x | NOT RUN: the tour didn't hit one |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The class bonus (+0x5c0's +0x1c8) is taken as 0. The props aren't battle objects.
- [I] The movement step is taken to run for the props each frame. Its map collision isn't applied: the course has no
  walls in the rewrite's frame.
- The attacker's place is Sora's body on the course, not his hand.
- Props hitting each other (FUN_14055a520's other branch, the heavier one knocking and breaking the lighter one) isn't
  in. Which collision brings two props together wasn't traced.

## Verdict

PASS for the change: a prop Sora hits slides away as the game pushes it, and a broken one goes when its slide ends.

## Next task

#198: props hitting each other, the attack groups' state, and the gopher balloon's bone turn.
