# T1456 — The rest of Kingdom Hearts: Connected's duel: every attack strikes, K.O. slow motion, effects (host API 1.11)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1456 |
| **Gate** | none moved (mod hooks and a rewrite-design multiplayer feature; no rule of the original changes) |
| **Owner** | Claude (project thread; the owner's order, 2026-12-20: "do everything thats ported", after T1455; for the KH2 Multiplayer code mod, its record `MP-007` in that mod's repository, version 0.9) |
| **Prerequisites** | T1455 (duels, host API 1.9), T1490 (host API 1.10). KHC's duel code read from a local bundle of KHC's repository at `3403c41`: `source/khc/src/room/duel_match_room.rs` (`ko_slow`, `shot`, `flash`, `sounds`' effects, `sprites`, `labels`, `load_art`), `duel_hits.rs` (its volumes), `duel_rewind.rs`, `duel_predict.rs` |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run; the main checkout on local `main` `951f0875` with other threads' uncommitted work (not part of this change). |

Private evidence (private storage outside the checkout, the multiplayer mod's scratch folder): the two-game runs `r2a`, `r2c`, `r2c2` (a game's mod turned off by late ticks while the world map loaded, as in T1455's `duel1`; `r2c2` while other threads' builds held the CPU at 100%), `r2b`, `r2c3`, `r2d`, `r2e`, `r2f` (logs, room logs, captures), the captures chosen in `captures/`, the test mods folders `duel-host`, `duel-guest`, the script `run-duel2.sh` and the exe it ran.

## What changed

1. **Every attack of a side strikes the duel's Soras** (`test_room/duel_hits.rs`, `other_volumes`). T1455 judged a Sora's Keyblade and body windows and his spell volumes (Wisdom's shots among them: they join the spell volumes). Now his side's other attack volumes that strike the room's enemies (`enemy_battle_hits::push_other_volumes`) are judged too, as a spell's are (a Reflect barrier first, then the HIT spheres, one landing a Sora a tick, the hit record): a created move's (`move_runner`), a code mod's (`attack_sphere`), his party's, a summon's and a limit's (`party_volumes`: Strike Raid's thrown Keyblade among them). A party member's blow carries that member's numbers; a limit scene's Sora's. [Duel rule: KHC's duel judged only the Keyblade, the body and spells]
2. **K.O. slow motion** (KHC `ko_slow`, `KO_SLOW_TICKS` 60, `KO_SLOW_SPEED` 1/3): host API 1.11 `duel_speed` sets the field's speed (`battle_rules.game_speed`, DAT_140717424) while a duel is on; the duel's end gives it back. A slowed field's skipped steps are not a menu for the code mods (`FieldMenus::up` in a versus room).
3. **System effects** (KHC `sounds`' effects, `FX_GO` 0 on both Soras at GO, `FX_WON` 16 on the winner): host API 1.11 `duel_effect` pushes an `EffectRequest::System` at a world place while a duel is on.
4. **Counts from 0 each start**: `duel_set` with opponents clears the tallies every time, a rematch's too (1.9 cleared them only from no duel).
5. **Host API 1.11**: `duel_speed`, `duel_effect` (group `players`); SDK `API_MINOR` 11, `duel::speed`, `duel::effect`. Docs: `api-reference.md`, `compatibility.md`, `FOR-AI.md` regenerated.
6. **[Test] `KH2RW_DUEL_FORM`** (`drive_room.rs`, `tour_input.rs`): a duel's soak holds that Drive form instead of the soak's turn of forms, its Sora facing the other and attacking every 20 ticks (Wisdom Form's shots); in Limit Form it asks for Strike Raid every 240 ticks.

The rest of the port is the mod's (MP-007, 0.9): the match's cup art from the install (`msn/us/TT05_MS401.bar`'s `ti_t`, `st_t`, `ed_t`), the camera's shots, the flash, the calls of 1 to 3 above, and blows that land only in the fight.

### KHC's rewind and prediction

KHC's host ran both Soras; its joiner saw the host's Sora late, so `duel_rewind` judged the joiner's swings against the host's Sora as the joiner had seen him (at most 6 ticks back), and `duel_predict` stepped the joiner's own Sora at once from his buttons. Here every game runs its own Sora at once (nothing to predict) and judges its own blows against the other Sora as it shows him: the striker's view decides, which is KHC's default `DodgePolicy::AttackersView`, with no cap on how far back. *Defender wins* (T1455) is KHC's other policy. Neither file is ported: there is no host-side history to rewind. A cap on how late a blow may be taken would need both games' ticks in the blow; not done.

## Checks

| Check | Result |
| --- | --- |
| The release build (`--bin KH2RW`) the runs used; this change alone on `951f0875` in a clean worktree: `cargo test` and `cargo clippy` below build it | PASS |
| `cargo test -p code_mods --locked` (32, `sdk_matches_host_api` with 1.11), `cargo test -p main --locked --lib -- duel` (1), on this change alone | PASS |
| `cargo fmt --all --check` on this change alone | PASS for this change; FAIL only at `test_room/summon.rs:1329`, already so at `951f0875` |
| `cargo clippy -p main -p code_mods --all-targets --locked --no-deps -- -D warnings` on this change alone | PASS for this change; FAIL only at `boss.rs:59`, `reaction_command.rs:570`, `world_map/made.rs:222`, already so at `951f0875` |
| Two whole games on one PC (KH2 Multiplayer 0.9, Closed Range, soak tours), run `r2b` (One KO, three matches): blows both ways, K.O.s both ways, `duel_speed` 0.33 at each K.O. and back to 1 after 20 field steps (a second), `duel_effect` 0 on both at each GO and 16 at each result, Damage dealt 16 - 20 and 20 - 16 on 20 HP; captures: the cup's numeral, YOU WIN! / YOU LOSE, the winner's push-in and the loser's rise | PASS |
| Run `r2c3` (Best of 3, host in Wisdom Form, guest in Limit Form with Strike Raid): Strike Raid's ATKP 1866/1867 landing 63 times on the host (and 909 four), round 1, round 2, the match's end by two rounds, STRUGGLE! at GO, the round's score; the host's Wisdom Form never pressed attack in this build | PASS |
| Run `r2d` (Time limit 60 s, damage and magic 0.5; the attack aid added): Wisdom's shots (ATKP 859, spell volumes) landing 31 times on the guest, 83 refused by the hit record and 6 by the guest's Limit scenes' invulnerability, Strike Raid's on the host; the cups' TIME clock counting down (00'55"38, 00'45"80, 00'40"80 five seconds apart) | PASS |
| Run `r2f` (Time limit 60 s, the soak's Soras not kept close): the clock's last seconds (00'03"43 to 00'00"00), the cups' 3, 2, 1 numerals, TIME UP with *A draw*, the DRAW result (equal HP: the host's Drive filled his HP back after he was struck to 7) | PASS |
| Summons striking a player | NOT RUN (no summon in the duel's soak) |
| Two PCs on a real LAN | NOT RUN |

## Uncertainty

- KHC's flash colours are past 1 (KH2's 0x80 scale); drawn here at half (255 for 2.0) over the mod's canvas, not compared with KHC's screen.
- KHC's victory pose is a lobby choice whose default is none (KH2 has no victory pose); not ported.
- The test aids keep a duel's soak close and in one form; what a player does by hand (a summon, a limit other than Strike Raid, created moves, mod attacks) was not run in a duel. A summon's and a party member's volumes are judged with the same path as Strike Raid's.
- The cup art's places are the sheets' own (origin 0, 0), as KHC draws them; not compared side by side with KHC.

## Verdict

PASS at the build, unit and two-games-on-one-PC level for what was run: every attack a duel's soak used (Keyblade, body, spells, Wisdom's shots, Strike Raid's thrown Keyblade) strikes the other player; the K.O. slow motion, the effects, the counts. Summons in a duel and two PCs: NOT RUN.

## Next task

A by-hand two-PC duel; a summon in a duel.
