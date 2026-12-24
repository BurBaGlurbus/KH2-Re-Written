# T412 — A jump into a ceiling ends its rise

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("fix issues on github until there's no issues", then "keep working on them"). Issue #155 (the head bump, obj+0x120 bit 22). Gate: development of movement in the test room; no final gate is inferred.
Prerequisites: T217, T219, T264. Build identity: branch `issue-155-head-bump` from local `main` at `ee8b869` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `research\issues-20261106\out\` (`f120.txt`, `f4.txt`, `f5.txt` instruction searches for +0x120 bit 22; `d1\1403b89a0_FUN_1403b89a0.c`; `d3\1403cb680_FUN_1403cb680.c`, `d3\14053ca30_FUN_14053ca30.c`); the SSTM values in `research\playable-room-20261008\items-02\sstm.txt`.

## What the executable does

- Only FUN_1403b89a0 sets +0x120 bit 22, and it clears it before each move (`AND [+0x120], 0xffbfffff`). After the move (FUN_1403b9090), when the tick's wanted displacement rose (engine y below 0) and the height it actually gained, over the height it wanted, is below SSTM +0x00 (0.49 installed), it sets the bit: the head met something.
- The jump mode's update FUN_1403cb680 (and FUN_14053ca30, its variant) reads it: while `6 < t < rise` it plays the armed fall motion (FUN_1403cb610), calls the mode's jump slot (vt+0x20) with height 0, a fall from where the object is, and clears bits 17 and 18. A player-type object (+0x6c8 bit 2) also gets +0xb94 = SSTM +0x04 (16.0).

## Changes

- `actor_physics::Sstm::ceiling_stop` (+0x00) and `Arc::bumpable` (`6 < t < rise`).
- Sora (`player`): `head_bump`, cleared before and set after each move; the jump handling ends the rise on it, playing FALL as a cut does and relaunching an arc of height 0, ahead of the release cut. The room gives him the SSTM's ratio, and an area change keeps it.
- Enemies (`Sysobj`): the same bump from `apply_movement`, and `update_jump` ends the rise on it with the armed fall motion.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| Unit test `a_head_bump_ends_the_rise` (a generated world with a ceiling 60 above the floor) | PASS: with the installed ratio Sora lands more than 10 ticks sooner than when the bump can't fire |
| A jump under a real map's ceiling, in a run | NOT RUN: no tour jumps under one |
| Against the installed game | NOT RUN |

## Uncertainty

- Whether FUN_1403cb680 runs before or after the tick's move isn't settled here; the bump is read on whichever tick the controller reaches its jump handling, which may be one tick off.
- +0xb94 (SSTM +0x04 for the player) isn't modelled: its reader wasn't traced.
- FUN_14053ca30's own path (no fall motion) and the fly jump are left as they were.

## Verdict

PASS for the rule as traced; no run has shown it on a real map.

## Next

#155: ranges at motion start, the rest of edge refusal, body pushes, riding platforms, vt+0x38.
