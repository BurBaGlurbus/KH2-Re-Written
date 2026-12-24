# T1450 — Party mode: guests lock onto the host's enemies

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1450 |
| **Gate** | none moved (code-mod host and presentation; [rewrite design] for a party the original does not have) |
| **Owner** | Claude (project thread; the owner's report, 2026-12-19: players who are not the host cannot lock onto enemies and enemies do not go after them, "like they are invisible") |
| **Prerequisites** | T1374, T1376, T1381 |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `d289f824` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): two-game party runs `l1` to `l6` on one PC (`run-lock.sh`, a copy of `run-field.sh` with its own mods folders `party-lock-host` / `party-lock-guest`; mod build v0.6 as shipped), their logs and captures.

## Cause

Since T1381 the host's game runs the room's enemies and a guest's game only draws them: plain gallery actors posed from the host's messages, with no fight of their own (`battle` is none). The lock-on (`enemy_target::candidates`) takes its shapes from an actor's fight (its TARGET shapes, its targetable flag, its HP), so a guest's game had nothing to lock onto and its attacks had no target to step toward. The host's side (enemies going after the nearest standing Sora, their blows on a guest sent to his game, a guest's blows landing through his Sora in the host's game) was in place and works (runs below).

## What changed

1. **The host's message carries what a Sora may lock onto.** `shared_enemies` FORMAT 4: each enemy also carries its HP and most HP and up to four lock shapes, the ones `enemy_target::lock_shapes` gives the host's own Sora (only while the actor is targetable): the lock key (its group's first shape), the centre from where the enemy stands (whole units, 16-bit), radius and height. The shapes take what room the rest of the 4096 bytes leaves, enemy by enemy, so a full message still fits (unit test).
2. **A guest's game locks onto the drawn enemy.** Each drawn actor keeps them (`GalleryActor::drawn_lock`, placed where it is drawn this tick). `enemy_target` takes them as candidates keyed like the host's (`TargetId::Gallery(actor, key)`), so the manual lock, the cycle, an attack's acquisition, the reticle, the camera's anchor, the Scan gauge (the host's HP) and the release when the enemy can no longer be locked work on them as on an enemy of the guest's own.
3. The mod is unchanged: it passes the bytes on as before. Host and guests need the same game build (the bytes' format is checked; an older message is refused and the guest then draws nothing).

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main --locked` and the release build | PASS |
| `cargo test -p main --locked --lib shared_enemies` (bytes both ways with lock shapes, an unlockable enemy, too many shapes refused, a full message fits and drops only shapes) | PASS (2) |
| `rustfmt --check` on the three files | PASS |
| `cargo clippy -p main --all-targets --locked --no-deps -- -D warnings` | only the three known findings in other files (reaction_command.rs, world_map/made.rs, boss.rs) |
| Two games (`l5`): the guest's attacks pick the host's enemies (`target_changed` to `Gallery(9, 9)`) | PASS |
| Two games (`l6`): the guest's lock-on press locks a host enemy (`target_changed` locked `Gallery(7, 7)`, guest tick 640; capture `test-room-00` shows the reticle on the Dusk by the guest's Sora) | PASS |
| Two games (`l6`): the host's enemies go after the guest (`shared_enemy_chase` slot 1, 6 times; `attacks_on_other` 7) and a blow lands on him in his game (`shared_enemies_hit`, ATKP 674, HP 19) | PASS |
| Two games (`l6`): the guest's blows damage the host's enemy (`gallery_hit` `friend: true`, actor 6, damage 3 and 2) | PASS |
| The Scan gauge showing a drawn enemy's HP, read from a capture | NOT RUN |
| Two PCs on a real LAN; three or four players | NOT RUN |

Run notes: `l1` stalled in the host's launcher, `l2` was broken by another thread editing the shared test folders, `l3` had no enemies (the sandbox's tt rooms place none; the host now runs `--enemy-combat-tour` to summon them), `l4` used another thread's unfinished mod build.

## Uncertainty

- The guest sees the host's enemies where the host's message puts them, a few ticks late; the lock shapes are as late. Bosses with more than four live lock shapes show four.
- The enemies choose the nearest standing Sora and change only for one a quarter nearer (T1381): a guest standing beside the host is often not the one chased. That is the T1381 rule, not changed here.
- The guest's own damage-hit stops and the host enemy's reaction to a guest's blow are seen by the guest only through the host's message.

## Verdict

PASS at build, unit and two-game run level on one PC; real LAN and more players NOT RUN.

## Next

Two PCs on a real LAN with four players.
