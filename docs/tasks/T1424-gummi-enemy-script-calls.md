# T1424: Gummi enemy scripts: a call census and ten more calls (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode: later routes' enemies). |
| **Owner** | Gummi finish thread, 2026-12-19. |
| **Prerequisites** | T540/T541 and the Gummi script records before it (`gummi::script`, `BUILT`). |
| **Build/source identity** | worktree branch `gummi-finish` (after 00dd12f0); installed Steam KH2FM PC exe, selected source validated at each run; the install was only read. |

Private evidence (outside the checkout):
- plain-Ghidra decompiles on this thread's project copy (`research\gummi-finish-20261219\out\sc1` .. `sc3`): the
  table-3 wrappers at the addresses below and FUN_1402152a0, FUN_140214e90, FUN_140215180, FUN_1401e7800,
  FUN_1401f2670, FUN_1401e76c0, FUN_1401e6ca0, FUN_140229220 and what it calls;
- a throwaway example (deleted) that listed every gummi object program's calls
  (`%USERPROFILE%\kh2-issues-out\gummi-finish\calls.txt`);
- the runs `probe5`, `probe9` (before) and `r93` (after) in `%USERPROFILE%\kh2-issues-out\gummi-finish\runs`.

## The census

`gummi::script` runs an object's program only when every call it makes is built. Of the 55 gummi object programs
(`obj/G_*.mdlx` type-3 entries), 24 ran before this record; 91 distinct calls were missing among the other 31.
Route 5 and route 9 at level 3 (`probe5`, `probe9`) left 14 of their objects without a program.

## What the executable does (the calls built here)

| Call | Wrapper → worker | What it does |
|---|---|---|
| 0:6 | FUN_14041cf70 | trap_vector_len: xyz length |
| 0:13 | FUN_14041cfe0 → FUN_1403b7680 | trap_vector_roty, as the field's, into its own vector |
| 0:36 | FUN_14041cd50 | trap_vector_mul: four lanes times a scalar, own vector |
| 0:82 | FUN_14041d570 → FUN_140142120 | trap_vector_outer_product: a × b, w 0, own vector |
| 3:52 | FUN_140226d20 → FUN_1401e7800 | an effect from the object's own list (+0x1c8, FUN_1402c6b30) placed at a vector; 0 with no list |
| 3:57 | FUN_140228f20 → FUN_1401f2670 | a weapon's group (+0x90), the group 3:8 fires |
| 3:85 | FUN_140228160 → FUN_1402152a0 | a step along the path at obj+0x460 (FUN_140214e90): the new place (FUN_1401e7150), the facing (+0x28) and +0x38 moved the rate's share toward the path's way and up, normalised; 0 at the end or with no path |
| 3:124 | FUN_1402275c0 → FUN_1401e76c0 | obj+0x58 from a vector, w 0 |
| 3:125 | FUN_140227600 → FUN_1401e6ca0 | obj+0x58 into the shared place vector (DAT_14072fe50) |
| 3:175 | FUN_140229220 | the map's draw group off: DAT_140abcbd8's bit cleared, the group's map objects hidden (FUN_14016ecb0: +0x180 bit 2), its effects stopped (FUN_1402c65a0) |

## What changed

- `gummi::script`: the ten calls above, with eight own vectors instead of five. 3:52 answers 0, as 3:53 already
  does, because the flight has no enemy effect lists ([U]). 3:85 keeps the facing; +0x38 is not kept ([U]).
  3:175 is an event; the flight logs it (`gummi_map_group_off`) because its map has no draw groups yet ([Not built]).
- Six more programs have every call they make: G_EX320, G_EX340, G_ED100, G_OE150, G_OE170 and
  G_EC120_SILHOUETTE (30 of 55).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p gummi --all-targets --locked --no-deps -- -D warnings`; rustfmt on the touched files | PASS |
| Release build | PASS |
| `r93`: route 9 level 3 to the goal | PASS. Goal at 13432; 576 scripts started, none faulted; G_EX320 (844), G_EX340 (846) and G_OE150 (1590) among them; objects short of calls 14 → 10 |
| Compared with the installed game | NOT RUN |
| Tests | NOT RUN (project rule: no full suite; no test covers the script calls) |

## Still missing (by object, the calls it lacks)

- G_OE110: 3:41 3:54 3:110 3:120. G_OE140: 0:44 3:110 3:134. G_EE100/G_EE110: 3:12 3:40 3:41 3:54/3:112 3:81 3:134.
  G_ED110: 0:39 3:12 3:31 3:47 3:55. G_EX100/110/120: 0:38 0:39 0:49 3:51 3:82 3:83. G_ED120: 3:12 3:19 3:21 3:33
  3:50 3:54 3:111 3:112 3:134.
- G_EX240, G_EX250_1, G_EX270, G_EX920, G_EX220, G_EX260: mostly 3:64 3:65 3:70 3:71 3:81 3:84 (places between
  objects and motion queries, not traced here), with 0:46 (trap_vector_homing), 0:49 and part calls.
- G_EC120, G_EC140(_WHITE), G_OE160, G_EB110 and the G_EX900 family (the last boss): 14 to 34 calls each, many on
  effects (table 0's trap_effect_*) and parts (3:100..3:112, 3:133..3:171).
- The table-0 effect calls (0:38 0:39 0:41 0:44 0:49 0:51 0:52 0:85) need enemy effect lists in the flight first.

## Verdict

PASS at build and run level for the ten calls; the census stays open (25 objects short).

## Next task

Enemy effect lists (obj+0x1c8, FUN_1402c6b30) so 3:52/3:53 and table 0's effect calls can be real; then 3:64/65/70/71/81.
