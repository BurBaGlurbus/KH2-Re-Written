# T1102 — Riku's limit: the row command and the held gauge (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: party limits (P15 work) in the test room only; no gameplay gate moves. Prerequisites: T1085 (the limit props),
T721 (guest limits and their tour). Build identity: local `main` at `68d350bf` plus this change, Rust 1.99.0 Windows
MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted made-cutscene
and player edits were in the working tree; this change touches none of their files). Source: the selected Steam
KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191a\` .. `g191c\`: FUN_1403d9130, FUN_1403fa140, FUN_14040d810, FUN_1403d7fa0,
FUN_1403d7470); a throwaway listing of the range triggers in `limit/us/riku.bar`, not committed
(`%USERPROFILE%\kh2-issues-out\pass-20261202\rikulim_tmp.rs`); the runs `runs\riku7` and `riku8` with their captures.

## What T1085 left

In the eh runs, Riku's command 572 (the Attack row's, whose branch makes P_EH010) was never taken, and the gauge
stayed at 299 for the whole limit.

## What was found

**The gauge.** FUN_1403d9130 runs the gauge down only while no participant's object has bit 0 of +0x194 set. The
limit's player object comes first, then its two members. FUN_1403d7fa0 stores the participants. In the motion player
(FUN_14040d810), range event 0x2d sets that bit, which the rewrite already ports (`HOLDS_TIME`). In `riku.bar`, Sora's
motions (key 0010) 252-256, 258 and 259 carry a 0x2d range over their whole length; only 257 has none. So while Sora
plays them the gauge holds, in the game as in the rewrite. The new log field shows the bit set on Sora's motion
through the limit (`riku7`). This is the data's rule, not a fault.

**Command 572.** It is a decider-0 command on chain 584. Sora's motions open that chain with range 0x1a (frame 70 of
253 and 254, 90 of 256, 138 of 255). The tour pressed decide on the row only after 240 ticks without a reaction
command. When 572's window opened, 573 was also offered on the reaction record, and the tour's reaction press won
(the reaction record goes first, as before). So the command was refused only while its window was shut, and later
passed by.

## Changes

- `guest_limit_tour`: `KH2RW_GUEST_LIMIT_ROW=<command>` takes the row command whenever the limit offers that command
  there. The reaction button is held back while it is offered, so a branch the reaction commands pass by can be
  reached.
- `party_limit`: the `party_limit_tick` log adds the motion's word3 (+0x194: bit 0 holds the gauge) for Sora and for
  each member.

No rule of the limit changed.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Riku's limit in eh (`limits-area-eh.json`, `KH2RW_GUEST_LIMIT_TOUR=1`, `KH2RW_TOUR_SORA_HP=999`), `riku7` | Sora's word3 bit 0 is set through every motion of the limit (the gauge holds at 299). Riku's is 0 |
| The same with `KH2RW_GUEST_LIMIT_ROW=572`, `riku8` | PASS. 572 is offered at 1495, decided from then on, and taken at 1633 once Sora's chain window opens. P_EH010 is made (entry 2145, prop 40), its model is read, and it is drawn ("XIII Blades" on the row, capture 1700). It is taken again at 1777 (prop 41), and 574 is offered next. The run ended at 1803 after its last capture |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Whether the installed game's gauge visibly holds through Eternal Session was not watched. The rule and the data
  say it holds while Sora plays any limit motion except 257.
- The limit was not run to its end with the row branch taken; 574 and what follows were not followed.
- T1085's record says 572 was "decided many times and never accepted". That was the window and the tour's order, as
  above.

## Verdict

PASS for the change: Riku's 572 branch and its prop are reached in a room run, and the held gauge is explained.

## Next task

#191's other items: Mulan's limit in a room with Mulan, Tron's `SeqFocus`, FUN_1403b9ac0 and the camera-radius push,
op 0x31's end and op 0x46's mode byte.
