# T921 — The area's enemy list frees gone actors; an unplaced spawn is not left "made" (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T921 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (thread for #171 / #169, 2026-11-26) |
| **Prerequisites** | T920 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `ride-phase2` off local main `919db751` |

## Findings

- In T920's `t920-e` run, points 103 / 104 (the fourth phase) were switched on at 7188 and made nothing for 9000 ticks.
- The gallery holds at most `MAX_ACTORS` (32) actors, and nothing took gone actors off it. By then 32 actors had been made, most of them gone.
- `place` then failed silently. `group_spawn` had already put the serial on the made list, so the point kept waiting for an enemy that was never made.
- In the executable a leaving object whose fade ran out goes to its class's vt+0x38 and is marked for removal (FUN_1403bfd30, `+0x120` bit 28). The engine's list has no such cap.

## Changes

- `EnemyGallery::reap_gone`: the area's actors (spawn serial not 0) whose object is gone leave the list through the gallery's garbage, as a removed inspection actor does. `area_enemies` calls it after the check that keeps the fallen (`state.kept`), and logs `area_actors_reaped`.
- `MAX_ACTORS` 32 → 64 [rewrite design]. The ride's napalm (B_EX330 L120: ten `sysobj_appear` of EH_G_EX120, twice per napalm) makes 20 actors that stay on the list here (T922's run notes), and the last phase's waves need places beside them.
- A group spawn that could not be placed comes off the made list (`state.listed`), so a later round makes it.
- `area_unit` now logs the point: kind, flags, wave, timer, zones, the wave header bytes +0x22..+0x24, and each entity's (object, spawn type, serial, required count, respawn delay), plus Sora's place.
- `KH2RW_AREA_DEBUG=1` [Test]: once a second, a group point that made nothing (`area_group_idle`, with each entity's listed and alive state), and the group requests (`area_group_request`).

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| `t920-f` (16000 ticks) | 261 gone actors freed; the third phase's waves kept coming to the end (no list stall) |
| `t920-i` (32 places, with T922 and T923) | The left wing's waves (points 103 / 104 from 6926) never made: the list was full again, 20 of it EH_G_EX120 |
| `t920-l` (64 places, with T922 and T923) | The left wing broke at 7044 and **`boss_fight_won` at 7332** (see T922) |
| Unit tests | NOT RUN |

## Uncertainty

- [I] Freeing on `gone` is the engine's removal mark; the gallery also keeps fallen (dead, not yet gone) actors until their leave ends.
- [U] Why the napalm's EH_G_EX120 never leave here (they have no body or target shapes in the rewrite). 64 places hold them; a longer fight could fill those too.

## Verdict

PASS for the slice.

## Next

See T922.
