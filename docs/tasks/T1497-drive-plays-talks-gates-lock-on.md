# T1497: [Test aid] The story drive plays talks, gates and mission lock-ons (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1497 |
| **Gate** | P11 story progression (#221, item 3: fewer stand-ins) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1201 (story chain from data), T1204 (signal senders), T211 (reaction command), T326 (talk text), T170 (lock-on) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495, T1496 and this change (test build `binZ`) |

## Question

About half the walk's steps were stood in for. The largest group is "raise": the drive raising a
step's signal itself. Which of those can the drive do the way a player does?

## What the raises are

The unbroken run stopped on 2026-12-20 passed steps 1 to 688: by itself 343, played 47 (exit 34,
zone 13), stood in 298 (raise 199, defeat 56, warp 41, object 2). Of the 199 raises, by what in
the room's data sends the signal:

| Sender | Steps |
| --- | --- |
| A mission is running (the signal is the mission's end or a count) | 72 |
| A gate's command or script | 42 |
| A talk (a person's or a talk point's script) | 14 |
| A point of kind 1 | 2 |
| Other (mostly signal 1, the job board's 0x3c to 0x41, 0xa1, 0x2e / 0x2f) | 70 |

(One of the 199 is counted in none of these rows by the private census script; the rows sum to
200 because one step has two senders.)

## Change

All of it is the test aid's (`KH2RW_STORY_DRIVE`).

- `story_drive.rs`: before it raises a step's signal, the drive looks for what sends it in the
  room: a living person whose talk script raises it, a talk point, or a gate. It stands Sora beside
  it and asks for Triangle on that owner's reaction command for most of a stand-in period, pages
  the talk window, and on a choice picks the row whose script raises the signal. It waits while a
  talk is open. In a mission it presses lock-on once first (a manual lock raises its own signal).
  The old stand-ins stay as the fallback, in their old order.
- `reaction_command.rs`, `field_npcs.rs`: the unattended press, the paging and the choice row ask
  the drive.
- `visual/dialogue.rs`: the talk window gives its page's choice rows.

## Steps and evidence

Chain run `tk1` from step 10 (Day 1). Logs are private, outside the checkout.

| Step | What happened |
| --- | --- |
| 11 | talk: the person's script raised the signal, the event started. Played |
| 12 | by itself |
| 13 | lock-on, then the mission ended by itself. Played |
| 14 | lock-on, then the defeat stand-in |
| 16 | exit. Played |
| 17 | gate: Sora at the gate, its signal came one tick later, the event started. Played |
| 18, 19 | lock-on, then defeat and raise stand-ins |

The run was ended at step 19 when its window was closed from outside (see the run record); it did
not fail.

## Checks

| Check | Verdict |
| --- | --- |
| A talk step played by pressing Triangle at the person | PASS (step 11) |
| A gate step played by standing in the gate | PASS (step 17) |
| A mission step ended after a real lock-on | PASS (step 13); steps 14, 18, 19 still needed defeat |
| A talk with a choice row | NOT RUN (none in steps 10 to 19) |
| The whole walk with this drive | NOT RUN here (the unbroken run's record) |
| `rustfmt --check` on the touched files | PASS |
| `cargo clippy` | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- Only ten steps were run. How many of the 56 gate and talk raises now play is known only when the
  unbroken run has passed them.
- Fights are still ended by the defeat stand-in; the 72 raises inside a running mission mostly
  follow from that. The 70 "other" raises (job board and the like) are untouched.
- The drive still places Sora beside the person or gate; it does not walk there.

## Verdict

PASS (test aid) at the level of run `tk1`.

## Next

T1498; the unbroken run's record with the new counts.
