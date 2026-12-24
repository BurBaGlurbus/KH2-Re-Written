# T1258: the story mission sweep, run again after the rule changes of T1215 to T1248

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1258 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1213, T1215 to T1248 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); 281dc84a with T1246 to T1248 (the same code as 7fc1e3eb), then with T1249 |

## Why

Since T1211's sweep, several changes have touched rules that every room
uses. Each was run only in the mission it was made for:

| Task | Change |
| --- | --- |
| T1215 | Scripted enemies steer every frame; enemy scripts get the real world and area |
| T1217 | Dead spawned enemies leave the room's list |
| T1230 | A bigger pending-object list |
| T1237 | Area-cleared counts every group when the room loads |
| T1242 | The enemy attack-team rule |
| T1243 | The "still riding" rule; gauges halved at 60 fps |
| T1244 | Objects in rooms with no mission set flags |
| T1246 | A script's move request adds to animation movement |
| T1247 | Script move requests move Sora |

This task looks for steps that one of these broke.

## Runs

All runs are unattended, with no person playing. The tools are in
`%USERPROFILE%\kh2-story-flags-out\`.

1. **Base sweep.** `msweep.py` ran with T1211's settings
   (`KH2RW_TOUR_DEFEAT=200:30`, 1500 frames), three runs at a time,
   tags `r*`. It covered:
   - every story step that waits on a mission end (signal 0x7 or 0x10):
     T1211's 118;
   - the 16 Twilight Town Day 1 to 5 steps T1211 skipped.
2. **Each fixed mission's own recipe.** `rrecipe.py` reran the aids and
   frame counts from T1214 to T1248 (33 runs, tags `v*`), and compared
   each with the run that passed when the fix was made.
3. **With T1249's aid fix.** The base sweep was rerun on the 94 steps
   where the defeat aid had struck before the room settled or during an
   event (tags `s*`).
4. **Single reruns.** Steps that missed were run again, some with more
   frames (tags `w*`, `x*`, `y*`, `z*`, `u*`). For a few, older builds
   kept in private storage were run to find which change did it.

## Base sweep compared with T1211

134 steps.

| T1211 | Now (with T1249) | Steps |
| --- | --- | --- |
| Own end | Own end | 57 (3 need more than 1500 frames) |
| Forced end | Own end with the defeat aid alone | 28 |
| Forced end | Needs its own aid | 30 |
| Not moved on | Needs its own aid | 3 |
| Not swept (Day 1 to 5) | Own end | 4 |
| Not swept (Day 1 to 5) | Not ended | 12 |

### Own end in T1211, not in the base sweep

None of the four is a game regression.

- **TT36_WORK_FIGURE (step 103) and AL10_MS102 (step 675).** These are
  T1237's change at work. In T1211, DEAD_ALL came when the first group
  fell, before the waves that were still waiting. Both missions now play
  every wave first:
  - The figure job ends at 1370 and `MISTERY_C_END` follows at 2498
    (z103b, 3000 frames).
  - The Treasure Room's waves end at 4310 ("Defeat the enemies at
    Treasure Room"), with a clear bonus, and `111_END_L` follows at 4588
    (x675, 5000 frames).
- **MU09_MS108 (step 298) and HB08_MS102 (step 186).** The defeat aid
  struck during Shan-Yu's start event, or before the story had arrived
  in the room. T1249 fixes the aid, and both end by themselves again.
  T1213's own build fails step 298 the same way (x298o).
- **TT10_WORK_MIRROR (step 106).** With T1249 the aid strikes later, and
  the story signal falls after 1500 frames. In 3000 frames: end at 1160,
  `MISTERY_D_END` at 2498 (z106b).

### Steps that now end by themselves (forced in T1211)

- 23 since T1213's death path: BB03_MS103, BB05_MS104A, BB11_MS102,
  HE19_MS205, MU01_MS103C, MU02_MS103A, CA18_MS202, TR04_MS104,
  TR09_MS204, TR09_MS205, HB01_MS601, HB04_MS403, HB33_FM_LEX,
  AL03_MS103, LK02_MS102, LK14_MS103, NM07_MS204, EH14_MS103,
  EH15_MS104, EH19_MS105, EH20_MS113, EH23_MS112, EH24_MS110.
- 5 more since T1211:
  - HE07_MS103 and HE18_MS108 (T1217);
  - MU01_MS102 (T1230);
  - MU08_MS204;
  - EH22_MS111.

## Each fixed mission's own recipe

All 33 recipes still move the story on, except TT12_WORK_BOX.

| Task | Step | Mission | Earlier run | Now |
| --- | --- | --- | --- | --- |
| T1243 | 100 | TT10_WORK_TIMBER | end 511, signal 1511 | the same |
| T1243 | 108 | TT12_WORK_BOX | end 1490, signal 2498 | **fails**: lost at 950 (see below) |
| T1214 | 196 | BB08_GIMMICK | end 2254 | end 2204 |
| T1215 | 204 | BB12_GIMMICK | end 2339 | end 2329 |
| T1217 | 231 | HE07_MS103 | end 301 | end 451 |
| T1217 | 254 | HE17_MS105 | end 602 | end 882 |
| T1217 | 263 | HE18_MS108 | end 301 | end 421 |
| T1218 | 242 | HE00_MS104A | end 1305 | end 1305 |
| T1218 | 247 | HE00_MS104B | end 1306 | end 1306 |
| T1230 | 267 | MU01_MS102 | end 200 | end 320 |
| T1230 | 287 | MU07_MS106 | end 3713 | end 3709 |
| T1230 | 344 | CA09_MS104 | end 3710 | end 3712 |
| T1246 | 306 | DC02_MS100 | end 2116 | end 2776 |
| T1246 | 309 | DC00_MS101 | end 2656 | missed once (v309); end 2716 on rerun (w309_63) |
| T1247 | 355 | CA03_MS106 | end 1135 | end 1158 |
| T1238 | 385 | PO06_MS101 | end 4705 | end 4706 |
| T1232 | 411 | A_SCT_GIMMICK | end 638 | end 698 |
| T1234 | 414 | TR01_MS101 | end 4956 | end 2988 |
| T1233 | 429 | TR03_MS103 | end 1087 | end 1143 |
| T1232 | 467 | HB16_MS404B | end 1500 | no end in 2600 frames; end 3450 in 7000 (w467): every wave now comes (T1237) |
| T1232 | 468 | HB16_MS404C | end 1100 | end 1160 |
| T1244 | 494 | hb21 rock (FM_MAP1_ROCK_OFF) | flag 2116 | flag 2196 |
| T1235 | 495 | HB24_CONFINE, CONFINE_2 | ends 600, 900 | ends 600, 1500 |
| T1248 | 497 | HB24_CONFINE_3 | flag at 316 | the same |
| T1235 | 498 | HB22_FM_SWITCH | end 660 | end 780 |
| T1238 | 600 | PO07_MS201 | end 7281 | end 7286 |
| T1236 | 665 | AL09_GIMMICK | end 961 | end 1091 |
| T1237 | 668 | AL13_TRAP | end 2400 | end 2400 |
| T1237 | 671 | AL13_TRAP_FREE | end 2400 | end 2400 |
| T1238 | 731 | PO08_MS301 | end 2033 | end 2033 |
| T1239 | 759 | NM10_MS201 | end 4396 | missed in v759 and w759_62; end 4662 on a quieter machine (u759_64) |
| T1240 | 762 | NM00_MS202 | end 3749 | end 3428 |
| T1242 | 766 | NM10_MS203 | end 17272 | end 11269 |

"Missed once" here means the result changes from run to run. The area
loads on other threads, so the tick the room settles shifts with how
busy the machine is, and the rest of the run follows from it.

- NM10_MS201 failed on its own build, KH2RW45, as well (w759_45, u759_45).
- TT12_WORK_BOX failed on its own build, KH2RW51, as well (w108_51a).

The fixes did not break these two missions. Their aids depend on exact
ticks, so they are fragile.

## Steps that still need a forced end or an aid

- **Pass with their own aid** (T1214 to T1248): BB08_GIMMICK,
  BB12_GIMMICK, HE00_MS104A, HE00_MS104B, HE17_MS105, MU07_MS106 (5000
  frames), DC02_MS100, DC00_MS101, CA09_MS104, CA03_MS106, PO06_MS101,
  PO07_MS201, PO08_MS301, A_SCT_GIMMICK, TR01_MS101, TR03_MS103,
  HB16_MS404B, HB16_MS404C, HB24_CONFINE, HB24_CONFINE_2,
  HB24_CONFINE_3, HB22_FM_SWITCH, AL09_GIMMICK, AL13_TRAP,
  AL13_TRAP_FREE, NM10_MS201, NM00_MS202, NM10_MS203, TT10_WORK_TIMBER,
  and hb21's rock.
- **No aid that works:**
  - TT12_WORK_BOX: the recipe depends on exact ticks.
  - TR02_MS102B (step 424): the run's tick stops at 667 while frames
    go on. This also happened in T1211 (`exit@667`); now the run waits
    until the 900-second timeout. Not looked into.
  - TR02_MS102_FREE (step 509).
  - HB17_MS405 (step 474): T1235 found it needs no change, but the base
    sweep's 1500 frames do not reach its end.
- **Day 2 and 3 jobs:** TT06_WORK_LETTER, BAGGAGE, PERFORM and
  TT07_WORK_POSTER, WORM, CLEAN, with their six FREE replays. These are
  minigames. The defeat aid does not play them, and no aid does yet.

## Checks

| Check | Result |
| --- | --- |
| No step that ended by itself in T1211 lost it to a game rule (base sweep, reruns) | PASS at unattended-run level |
| Each fixed mission's own recipe | PASS for 32 of 33; TT12_WORK_BOX fails on its own build too |
| Runs that crashed | 3, all from one GPU device loss (`DeviceLost`, driver) that hit every running instance at once (s359, w316, w759_63); each rerun |
| `cargo test` | NOT RUN (project rule: only the checks a change needs; none covers these runs) |
| Play by a person | NOT RUN |

## Uncertainty

- Each run is a single, unattended run from the story walk's progress
  at that step, as in T1211. Runs differ with machine load, so one pass
  or one miss is not proof. The two flaky aids above show this.
- A forced end, or an aid that walks or places Sora, says nothing about
  whether a person can win the fight.

## Verdict

PASS at unattended-run level. The rule changes broke no story step. The
two steps that got worse were the test aid's fault, fixed in T1249.
Whole-game play by a person: NOT RUN.

## Next

- TR02_MS102B's stopped tick at 667.
- A sturdier aid for TT12_WORK_BOX.
- Aids for the Day 2 and 3 jobs.
