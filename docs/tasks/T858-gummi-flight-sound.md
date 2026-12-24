# T858 — Gummi flight sound: its banks, 3:172, the dodge and the basic gun's shots (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T858 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 28) |
| **Prerequisites** | T855, T857 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125x` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r28a`–`r28e` (the bank table and its loaders);
- `r28f.txt`, `r28g.txt` (FUN_1401de150's and FUN_140212650's callers);
- `r28i` (the 58 callers disassembled) and `r28-sound-sites.txt` (each call site with its sound id);
- `r28k.txt`, `r28l` (FUN_14021e660, FUN_1401fe590, FUN_1401fecd0);
- `r28m`, `r28n`, `r28o` (the ship's hit, FUN_140209920, FUN_1401ff7f0, FUN_14020d560, FUN_140200440).

Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\g35.*`, `g36.*`, `g37.*`.

## What the original does

- **Loading** (FUN_140212540; FUN_140212690 / 710 / 790 reload one each):
  - `gumibattle/se/se997.win32.scd` into slot 4;
  - `gumibattle/se/se998.win32.scd` into slot 0x32;
  - `gumibattle/se/se020.win32.scd` into slot 0x14, while FUN_140151b20() < 9.
- **Bank numbers.** FUN_1401dcd10 → FUN_1401e0be0 reads each file's own number from its header (FUN_1401e0d70: SEDBSSCF +0x36) and enters it in the 27-slot bank table DAT_1407282f0 (FUN_1401e0880 looks a number up).
- **Playing** (FUN_1401de150, the same routine the field uses):
  - a request `bank × 1000 + id` takes a voice from a pool of 25 (FUN_1401dd510; none past 25);
  - the voice keeps the place it is given (FUN_1401deb50 links it in).
- **The flight's own sounds** go through FUN_140212650 / FUN_140212670 with a constant id. There are 71 call sites, all in bank 997 (`r28-sound-sites.txt`). Among them:
  - the dodge (FUN_1401fe860 at 0x1401fe96f, id 0xf36d5): 997 #77;
  - the basic gun's shot (FUN_14021e660, a type 0x21 shot, → FUN_1401f6250, id 0xf3751): 997 #201, one per shot made;
  - the stage-end and result screens' sites (FUN_140207c30, FUN_140210730), which play 997 #41 / #39.
- **Not traced:** the ship's hit (FUN_1401ff340) calls no sound site directly; its presentation routines (FUN_140231xxx) were not read.

## Changes

`gummi_flight`:
- `FlightAudio` reads the three banks from the source, registers them under their header numbers (`visual::sound::Banks`) and opens the sound output.
- A tick's sound requests (`Flight::sounds`) play after it (`play_sounds`), 25 voices at most.
- The requests come from:
  - 3:172 (the enemies' scripts);
  - the dodge's start;
  - each shot of the basic gun.
- Each request is logged (`gummi_sound`: id, found, played).

## Findings, for the next steps

- **3:114** (FUN_1402144f0 → FUN_140209920) adds one to the result's destroyed count (+6). Through FUN_1401ff7f0 it also gives the ship's gauge at +0x1308 the record's +0xf, when FUN_1402311f0 allows. The flight still counts kills where its own hit destroys an enemy (`Script::destroyed`); the reward is logged.
- **3:135's prizes** (FUN_14020d560) are pooled objects (DAT_140af7368, 0xb0 each) thrown in a random way. They are not built in the flight.
- **3:106's knock-back** (FUN_1401fd7e0 → FUN_140200440) does four things:
  - sets the ship tumbling: an axis at +0x478 across its up and the way, a spin at +0x5d0 from the record's +0x24, either sign at random, and flags 0x6000;
  - puts it in state 5, with the playerparam's +0x1c / +0x20 times;
  - pushes it along the way;
  - starts its invincibility.
  State 5's movement (FUN_1401fd1e0 case 5) was not read, so it is still logged only.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1-1 autoplay flight (`g35`) | PASS: banks 997, 998 and 20 registered, the output opened; 3:172 (998 #353) twice found and played. (Its dodge and `g36`'s shots used ids misread from hex, 997 #213 / #137; corrected to #77 / #201 and run again as `g37`.) |
| The same with the corrected ids (`g37`) | PASS: 870 shot sounds (997 #201), the dodge (997 #77) and 3:172 twice (998 #353) found and played |
| Heard side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The sounds play unplaced: the voice's place and its pan by the camera are not built.
- [I] se020 is always loaded; FUN_140151b20 was not traced.
- [I] The 25-voice cap counts the mixer's voices (layers), not the engine's requests.
- [U] The ship's hit sound and the other 68 sites' callers are not wired.

## Verdict

PASS: the flight plays its sounds from its own banks, through the shared bank and mixer code.

## Next

#142:
- the other sound sites (the ship's hit, its missiles, the result screens);
- state 5's knock-back;
- the prize objects;
- the destroyed count from 3:114.
