# T1309: the musicals' score HUD (#192)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #192 (Atlantica) |
| **Owner** | issues pass 2026-12-15 |
| **Prerequisites** | T462, T1295, T1296 |
| **Build/source identity** | local main after e3889a76; KH2FM Steam PC exe, selected source validated at every run |

## Why

The musicals showed their note prompts and judgements but none of the song's score pieces: no combo or score digits, no
song 1 notes, no GAUGE3 needle and no GAUGE4 bar.

## What the executable does

- Once the event's head program has run (FUN_1402cc180), FUN_1402d9d50 builds the song's HUD by its number
  (FUN_1402d9ae0: `lm_event_901`..`905` give 1..5; event 900 gets none). Every piece is a dk::Sprite on
  `mg_lm_mu.2ld` at priority 0xaf0 (FUN_14016a900), with an X origin of 0x55 or -0x55 (85 units right or left of
  the 4:3 layout).
- Song 1, `sa::MUSICAL_SCORE1` (FUN_1402dc5b0, update FUN_1402dc700): a frame (group 0x15, then 0x16) and five notes.
  With the counter at c, 5 − c notes stand (groups 1/5/9/13/17, then 2/6/10/14/18). When the counter rises, the top
  notes pop (groups 3/7/11/15/19, the queued loop kept, FUN_14016b270); a popped note shown again starts over.
- Songs 2 and 5, `sa::MUSICAL_SCORE` counters (FUN_1402e0540, update FUN_1402e0820): a frame, then n digits hung on
  it, digit k one group pitch (FUN_140192e00) per place right of the leftmost. On a change, the digits take the
  value's groups (FUN_14018c410) and every leading zero but the ones' takes the table's blank. Tables (13 words: digits,
  blank, frame, the frame's next group) at 0x140742110 / 148 / 180 / 3c8 / 400.
  - Song 2 (FUN_1402dc9e0): the max combo (right), the combo and a fixed 5 (left), three digits each.
  - Song 5 (FUN_1402dd5d0): the score and a fixed 30000 (left), six digits each.
- Song 3, `sa::MUSICAL_GAUGE3` (FUN_1402dcf20, update FUN_1402dcbd0): a frame (0x1c, then 0x1d, right) and a needle
  (0x17) hung on it. Each frame the needle's height eases toward −(score / 100) held within ±100 by one step of
  FUN_140165bd0 (gain 0.4, spring 1.2, damping 0.5, rest 0.1), its whole part placed by FUN_14016b2a0. A rise plays
  0x1a and a fall 0x18, both going back to 0x17. From 6000 up a mark (0x19) is hung on the needle; under 6000 it hides.
- Song 4, `sa::MUSICAL_GAUGE4` (FUN_1402dd360, update FUN_1402dd560): a frame (0x20, then 0x21), the bar (0x1e) hung on
  it, and a top piece (0x23, then 0x24). The bar's +0x17c scale (FUN_140193370) is 1 − score / 10000, held in 0..1.

## What changed

- `cutscene::musical::score_hud` (new): the five songs' pieces and their updates, built with the musical and updated
  after its sprites each tick.

## Evidence

Private runs in `kh2-issues-out/pass-20261215/runs`, each `event --event lm:NN:90x --autoplay`:

| Run | Song | Seen |
|---|---|---|
| `s1a` | 901 | the note row with all five notes standing (counter 0) |
| `s2a` | 902 | TARGET 008/005 and EXCELLENT COMBO × 008 |
| `s3a` | 903 | the gauge with the needle near the top |
| `s4b` | 904 | Ursula's bar narrowed to about 40% at frame 900 |
| `s5a` | 905 | SCORE 013500/030000 |

- `cargo build -p main --release --locked`: PASS.
- `cargo test -p main --lib score_hud` (digits and blanks): PASS. rustfmt on the touched files: PASS.

## Uncertainty

- [I] The +0x17c scale is taken as the X scale (the player's three scales are whole, X, Y as in the animations). Run
  `s4a`, with it as Y, drew a thin full-width line; X gives a bar that narrows.
- [I] The HUD is built at the event's start, not on the frame the head program ends.
- No comparison with footage of the game was made.

## Verdict

PASS at build and unattended-run level for all five songs; a comparison with the game NOT RUN.

## Next

#192: the rings' countdown on each prompt, the swim dash and the dolphin.
