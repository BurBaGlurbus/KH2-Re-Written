# T1528: Donald, Goofy and the guests level up with Sora (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1528 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fights that show it) |
| **Build/source identity** | local main at 3943e5ab plus T1526, T1527 and this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | DONE 2026-12-22 |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`), `t1528/` and `runs/party/`; `expect.py` compares every party record of a save image with the installed tables |

## Fault

In the game every character's record shares Sora's EXP and goes up by its own level table
(`FUN_1403ecf30`, `FUN_1403ed7d0`), and a boss's bonus rows go to each character they name
(`FUN_1403edca0`). In the rewrite the members stay at level 1. Seen in played fights: beside a
Sora of level 15 to 22, Goofy has Strength 5 and Donald 1.

## Change

New `test_room/party_growth.rs`; changes in `game/player/src/party_members.rs` and in `test_room`:
`camp_load.rs`, `camp_menu.rs`, `chest.rs`, `game_save.rs`, `level_growth.rs`, `mickey.rs`,
`party_limit.rs`, `party_room.rs`, `party_room/loading.rs`, `prize_room.rs`, `room_enemy.rs`,
`room_launch.rs`, `room_load.rs`, and a `mod` line in `test_room.rs`.

- Each EXP gain raises every character record by its own level rows; a bonus level's rows go to
  the records they name (HP, MP, item, accessory and armor slots, abilities off). The members' own
  strength, magic and defense follow the level.
- Ping and Mulan are one record (`FUN_1403e60c0`). Ping had none at all before: his levels were
  lost at every room change, and he had no abilities or slots.
- A save from an earlier build of this program has the party at level 1 with the EXP of its story.
  It is brought up on loading: the levels and the boss bonuses its story has earned. (The original
  game never has such a save. A save it wrote has the levels in it and is left as it is.)

## Checks

| Check | Result |
| --- | --- |
| The routines against the exe (`FUN_1403ecf30`, `FUN_1403ed7d0`, `FUN_1403edca0`, `FUN_1403edf90`, `FUN_1403e60c0`) | PASS, read whole |
| An earlier build's save at step 293 (EXP 1269, party at level 1), played on through 13 rooms of the Land of Dragons | PASS: Donald, Goofy, Beast, Auron and Ping/Mulan end at the level, HP, MP, slots and bonus abilities of the tables (EXP 4110: 14, 14, 15, 15, 15) |
| A guest's boss bonus in play (row 43, Ping: +15 HP and an ability), then Mulan in his place | PASS: she has them |
| Saved at a save point (step 673, ten records), loaded from the title's Load list | PASS: all ten as the tables |
| Played on from that load through two worlds | PASS: 30 to 31 at the EXP of the tables |
| Donald's and Goofy's own boss bonus as it is won | Not seen as it happens (the fight above has no row for them); their earlier rows are right after loading, by the same routine |
| The camp: Donald's Status at EXP 54474 | PASS: level 30, Strength 15, Magic 20, Defense 18, AP 12, next level in 3265, as the tables |
| `rustfmt --check`, `cargo clippy -p main` on the touched files | PASS: no new warning |
| Test suite | NOT RUN (project rule) |

## Verdict

PASS for levels and bonuses in play, over rooms, and through a save and a load.
Next: T1527, the fights.
