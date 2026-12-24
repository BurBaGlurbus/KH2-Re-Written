# T862 — Gummi flight: the shots' sounds by kind (T858's two ids corrected); the ship's hit sound searched (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T862 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 30) |
| **Prerequisites** | T858, T860 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125z` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r30a` (the HUD panel sites FUN_140232de0, FUN_1402369c0);
- `r30b` (FUN_1401fefc0, FUN_14020fdc0);
- `r30d` (the shot factories), `r30e` (FUN_1402228b0), `r30f.txt` (the 0x21 pool's users);
- `r30g` (FUN_1401f0c50), `r30h` (FUN_1401fe860).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g41.*`.

## What the original does

**Every gun's shot** (gb::GUN, the ship's and the enemies') is made by FUN_1401f0c50 from its kind (+0x92). Each factory plays its kind's sound as it makes the shot:

| Kind | Factory | Sound |
| --- | --- | --- |
| 0x21 | FUN_14021e660 | FUN_1401f6250: se997 #201 |
| 0x22 | FUN_14021f410 | FUN_1401f6230: #204 |
| 0x23 | FUN_140220060 (gb::ENEMY_BOMB) | FUN_1401f6200: #203 |
| 0x24 | FUN_140220690 | FUN_1401f6240: #205 |
| 0x25 | FUN_140221120 (gb::ENEMY_HOMING) | FUN_1401f6220: #206 |
| 0x26–0x28 | FUN_1401f65e0 | FUN_1401f6210: #202 |
| 0x47 / 0x48 | FUN_140219210 (gb::PLAYER_SEARCHING) | FUN_1401f62c0: #23 |
| 0x49–0x4b | FUN_140218630 (gb::PLAYER_BOMB) | FUN_1401f6290: #24 |

The enemies' guns use kinds 0x21–0x25 (missile records 0–4, FUN_1401f0340). The ship's basic gun takes missile record 5, which is kind 0x26 → #202.

**T858's two ids were wrong:**
- #201 is kind 0x21's sound, an enemy shot's, not the ship's.
- FUN_1401fe860's site (0x1401fe96f, #77) is in its camera view switch (FUN_1401ea0d0 / FUN_1401ea150 on the shoulder buttons), not in the dodge. FUN_1401fefc0 plays the same #77 for the same switch. The dodge plays no sound call of its own.

**The ship's hit sound**: no sound call was found.
- The ship's hit (FUN_1401ff340) calls the camera shake (FUN_1402317f0 / FUN_140231910 → FUN_1402c7b70) and FUN_14020fdc0, a table lookup handed to FUN_14019ae60 (not read).
- The shot's hit (FUN_14021ee20) fills hit records.
- The #75 / #76 sites (FUN_140232c20 / FUN_140232de0 / FUN_1402369c0) are HUD panels: layouts and the rank.

[I] The hit's sound most likely comes with its hit effect, and the flight builds no effects.

## Changes

`gummi_flight`:
- the basic gun's shots play #202;
- each enemy shot plays its record's kind sound (#201 / #204 / #203 / #205 / #206);
- the dodge's #77 is removed, with a note on what that site is.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1-1 autoplay flight (`g41`) | PASS: #202 played 852 times (18 dropped at the voice cap), #204 168 (216 dropped), #201 141 (25 dropped), 3:172's 998 #353 twice |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The 25-voice cap counts the mixer's layers, so busy volleys drop sounds the game may not drop.
- [U] FUN_14019ae60 (after the ship's hit) was not read.

## Verdict

PASS: the gun shots' sounds now follow their kinds; T858's two wrong ids are corrected.

## Next

#142:
- the hit effect and its sound;
- the view switch (and its #77) when the flight gets its other camera modes;
- the result screens' sites (#38 – #41);
- the prize pickups.
