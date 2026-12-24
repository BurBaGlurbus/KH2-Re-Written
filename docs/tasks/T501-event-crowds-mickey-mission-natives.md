# T501 — Event crowds, Mickey's prompt and deck, mission natives (#186, #187, #163, #156, #155)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-08 to 2026-11-10, requested by burba through the project coordinator. Gate:
battle, events and game over (P19/P23/P24 work); no gameplay gate moves. Build: branch
`enemy-ai-crowds-mickey` from local `main` `f21d0e61`, with `main` merged in at `1a216101..38bf91c6`.
Source: the selected Steam KH2FM build 15194255, validated at each run; the install was only
read. Plain Ghidra 12.1.4, headless, read-only project copies.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-cmk\ea\` (`crowd\out\ce1`..`ce5`, the
SeqMob and tag decompiles in `seph\out\t1`..`t6`, `mickey\out\mk1`..`mk5`, `rf1`..`rf3`, `fs1`,
`fd1`, `natives\out\n1`, run logs `mickey\al03d.jsonl`..`al03f.jsonl`,
`natives\zz-eh23-*.jsonl`, crowd event captures `crowd\run-*`), and the probe `ea\zz_probe.rs`.

## What the executable does (translated here)

- **Event crowds (#186).** SeqMob (0x4F, FUN_1402d23b0) makes the actor's object at the record's
  place and yaw (only while it has none) and calls its vt+0xf0 with the record's box and count.
  CROWD_EVENT (subs 10/11/14, FUN_14041eed0) and CROWD_N_MU060 (sub 15, FUN_1403e5990) fill the box
  with FUN_140412820's grid cells; a townsperson takes kind DAT_14074d4e0 (group 3, 112 high) when
  the generator's word is negative, else DAT_14074d4d0 (group 0, 108.8), and drops to the floor
  (FUN_1403f3dd0, 1000/200, mask 4). Each record keeps its offset from the object (+0x38) and
  follows the object's matrix (FUN_14041f100). Pools: 1000 records per objentry, 6000 for N_MU060.
  Installed users: dc00 106/107, eh20 140, lk16 101 (N_LK070 1..3), mu07 203, mu09 118 (N_MU060),
  tt40 012.
- **Tag 200** (FUN_1402dbd40 → task FUN_1402dbc80, only mu09 118): for 64 frames a band 375 deep
  across x ±18000 from z −6850 steps 375 a frame; FUN_1403e5c80 moves each N_MU060 member inside it
  whose sprite group (+0x14) is still its kind's to the next group. Tags 100/101 are only in the
  Atlantica musicals (lm 900–905): 101 raises signal 0x87; 100 (FUN_1402d9ee0) is the musical's
  result check. Tag < 100 calls the event caller's callback (DAT_140b651d8). Opcode 0x41
  (FUN_1402da910) sets or clears status bit 5; no installed event uses it.
- **The sweep that throws M_EX760 members.** FUN_140427d30 walks the attack list (DAT_142a24b40,
  FUN_1403cfe70) for an attack whose parameter id (+0x18) is 0x44: ATKP 68, the radius-100 blow
  M_EX770's script makes (`attack_new(68, -1, 0)`).
- **Mickey (#187).** FUN_1403fc7a0 sets task byte +0x14 at the roll and then opens pause definition
  10 (Result 9 "Mickey comes", result 8 the ordinary list) through FUN_1403fcc50: 9 → state 7
  (FUN_1404158c0), 8 → GAMEOVER.mset and state 8. FUN_140400a30 (step 4) takes the friends off.
  Mickey's record comes from FUN_1403c0620(character 4, kind 0xb) → FUN_1403a14e0 (party record
  `character − 1`); FUN_1403c1d90 sets HP = min(+4, +5), max +5; FUN_1403c2040 fills MP (+0x180 /
  +0x184). His deck is FUN_1404060e0 mode 1, DAT_1405cc458: (0x1c6, selector 1 — FUN_1403b1590
  shows the reaction there), (Pearl 0x1c4, 3 = Square), (Attack 1, 4 = Cross). Pearl's handler
  (FUN_140415500 / FUN_140415c20) stores the command's +0x1c (18) in obj+0xd58, which
  FUN_1403d7e90 spends as MP at a motion trigger, then plays motion 0xc2 and 4.
- **Mission natives (#163).** 1:26 FUN_14042e390 returns DAT_14071700e (the place record's battle
  program); 1:310 FUN_14042c020 returns objentry +0x50 (a float) through the object; 1:317
  FUN_140430920 sets status bit 17; 4:15 FUN_1403fb4d0 takes the running mission's 2D widgets down
  (FUN_1403fc0f0) or asks for it (+4 bit 1). 1:344 FUN_14042c500 drops the object's meshes.
- **Ride (#155/#156).** FUN_14040a0a0's displacement goes whole into the move before collision.

## What changed

- `enemy::crowd`: `grid_each` (cells yielded one at a time, so the loop body's draws interleave as
  the exe's; M_EX760's rare lift too), `place_event`, `event_follow`, the townspeople's kinds,
  `wave` (tag 200), members' own sprite group, `SWEEP_ATTACK`; 3 new tests.
- `cutscene::load`: crowd actors load with no model; their members are placed while the event
  loads (`EventCrowd`, with the map's floor). `cutscene::fx`: they are drawn from the record's
  frame as program 203 points; tag 200 runs the band.
- `data::motion`: a curve's key start is unsigned (mu09 118 has more than 32767 keys).
- `test_room::crowd`: `sweeping` reads the script attacks for ATKP 68.
- `test_room::game_over` / `mickey`: the roll, the list-10 prompt, Mickey's arrival on result 9 with
  his record's HP and MP, the friends leaving and coming back, Square = Pearl (18 MP).
- `enemy::traps::service`: 1:26, 1:310, 1:317, 4:15, 1:344; `Sysobj::entry_weight`; the place's
  battle program (`enemy::world::set_place_battle`); 1 test.
- `player`: the outside push's vertical part; the room's ride carries it.

## Checks

- Unit tests: `cargo test -p enemy crowd` and `mission_natives`, `cargo test -p player`: PASS. The
  full fmt/clippy/test/build list (with `main/skate3`) is recorded in the merge commit's report.
- Events (`KH2RW.exe event … --load-only`): lk16 101, tt40 012, mu07 203, dc00 106 used to be
  rejected ("textured inspection requires exactly one nonempty tim_"), now load; mu09 118 also needed
  the unsigned key start. Captures show the Pride Lands herd (lk16), the sky swarm (mu07) and the
  Dusks (tt40). eh20 140 is still rejected by an unrelated effect texture ("DPD texture outside the
  PSMT8 profile").
- mu09 118: 5856 townspeople are placed; the map has no floor under their box, so they keep the
  record's height, as the exe's drop would. No capture shows them (no actor of that event is drawn
  in the captured shots either), so tag 200 is checked by a unit test only.
- Mickey, al03 (Volcanic/Blizzard Lord, `KH2RW_TOUR_DEFEAT=240 KH2RW_TOUR_MICKEY=1`): roll passes,
  the death event plays, list 10 opens, result 9 brings Mickey with HP 20/20 from his record,
  Square takes Pearl (motion 0xc2 starts; its trigger plays element 1 and a vibration at frame 45),
  the light fills at tick 1696 and the revive at 1720 hands Sora back.
- B_EX180 (eh23, programs 81 and 40): still faults at word 10031 — its script reads the position of
  the object its search for entry 2140 (B_EX260) found, and the room places no B_EX260 (it is in set
  b_99). N_EX760_BTL (wi03 53) ran 1500 ticks without a fault.

## Not built / uncertain

Pearl's shot (no attack is made after the motion's trigger), the list-mode deck art for Mickey,
Sora's body lying in Mickey's slot 0xfc, Mickey's strength and defence, the HP Sora gets back,
tag < 100's callers, tag 200's +0x17 byte, opcode 0x41's readers, the B_EX180 / B_EX260 placement,
the other #155/#156/#163 items listed in their issues. Nothing was compared with the original game.

## Verdict

PARTIAL: event crowds load and draw; Mickey's prompt, HP, MP and Pearl's command run in al03; the
mission natives are translated. #186, #187, #61, #155, #156 and #163 stay open.
