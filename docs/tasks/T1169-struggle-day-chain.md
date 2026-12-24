# T1169 — The story chain from Day 4's Usual Spot through the Struggle to Day 5's wonders (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues").
Gate: the story chain (#189); no gate moves. Prerequisites: T1166 (the chain to tt05). Build identity: local `main` at
`6c3b29dd`, Rust 1.99.0 Windows MSVC, a release build with temporary prints that are not in any commit (another
thread's uncommitted edits were in the working tree; no source file changed for this record). Source: the selected
Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): every caller of FUN_1403aabe0, FUN_1403b0a30, FUN_1403aec10,
  FUN_1403fe320, FUN_1403ff000, FUN_1403a8b10, FUN_1402f5fc0, FUN_1402f6590 and its callers, FUN_1403fa230;
- a scan of the `tt` message table for codes 0x12 and 0x15, and the script listings of the tt05 townspeople and field
  objects;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\tt05e` .. `tt05v`, `tt08a`, `tt08b`, `di01a`, `di01b`,
  `di02a`, `tt21b`, `eh00a`, `tt01c`, `tt02c`, `tt02d`, `tt9x`, `tt24a`, `tt11a`, `tt11b`, `tt10y`, `tt12y`
  (`chain.sh`, `hop.sh`, `place.py` beside them).

## What was left

T1166's runs reached tt05 (Day 4) after event 403 and stopped there: the area's one entry waits for signal 9 (event
404), and nothing found then raised it.

## What the game does

- Signal 9 in tt05's program 2 comes from a talk choice. Townsperson 2219's talk (message 0x4490 then 0x4491) asks
  whether to hear the rules; the row that agrees has choice code 0x15 with 9, raised through FUN_1403aabe0(9, 0)
  when it is decided. Programs 3, 4 and 5 do the same with townsperson 2228's three talks (0x4497, 0x4499, 0x449b).
  The rewrite already carries these out.
- The other ways a field raises a signal were checked and ruled out for tt05: kind-3 trigger points (FUN_1403fe320
  case 2; tt05 has none), the field object scripts' `signal_call` (codes 82, 130, 152..154 only), message code 0x12
  (FUN_1403b0a30; only message 16038 in `tt` has it, with 39 and 40), the minigame screens' stored codes
  (FUN_1402f6590; 46/47, 60..65), and the talk Talk-command path (FUN_1403a8b10 case 0x7f).
- The Struggle rounds (programs 84..88, TT05_MS401..MS405) end on the orb count reaching its maximum (FUN_1403fa230
  raises 0x7b, the mission completes) or on the timer (signal 74); MS404 ends on its boss.

## Runs

| Step | Run | Result |
|---|---|---|
| tt05 program 2: talk 2219, choice row 1 | `tt05g` | PASS. Signal 9 at 201, event 404, tt05 entrance 51 with program 3 |
| program 3: talk 2228, row 1 | `tt05j` | PASS. Event 405, programs 84 |
| MS401 (Hayner) | `tt05m` | PASS. Count full at 1785, end code 7 at 2785, event 406 |
| program 4, MS402 (Vivi) | `tt05o`, `tt05q` | PASS. Event 407; the round ends on the timer at 3630 (ten orbs were left on the floor out of the tour's way); event 408 |
| MS403 | `tt05r` | PASS. End at 878, event 409 |
| MS404 (B_EX110 skirmish) | `tt05s` | PASS. Dead boss at 1187, event 410, entrance 54 |
| program 5, MS405 (Setzer) | `tt05u`, `tt05v` | PASS. Event 411; end at 1131; event 412 with two gifts (items 305, 538), to tt08 |
| tt08 → di 1 → tt08 → di 1 → di 2 → tt21 → eh 0 → tt01 → tt02 | `tt08a` .. `tt02c` | PASS. Events 413, 997, 414, 998, 999, 415, 501, 501, 502, each on arrival |
| tt02 entrance 50 (program 12): no entry; arrival in tt09 | `tt02d`, `tt9x` | PASS. Event 503 on tt09's arrival, then 504 (tt24) and 505 (tt11) |
| Day 5 with flag 2157: tt09, tt10, tt11, tt12, tt36 | `tt10y`, `tt12y`, `tt9w`, `tt36w` | No entry fires on arrival. tt10 / tt12's signals 9, 10, 11 are the job board's rows (programs 120, 171, 121, 125: the WORK missions); the wonders run in tt10's map-program world script `tt_mistery`, which starts. The story's next step was NOT RUN |
| Compared with the installed game | — | NOT RUN |

The runs moved Sora with `--story-resume` and the place of a hand-over save (`place.py`, the save's own checksum);
the game walks there through the field's exits.

## Uncertainty

- After MS401, MS402 and MS405 (mission flags 0x571: no clear overlay) the area's entry runs 1000 ticks after the
  end, when the mission's boss overlay reaches its end frame. MS403 (flags 0x1b1) takes 142. Whether the game holds
  that long was not compared.

## Verdict

PASS at run level for the chain from tt05 Day 4 to tt11 (event 505); no code change was needed.

## Next

#189: what `tt_mistery` and the wonders' objects raise on Day 5 (flag 2158 onward); Pence's signal 0x65, menu 0x6b
(`tt_my_2ld`, FUN_140315100 / FUN_140314880), which the rewrite has no screen for; the 1000-tick hold after the
Struggle rounds.
