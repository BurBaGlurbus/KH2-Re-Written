# T1381 — Party mode: one set of enemies, run by the host's game

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1381 |
| **Gate** | none moved (code-mod host and presentation; [rewrite design] for a party the original does not have) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-16, to polish the party mode and use KH Connected's code for the Soras meeting each other; shared enemies were the recommended answer to an open question, built while it waits) |
| **Prerequisites** | T1374, T1376, T1380 |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; local `main` `f96fbee2` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout): party runs `e7`, `e9` (two games) and `h1` to `h12` (three games) on one PC (`run-field.sh`; host, `Guest_Riku`, `Guest_Kairi`), their logs and captures.

## What changed

Before, each game of a party ran its own enemies: the guests saw other enemies than the host, and only the host's counted for anyone.

1. **The host's game runs the room's enemies; the guests' games show them.** Host API 1.7 `players` gains `enemies_state`, `enemies_show(me, tick, bytes)` and `enemies_hide` (SDK `players::enemies`, `show_enemies`, `hide_enemies`). `test_room/shared_enemies.rs` packs each fighting actor (catalog row, objentry id, place, yaw, motion row and source key, alpha, hidden), the recent blows on other players and the recent hits on the actors into at most 4096 bytes. A guest's game that is sent them places none of its own (`area_enemies::place` stands still, its own fighters leave) and draws the host's with plain gallery actors (serials `0xe000` up, never armed for battle), posed each tick with `EnemyGallery::pose_shown` and carried on from the last two messages for up to 6 ticks. It lets go 300 ticks after the last message, or when told.
2. **The host's enemies go after the nearest standing Sora** (`shared_enemies::choose_chase`), looked for again every 60 ticks and changed only for one at least a quarter nearer. This is KH Connected's `chase_slot` (KHC-066, Divided Hearts): an actor sent after another player runs its brain with his rival state swapped in for this game's Sora (`enemy_battle::tick`), and its attacks are tested on him with his state swapped in (`enemy_battle_hits::attacks_on_others`, KHC's `hits_by_sora`). Unlike Divided Hearts, the hits on the actors are still taken once from every Sora (this game's and, from T1376, the others').
3. **A blow on another player's Sora goes to his game.** On the host it plays its spark and sound on him and tells the attacker it reached; the attack row, the attacker's stats, the reaction and the contact (from where he stood) go out with the enemies for 12 host ticks. His game takes each once, by serial, on its own Sora with its own defence, abilities, kill veto, HP floor and invulnerability (`shared_enemies::take_hit`, what `sora_takes_hit` does on Sora). The host does not judge his invulnerability or cheats: his own game does.
4. **The hits on the host's enemies show on every game.** Each hit the host's game lands on an actor (by anyone) goes out with the enemies for 12 ticks: the contact, direction, spark, sound, reaction and damage. The guests play its spark, its sound, the victim's voice, its effect and the damage number on the drawn actor.
5. The mod (KH2RW-Multiplayer-Mod, wire version 3) sends the host's `enemies_state` every 2 ticks in the field as an `Enemies` packet and hands the newest to each guest's game with its seat.
6. The debug panel's status line no longer reads "inspection playback" while drawn enemies change motion.

## Checks

| Check | Result |
| --- | --- |
| `cargo build -p main --locked` and the release build | PASS |
| `cargo test -p code_mods --locked` (drift test with the SDK included) | PASS (29) |
| `cargo test -p main shared_enemies` (message bytes both ways, bad bytes refused, a full message fits) | PASS (2) |
| Mod: wasm clippy `-D warnings`, host tests (wire round trip with `Enemies`) | PASS (7) |
| Two games (`e9`): the guest followed the host's place and drew its enemies (host 6, drawn 6, falling to 4 as the host's Sora defeated them); captures show the host's Nobodies posed and moving by the guest's Sora | PASS |
| Three games (`h3`): the party forms; both guests follow and draw the host's five enemies by their Soras; no faults | PASS |
| Three games (`h4`): enemies change to the guests (`shared_enemy_chase` 11) and attack them (`attacks_on_other` with their bodies), but no blow landed | FAIL, then fixed: the host's own cheats and invulnerability were applied to the guests' Soras and threw the blows away |
| Three games (`h5` to `h11`): the host lands blows on the guests (4 to 5 a run) and their games take them, each judged once; every counted blow was refused as invulnerable | test aid, not a fault: the long-run mode the guests ran (`--soak`, a looped magic tour) turns invincibility on |
| Three games (`h12`, guests on the plain unattended run): a guest takes a host enemy's blow (`shared_enemies_hit`, ATKP 674, damage 1, reaction 3) | PASS |
| Two PCs on a real LAN, four players | NOT RUN |

## Uncertainty and open items

- A guest's guard that clashes with a blow is worked out only on the host (spark, the attacker's reflect); the guest's own Sora plays no guard recoil for it.
- The guests' own blows show no spark on a drawn enemy in their game; the damage is the host's (T1376).
- A drawn enemy's effects (its own PAX calls) are not shown on the guests.
- The code mods' HIT event on a guest names attacker `-1` for the host's enemies.

## Verdict

PASS at build, unit and three-game run level on one PC; real LAN and four players NOT RUN.

## Next task

Show drawn enemies' own effects and the guests' blows on them; the guest's guard recoil.
