# T416 — Donald and Goofy join the body pushes

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("keep working on them", then "yes keep going"). Issue #155 (body pushes, the party). Gate: development of movement in the test room; no final gate is inferred.
Prerequisites: T260, T415. Build identity: branch `issue-155-party-push` from local `main` at `0b0aa4f` plus this change, rebased onto `main`, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): T415's; runs `p1` (before) and `p2` (after) under `%USERPROFILE%\kh2-issues-out\i164\`.

## What the executable does

FUN_1403b9090 pushes every active object with push shapes against every other (T415). The party members are objects like the rest, with their own kind-1 collision entries and objentry weight, so they part from Sora, from each other and from enemies the same way.

## Changes

- `PartyKind::obj_shapes`: the member's kind-1 entries in the groups on by default.
- `party_room::push_body` and `push_party`: after the members' tick, each member on the field and Sora, and each pair of members, part by weight.
- `enemy_battle`: each battle actor and each member on the field part by weight after the actor's tick.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| Sandbox tt area 13 `--enemy-combat-tour`, 3000 ticks, release (`p2`) | PASS: exit 0, no script faults; pushes logged between enemies (1242), enemies and members (513), Sora and enemies (317), members and Sora (125) and Donald and Goofy (85) |
| Against the installed game | NOT RUN |

## Uncertainty

- [I] Once a tick after the movers moved; the pushed positions skip the wall sweep, as T260 and T415 do.
- A KO'd member keeps pushing: whether FUN_1403ba970's flags turn a downed member's push off isn't traced.
- A member's immovable states (FUN_1403ba7d0) aren't read; members are never fixed here.

## Verdict

PASS for the pushes in the room.

## Next

#155: the rest of edge refusal, riding platforms, ranges at motion start.
