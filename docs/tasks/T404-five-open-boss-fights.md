# T404 — Where the five open boss fights stop

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("continue", after T383 left five fights that do not end). Gate: diagnosis for development of boss fights; no final gate is inferred. Prerequisites: T383. Build identity: local `main` at `0893958` (T401-T403), release. Source: the selected Steam KH2FM build; the install was only read. No code change.

Private evidence (outside the checkout): tours `s-axel`, `s-xemnas`, `s-lexaeus`, `s-marluxia`, `s-xaldin99` (T383's build) and `mar-e145`, `mar-e150` (this build) under `%USERPROFILE%\kh2-1.0-out\runs\`; script listings in `research\enemy-1to1-20261027\runs-20261031\tools\lst`.

## Findings

| Fight | Where it stops | What the logs show | Likely next step |
| --- | --- | --- | --- |
| Marluxia (hb38, programs 150/145) | He never fights | He spawns at scene y −870 and falls without end at 16 a tick (mode 0x181, no floor), with the act `mode_battle_boss` restarted each frame. Sora falls too when the tour moves him there. The event program (145 or 150) changes nothing; the map's mask stays 0x3 | Find what gives the arena its floor: a collision group the area or his script turns on (bg_show), or the spawn height |
| Axel (tt20, 213/137) | No damage either way | He moves and attacks on the floor (`atk_burst`, `atk_slice`); 9 of his hits reach Sora for 0, and none of Sora's reach him | Check his TARGET shapes and his sheet 78's attack power against a level-1 Sora |
| Xemnas (eh19, 208/59) | Sora's hits do 0 | 44 hits land with damage 0 from full HP; patterns 0x8404 throughout | Find which pattern bit or sheet row zeroes damage; in the story fight he is beaten through reaction commands the tour does not use |
| Lexaeus (hb33, 148/142) | Held at 1 HP | Hits land; the kill veto keeps him at 1 | A finisher (ATKP "can kill" bit) must land; not a defect until the tour lands one |
| Data Xaldin (bb15, 97/97) | Held at 1 HP | As Lexaeus, in `warp` | As Lexaeus |

## Checks

| Check | Result |
| --- | --- |
| Marluxia with event programs 145 and 150 | Both fall the same way |
| Any fix | NOT RUN: none was made |

## Verdict

Diagnosis only. Marluxia and Axel look like defects in the rewrite; Xemnas, Lexaeus and data Xaldin may only need the commands and finishers a player uses.

## Next

One task per fight, Marluxia's floor first.
