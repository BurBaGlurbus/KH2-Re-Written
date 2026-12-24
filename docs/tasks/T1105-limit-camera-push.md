# T1105 — A limit camera pushes the enemies off Sora (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: party limits (P15 work) in the test room only; no gameplay gate moves. Prerequisites: T721 (limit cameras),
T259/T260 (body push, `player::body_push`). Build identity: local `main` at `07eeffea` plus this change, Rust 1.99.0
Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted
made-cutscene and player edits were in the working tree; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191h\`, `g191k\` .. `g191o\` and `g191m.txt`: FUN_1403d8cf0, FUN_1403dba40,
FUN_1403bf4f0, FUN_14040b0c0, FUN_14040b050, FUN_14013fd20, FUN_1403b9ac0, and the floats at 0x1405b4fe8 and
0x140623be4); the run `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\riku9`.

## What the game does

When 2:50 starts a limit's camera with a positive radius, FUN_1403d8cf0 builds a record and hands it to
FUN_1403dba40. The record is an upright cylinder (kind 0) with that radius as both radius and height, centred on
Sora's place. Riku's, Mulan's and Tron's cameras pass 500 in the runs here.

FUN_1403dba40 walks the object list (FUN_1403bf4f0, which skips the objects searches skip). For each object with
+0x6c8 bit 4 it calls FUN_14040b0c0 on the object's body shapes (+0xa00). That call:
- takes the first shape touching the cylinder (FUN_14040b050 -> FUN_1403c94c0);
- works out the separation from that shape toward the cylinder (FUN_1403c90b0);
- subtracts it from the object's displacement +0xa48 (FUN_14013fd20), so the object moves out at its next move;
- does nothing for an object for which FUN_1403ba7d0 answers true.

## Changes

- `party_limit::Running::camera_push`: set when 2:50's camera starts with a positive radius, holding Sora's place
  and the radius.
- `enemy_battle::tick` takes it once. Every battle actor still fighting is checked: its first body shape that
  overlaps the cylinder (`body_push::overlap`) moves it by minus the separation (`body_push::separation`), along the
  ground (`Brain::nudge`). The push is logged as `limit_camera_push`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Riku's limit in eh (`limits-area-eh.json`, `KH2RW_GUEST_LIMIT_TOUR=1`, `--sandbox`), `riku9` | PASS. Camera "10" starts at 1218 with radius 500, and the Shadow (actor 3) next to Sora is moved (268.9, 257.1) out of the cylinder that tick. At camera "20" (1495) that Shadow is gone (hp 0 by then), so nothing is pushed |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- "Every battle actor still fighting" stands for the exe's objects with +0x6c8 bit 4. FUN_1403ba7d0's exception was
  not read.
- The room's own test enemy (`game.enemy`'s, outside the gallery) has no body shapes in the push code and is not
  pushed. In `riku9` it stood 95 from Sora at 1500.
- The push moves the actor at once, not at its next move through +0xa48.
- FUN_1403b9ac0 (Sora swept out of the walls up to 500, in steps of 100) is still not built.

## Verdict

PASS for the change: a limit camera pushes the battle actors near Sora out of its radius.

## Next task

#191's last items: FUN_1403b9ac0, op 0x31's end and op 0x46's mode byte, Mulan's second-slot object.
