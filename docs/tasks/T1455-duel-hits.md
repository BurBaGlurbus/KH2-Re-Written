# T1455 — Duels between the players' Soras (host API 1.9), Kingdom Hearts: Connected's duel hits

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1455 |
| **Gate** | none moved (mod hooks and a rewrite-design multiplayer feature; no rule of the original changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-19: "during 1v1 duels it should use the same way duels were handled in kh connected's repo ... just copy that battle duel code so it works in here"; for the KH2 Multiplayer code mod, its record `MP-007` in that mod's repository) |
| **Prerequisites** | T1374 (other players as real Soras, host API 1.7), T1375/T1376 (their spells and blows on enemies), KHC's duel code: `source/khc/src/room/duel_hits.rs`, `duel_rules.rs`, `ruleset.rs` (the KH2 parts), `duel_match.rs`, `duel_match_room.rs`, `duel_rewind.rs` (`DodgePolicy`), read from a local bundle of KHC's repository at `3403c41` |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; the main checkout on local `main` `d289f824` with that checkout's uncommitted work of other threads (not part of this change). |

Private evidence (private storage outside the checkout, the multiplayer mod's scratch folder): the two-game runs `duel4` to `duel8` and `reg1` (logs, room logs, captures), the test mods folders `duel-host`, `duel-guest`, the script `run-duel2.sh` and the exe it ran.

## What changed

1. **`test_room/duel_hits.rs`** (new), KHC's `duel_hits.rs` for a game that runs only its own Sora. KHC's host simulated both Soras and judged every pair; here each game judges its own Sora's attack windows (both Keyblades', his body's) and damaging spell volumes against the HIT spheres of the other players' Soras it is against, as it shows them, with KHC's rules:
   - the attack's ATKP rows and the struck Sora's hit record (`has` / `mark` / `hit` with `step_index`, the 30-tick group lock), kept on his shown body here and advanced once a tick;
   - guard windows (ATKP kind 2 or 3) that clash, with FUN_1403d1f40's cone (`in_cone`), and his Reflect barrier (`Role::Guard` volumes on his own magic here) taking a blow first; the striker's Keyblade recoils (`wall_recoil`) as off a wall when its row says so;
   - `untouchable` (KHC `ruleset`, the KH2 rule): a flinch (hurt motions below `BLOW[0]`) has no invulnerable frames; a blow, its landing, the recovery, a dodge and an attack's own frames keep theirs;
   - one landing per struck Sora per tick, and an attack whose id his record already holds does not take it;
   - a Magnet (reaction class 5 with a spell centre): reaction 3 toward the spell, sliding to its hold radius (`(dist − hold) × (1 − KNOCK_DECAY)`).
   The striker's game plays the spark, sound and guard flash and sends the blow (row, reaction, direction, the striker's numbers, the contact) to the struck player's game. That game takes it on its own Sora: the game's damage formula on his own defence and abilities (`combat::damage_with`, difficulty Standard), then the duel's rule (attacks × `damage`, hits on Magic × `magic`, no hit over `hit_cap` % of max HP: KHC's `MatchRules::capped`), the kill veto, his reaction, the knock-out; a guarded blow is his guard's recoil and 80 ticks of invulnerability, or his barrier's count. *Defender wins* (KHC `DodgePolicy`) also misses a blow when his own game has him untouchable. Blows are sent again for 12 ticks and taken once. While a duel is on the room is a versus room (`game.versus`: no game over on a knock-out, no doors, no pause, the others lockable).
2. **No Invincible in a duel**: while a duel is on, F3's Invincible cheat is turned off (`duel_invincible_off`). The unattended soak tour turns it on for its Sora (`--soak` is a magic tour), which held his invulnerable frames at 1 and made every blow miss in the first runs; KHC's duel has no such cheat.
3. **`other_players.rs`**: the state carries the Sora's own invulnerable frames (`roll`: dodge roll, Quick Run), format 6, so the striker's view misses him through a dodge.
4. **Host API 1.9** (`code_mods::duel`, group `players`): `duel_set`, `duel_hits`, `duel_take`, `duel_tally`, `duel_refill`; six game sound names for the match (`timer_beep`, `minigame_end`, `game_over`, `cup_won`, and `cup_start`, `cup_round` from the cups' bank se007, read on a thread once a duel is on). SDK `API_MINOR` 9, `kh2mod::duel`. Docs: `api-reference.md` (Duels), `compatibility.md`, `FOR-AI.md` regenerated.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p main --locked`, the release build (`--bin KH2RW`) | PASS |
| `cargo test -p main --locked --lib -- other_players duel_hits` (blow bytes round trip and the most a message holds; state bytes with `roll`) | PASS (3) |
| `cargo test -p code_mods --locked` (`sdk_matches_host_api` with the 1.9 functions, duel rules and state) | PASS (31) |
| `cargo clippy -p main -p code_mods -p visual --all-targets --locked --no-deps -- -D warnings` | none in this change's files; three others' existing findings (`boss.rs`, `reaction_command.rs`, `world_map/made.rs`) remain |
| `rustfmt --check` on the changed files | PASS |
| Two whole games on one PC (host and guest, own mods folders, KH2 Multiplayer 0.7, Closed Range, soak tours fighting), run `duel8`: both on the Battle Stage, the countdown and GO, blows landing both ways (host's 9 sent, 8 taken and 1 refused by the guest's game; guest's 16 sent, 16 taken), damage by the game's formula × the rule (magic 5 of 20 HP), the 40 % cap, three matches decided by K.O. (2 to the guest, 1 to the host), the refill each match, Rematch from both, VICTORY / K.O. and the result rows in the captures | PASS |
| Earlier runs: `duel4` to `duel7` (every blow refused: the soak's Invincible, fixed by item 2; in `duel5` the mod's Closed Range follow took the guest off the stage, fixed in the mod), `reg1` (a normal party, no match: the other Soras and the host's six enemies shown on the guest's game) | FAIL then fixed / PASS |
| Full test suite | NOT RUN (by the project's rule) |
| Two PCs on a real LAN | NOT RUN |

## Uncertainty

- The result's damage dealt counts the damage each blow did before the knock-out cut HP to 0 (28 dealt on 20 HP in `duel8`); whether KHC counted it the same way was not compared.
- Each game judges on the other Sora as it shows him, a few ticks behind his own game: a blow near the end of a dodge may land on one screen and not the other (KHC's host had both; its rewind is not ported).
- Wisdom's shots, thrown Keyblades and summons do not strike players: only the Keyblade and body attack windows and the spell volumes are judged (Limits only through their motions' own windows, not tried).
- KHC's K.O. slow motion is not ported (no host API for the field's speed).

## Verdict

PASS at build, unit and two-game run level (one PC); two PCs and a by-hand duel NOT RUN.

## Next task

A by-hand two-PC duel; the others' projectiles against players.
