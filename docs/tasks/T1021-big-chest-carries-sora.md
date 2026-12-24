# T1021 — The big chest carries Sora through its opening

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-26, issue #164 ("Chests and the box window: the open items in T334-T339"; T345's open item "Sora is not attached at bone 0x4002"). Gate: development of the field in the test room; no final gate is inferred.
Prerequisites: T338, T345. Build identity: worktree `wt/issue164` off local `main` 5a0a5b3d plus T1020. Source: the selected Steam KH2FM build, validated each run; the install was only read. The game was not run.

Private evidence (outside the checkout): `research\issues-20261101\chest\chest-spec.md` §2.2 (FUN_1404025c0, FUN_1403b4980); runs `before`, `after` to `after5` with `bin\` under `%USERPROFILE%\kh2-issues-out\t1020\runs\`; private configuration `t1020-tt27-chest.json` (tt area 27, the Tower's big chest).

## What the executable does

FUN_1404025c0 opens a big chest by playing its opening motion, capturing Sora into slot 252 with no blend, and calling FUN_1403d9fe0(sora, chest, 0x4002, 1). Code 0x4002 is the holder's model matrix (+0x808), the matrix the chest itself is drawn with. Without flag bit 1 the carried object's own offset and turn are cleared. FUN_1403b4980 keeps a flag-1 attach only while the holder's +0x18c bit 15 holds, which is the opening motion's range 13 (frames 0 to 180 on F_EX040). An object's place is its model matrix plus its motion's root (FUN_1403cca30: +0x808 is the place less the root).

## What changed

- `chests::ChestKind::carry`: the opening motion's range 13.
- `test_room::chest::tick`: while that range holds, the chest's opening runs and Sora's capture plays, Sora stands on the chest's frame. His place is the chest's position plus his capture's root turned by the chest's yaw, and he takes the chest's yaw. The chest's body does not push him then. When the motion ends he is let go where it put him. A `chest_carry` log line every 30 ticks.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo test`, smoke `--frames 180` | NOT RUN (no remaining test covers the chest) |
| Release `--chest-tour` in tt area 27, before (`before`) and after (`after5`) | PASS for the slice: before, Sora played the capture where the tour left him (110 units before the chest, facing it), so his body faced away from the chest. After, he stands 180 units before the chest on its axis (the capture's root), facing it, through the opening; the carry ends with the motion; the window, the item and the camera are unchanged |
| Approaching from another angle | NOT RUN: the tour always stands Sora straight before the chest |
| Against the installed PC game | NOT RUN |

## Uncertainty

- [I] Which way +0x808 faces. It is taken as the chest's own drawn yaw. T345 fitted the event camera with a half turn on the same matrix; with that half turn Sora would stand behind the chest (run `after3`), hidden from the camera, so the half turn is taken as the camera event's own base. The camera fit was made against the old placement and may need another look against footage.
- [I] The capture's root is the drawn body's place while carried; the rewrite draws poses with the root removed, so the root is added to Sora's place. On this capture it is a constant 180 units forward.
- If the capture ends before the chest's motion, Sora stays where it put him; the executable's behaviour then was not read.
- T345's other open items stay: the world is not frozen under the window, op 0x10's fade-in is not played, and a decide press that closes the window also reaches the field.

## Verdict

PASS for the slice: a big chest carries Sora on its frame through its opening, from the executable's attach and its range check.

## Next

Compare the big chest's shot with footage (Sora's facing and the camera's half turn); the world freeze under the window.
