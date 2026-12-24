# T622 — King Mickey: why Aladdin seems to lie down after the revive (his Quickplay, not a knock-out)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #187. Gate: development of the
test room's Mickey turn; no final gate is inferred. Prerequisites: T201 (party acts), T602, T618. Build identity:
detached worktree from local `main` `165c6c8a`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build
15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t622\`
(decompiles `out\d1`, `out\d2`, `out\d3`; `logs\`; the contact-sheet script `py\sheet.py`). Plain Ghidra 12.1.4
headless on the private read-only project copy `ghidra-kh2-t591`, no MCP. Runs:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t622\` (`run.ps1`, `run1.jsonl`, `cap-run1\`,
`sheet-run1.png`). The question came from T618's `run2` (`fade-run2.png`): after the revive Aladdin looked as if he
still lay on the floor and then got up.

## What the executable does

- **The friend is a new object.** FUN_140400440 (Mickey's object freed) calls FUN_1403c2fc0(objentry, 0, 100, 200,
  300) for each listed friend; it allocates a 0xfa8-byte object and runs the member constructor FUN_1401b06e0 on it.
  The constructor clears the think's fields (the history at +0xed0..+0xef0, +0xf80 and the rest), sets the think to
  FUN_1401b53b0 and builds the character's command table; nothing of the old object (its dead bit, its motion, its
  revive timer) is copied. No stand-up or wake motion is started there.
- **The think runs at once.** FUN_1401b53b0 returns early only while the motion forbids acting (+0x18c bits 2-4
  clear and bit 30 clear). With the battle flag on (FUN_1403abb20 = DAT_142a11404 != 0) it runs FUN_1401b3a30 (the
  emergency pick) and then FUN_1401b1d40 (the decision). Neither tests the current event (FUN_1403ac220), the
  object's fade (+0xa08) or the +0x9b8 bit 4, so a remade friend can choose an action on its first update, during
  Mickey's event "10" and while it fades in.
- **What Aladdin chose.** Aladdin's command table (T201) holds Quickplay, an act of his own script that the engine
  runs (`quickplay`, MP 10, a target 250 to 750 away). Its first motion, 192, is his dash: he dives forward and slides
  along the floor on his back, sword up; 193 is the slashes as he rises.

## Findings

- The rewrite already makes each friend anew: `Follower::spawn` (not KO, no reaction, idle requested), full HP and
  MP, at FUN_1403c2fc0's spot facing Sora, the 15-frame fade (T602, T618). `run1.jsonl` at the remake tick (2414):
  `mickey_friends_back` with HP 55/55 and 28/28, and Aladdin's weapon draw logged on motion 0 (the idle).
- One tick later his think picks Quickplay (`party_bash` act `quickplay`, motion 192, at 2416, MP 100 to 90). The
  captures show the dive and slide (2417 to 2424, his body level with the floor, then lying on his back), the rise
  into the slashes (2426, 2430) and him standing (2435 on). That dive and slide is what looked like "still lying,
  then getting up". Goofy starts his Bash (`blade`) the same tick.
- So there is no knock-out carried over, the remake happens, and there is no extra stand-up motion: the rewrite
  matches the traced behaviour. No code changed.

## Checks

| Check | Result |
| --- | --- |
| al03 tour `run1` (`mickey-al03.json`, `--boss-fight --frames 2460 --autoplay`, `KH2RW_TOUR_DEFEAT=240`, `KH2RW_TOUR_MICKEY=1`, `KH2RW_ENEMY_BOSSES=1`; captures 2412 to 2446) | PASS: revive at 2414, both friends back at full HP; Aladdin's Quickplay starts at 2416; dive and slide 2417 to 2424, standing from 2430 (`sheet-run1.png`) |
| `cargo fmt`, `clippy`, `test` | not needed for this record alone (no code); they passed on the same tree for T623 |
| The same moment in the installed game; hand play | NOT RUN |

## Uncertainty

- That the game's Aladdin also picks Quickplay on his first update after the remake depends on the same random
  rolls and target distance; the trace shows nothing that stops him, but the moment was not compared with the game.
- Motion 192 being a dive and slide is read from the captures of his own motion data, not from the game running.

## Verdict

PASS for the question: the friends come back standing and not knocked out; Aladdin's lying pose right after the
revive is his Quickplay dash, which the game's think may start on the friend's first frame. No change made.

## Next

#187: the other makers of the current event for `event_is_exec`; a side-by-side of Mickey's turn with the game.
