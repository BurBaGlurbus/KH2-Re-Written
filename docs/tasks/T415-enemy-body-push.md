# T415 — Battle enemies push each other apart

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("keep working on them", then "yes keep going"). Issue #155 (body pushes, enemy against enemy). Gate: development of enemy movement in the test room; no final gate is inferred.
Prerequisites: T260. Build identity: branch `issue-155-enemy-push` from local `main` at `370495b` plus this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `research\boss-01\out\g1\1403b9090_FUN_1403b9090.c`, `research\issues-20261106\out\d12\` (FUN_1403ba970, FUN_140549690, FUN_140549790, FUN_140549670); run `p1` under `%USERPROFILE%\kh2-issues-out\i164\`, against T401's `w1`.

## What the executable does

At the start of each object's move FUN_1403b9090 walks the whole object list (FUN_1403bf4f0). For every other object that is active (FUN_1403ba970: no +0x120 bit 1, no +0x9b8 bit 12, and push shapes at +0xa00), that isn't its holder or held by it, whose boxes overlap, and that FUN_140549690 lets through (always, unless the special mode at `DAT_142b59840` puts both in different +0xd4c groups), it runs FUN_14040ad70 on the two push bodies. T260 built this between Sora and each enemy; enemies never pushed each other.

## Changes

- `enemy_battle`: after an actor's tick and its push against Sora, it runs `player::body_push::resolve` against each other started, living battle actor with push shapes. The other is nudged by its share and the actor gives back the rest, by weight, as T260 does for Sora.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | FAIL in one test only: `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, a wall-clock test, failed in every run while other threads' builds kept 14-17 `rustc` processes busy on the PC. `source/visual` is identical to `main` on this branch, so the change can't reach it; every other test passed. It passed in this session's earlier runs (T401-T414) |
| Sandbox tt area 13 `--enemy-combat-tour`, 3000 ticks, release (`p1`) | PASS: exit 0, no script faults; 783 enemy-against-enemy `body_push` records as the Nobodies came in groups (equal weights part equally) |
| Against the installed game | NOT RUN |

## Uncertainty

- [I] Once a tick after the actor moved, as T260's Sora push; the pushed positions skip the wall sweep, as there.
- The holder test and the box pre-test aren't separate here: an attached object isn't a battle actor in this room, and the shape test decides overlap.
- The immovable modes (FUN_1403ba7d0) are taken as never on for enemies, as in T260.
- Party members still don't push or get pushed.

## Verdict

PASS for the pushes in the room.

## Next

#155: the party in the pushes, the rest of edge refusal, riding platforms, ranges at motion start.
