# T865 — Gummi flight: the prize objects traced (made, flown, collected); not built (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T865 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 31) |
| **Prerequisites** | T860 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126a` (no code change) |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`: `r31b` (FUN_14020d560, FUN_14020d760, FUN_14020e260), `r31c` (FUN_14020e630, FUN_14020eb70, FUN_1401ffc60, FUN_140209940), `r31d.txt` (the constants).

## What the original does

**Made.** FUN_14020d560(enemy, kind) takes an entry from a pool (DAT_140af7368, 0xb0 each, a free list at +0xbafc counted by +0xbf40, at most 16 held back) and sets it up:
- +0x10: a random way in the plane (two LCG draws, normalised);
- +0x80: the enemy;
- +0x95: the kind (0 or 2);
- +0x96: 0x80d0;
- the entry joins the list DAT_140af7310 / DAT_140af7318.

**Each frame.** FUN_14020d760 runs FUN_14020e260 on each prize, returns the finished ones to the pool, and sorts the rest by depth to draw. FUN_14020e260's states (+0x94):
- **0 — start.**
  - +0x88: a random time, 20 × (1 + r).
  - The place is taken from the enemy's (FUN_1401e66a0) and turned into the rail's frame (FUN_1401e9f80), into +0x20.
  - The speed +0x8c is 5 below a depth of 100, 40 at 500 and above, linear between (35 per 400), then times 0.9 r + 0.1. Its slowing +0x90 is a tenth of that.
  - A prize behind the rail (depth < 0) is marked +0x9b. Then it goes on to state 1.
- **1 — fly out** (FUN_14020e630).
  - It moves along its way at +0x8c, which falls by +0x90 a frame to 0.
  - When +0x88 runs out it goes to state 2: +0x88 = 450, a goal in the screen box at least 100 out (FUN_1401e9bd0, FUN_1401e9330) at +0x30, speed 40, and the way toward it.
- **2 — drift** (FUN_14020eb70).
  - It moves along its way, its speed set by its depth (20 below 100, rising by 20 per +0x5608 to 40).
  - Its colour and alpha (+0x96 / +0x97) follow the depth.
  - It ends (state 5) if it crosses the rail's plane or +0x88 runs out.
  - When the ship (FUN_1401fd150) is within its pick-up reach of the prize in x and y (FUN_140225f40 + DAT_1405b3a48), with the depth under 400, it goes on to state 3 (the rest of the routine).
- **3 — home on the ship.**
  - It turns toward the ship's place (FUN_1401e9a30) each frame and moves at +0x8c, which grows a frame at a time to 20.
  - It keeps a four-place trail (+0x40 .. +0x70).
  - Within 30 of the ship it goes to state 4.
- **4 — collected.**
  - Kind 0 is a medal. It adds the medal value (FUN_140207c30), runs FUN_1402339b0, adds one to the result's medal count (FUN_140209940: +0x12) and plays se997 #71 (0xf36cf).
  - Kind 2 is a heal. It gives the ship HP (FUN_1401ffc60: the HP's factor × playerparam +100, FUN_1402265e0; flag 4) and plays se997 #72 (0xf36d0).
  - The prize ends.

## Findings

- T860's prize records are what FUN_140214570 hands to FUN_14020d560: +0xd prizes of kind 0 (medals) and +0xe of kind 2 (heals).
- **Not built this round:**
  - the flight has no screen-box helpers for the drift's goal (FUN_1401e9bd0 / FUN_1401e9330) and the pick-up reach (FUN_140225f40);
  - the prizes are not drawn;
  - the result has no medal count yet (T859's note on `rules`).

## Checks

| Check | Result |
| --- | --- |
| Reading | PASS |
| Built | NOT RUN |

## Verdict

PASS as a trace. The pickups remain to be built.

## Next

#142: port the prize states (FUN_14020e260 with FUN_14020e630 / FUN_14020eb70 and the screen-box helpers), draw them, and add the medal count and the heal; then the hit effect.
