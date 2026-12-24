# T869 — Sora's captured motion keeps its end for the script; a script's placement of a party member's stand-in moves the member (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T869 |
| **Gate** | G-ENEMY-SCRIPT, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 33) |
| **Prerequisites** | T867 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126c` |

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\fr-b.*` (eh27, `r32-eh27.json`, programs [0, 75, -1], `KH2RW_AREA_ENEMIES=1 KH2RW_FIELD_GIMMICKS=1 KH2RW_TOUR_RC_MASH=1`, `--boss-fight --enemy-combat-tour`, 1400 frames).

## What was wrong

F_EH050's reaction command 625 hooks a thread onto Sora:
- he plays captured motions 255 and 257;
- the thread waits the clip's length less 2 frames;
- then it polls `sysobj_motion_is_end` on him before it goes on to the `friend_get` loop (entries 0 and 1). That loop sets each member 500 out from the object at ±(its angle) with `obj_set_pos`.

Before this change, the thread polled forever:
- The stand-in's capture ran out and set its end, but the host had already let Sora go a tick earlier.
- The next read of Sora's stand-in copied the host's motion over it: idle, then an attack, never ended.
- A temporary trace showed this: the hook calling 1:14 every frame to the run's end; the stand-in at slot 151 (the tour's attack) with no end flag.

## Changes

- `enemy::sysobj::Sysobj::capture_held`. When a captured motion on Sora's stand-in plays out, its end holds against the host's motion until he starts a motion after the one the host put him back in. The first slot the host reports after the end is kept; a different one releases the hold. A new capture clears it.
- `World::place_player` also records placements of the party members' stand-ins (`members_placed`, list entry and place).
- The room hands those to `boss::requests`, which stands the member there and logs `boss_member_placed`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| eh27 run (`fr-b`) | PASS: both scenes reached `friend_get` for entries 0 and 1 (temporary log, removed). Riku and Mickey were placed at ticks 712 and 1368, 500 apart across the object's facing, once per scene. An earlier try that compared the stand-ins' places each tick moved them every frame (the stand-ins drift on their own), so placements come from the placement traps only |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] How long the end holds after the host lets Sora go (until his next motion change) is chosen to let the polling script see it. The executable's own release of a captured player was not traced.
- [U] Only placements reach the members: turns, motions and flags on the stand-ins still do not.

## Verdict

PASS for the slice.

## Next

#61:
- the member warp animation and guard frames;
- `friend_set_target` on later members.
