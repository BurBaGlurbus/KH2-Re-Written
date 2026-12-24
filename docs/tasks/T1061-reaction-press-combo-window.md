# T1061 — Sora takes an enemy's reaction command in a combo's window

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-27, requested by burba ("all enemy reaction commands"). Gate: combat (P19
work); no gameplay gate moves. Prerequisites: T211 (reaction command manager), T436 (Sora's side
of a press), T1060. Build: branch `wt/enemy-rc` (local `main` `5a0a5b3d` + T1060 + this change) in
the worktree `../KH2FinalRewrite-rc` with its own target directory; release for the runs. Source:
the selected Steam KH2FM build 15194255, validated at each run; the install was only read. Plain
headless Ghidra on a private copy of the read-only project
(`%LOCALAPPDATA%\KH2FinalRewrite\research\enemy-rc-t1060\`, `out/d1`, `out/d2`); no Ghidra MCP.

## Finding

The roster runs (below) showed four enemies' commands offered and never taken: Sora was in a
ground combo for the whole offer, and the room refused every press because no range 0..2 was
active.

FUN_1403ba070 (decider 0 of FUN_1403b6950, Sora's side) takes a record, after its no-control,
direct-command and chain tests, when bit 30 of `+0x18c` is clear and the battle gate passes, if:

- record flag bit 8 and `+0x18c` bit 19 (motion range 14), or
- the lockout `+0xb94` has run out, and one of: no motion controller, a range 0..2
  (`+0x18c & 0x1c`), record flag bit 7 clear with `+0x18c` bit 10 (range 11 "allow combo", or
  range 35 for the motion's own id) or `+0x194` bit 5 (range 50), or record flag bit 2.

FUN_14040d810 sets those bits (case 0xb and 0x23 → 0x400, case 0xe → 0x80000, case 0x28 →
0x40000000). Every enemy command row checked (0xb911, 0xb913, 0x9913) has flag bit 7 clear, so
the combo window opens them. `rc::can_act` already had this rule, but the room only filled its
`window` (and that from the player's own command test) and left the combo, finisher and lockout
inputs at false.

## Changes

| Change | Where |
|---|---|
| Sora's actor for the press: `window` is a range 0..2 now, `bit10` the combo windows (ranges 11 / 35), `finisher` range 50, `lockout` the frame-16 lockout inside a range | `main/src/test_room/reaction_command.rs` (`sora_actor`) |

## Runs

Private run folder `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\` (`roster.sh`, `rcsum.py`,
`runs/`). Roster tours in the debug arena, 720 ticks per enemy; the `f*` and `g1` runs force the
acts the commands' groups come on in (`KH2RW_TOUR_ACT_SWEEP=170 KH2RW_TOUR_ACTS=...`, acts found
with `actmap.py` from the motion ranges 4 in `inventory3.txt`).

| Enemy | Command | Before (`n1`, `f1`..`f3`, main + T1060) | After (`g1`, `g2`) |
|---|---|---|---|
| Large Body | 37 Full Swing | offered, 23 presses refused in Attack(8) | taken at Attack(8) frame 35, capture 255 |
| Tornado Step | 310 Tornado Ride | offered, 14 refused in Attack(21) | taken at Attack(21) frame 36, capture 252 |
| Fat Bandit | 533 Full Swing | offered, 23 refused in Attack(8) | taken at Attack(8) frame 35, capture 252 |
| Magnum Loader | 309 Quick Blade | offered, 20 refused | not offered in `g1` (its charge did not come near Sora) |
| Gambler | 323 Begin Game | offered, 30 refused | not offered in `g1` |

Taken before this change already (main + T1060, forced acts): Lance Soldier 106, Silver Rock 328,
Crescendo 329, Morning Star 70, Soldier 34, Bulky Vendor 629, Neoshadow 331 (`s2`), Samurai 301
after a guarded stab (`s3`).

## Checks

- `cargo fmt --all --check`: PASS.
- `cargo clippy -p main --all-targets --locked -- -D warnings`: PASS.
- Tests: NOT RUN (the project keeps two tests; neither covers this). The runs above are the
  check.

## Uncertainty

- Nothing was compared with the installed game running.
- Ranges 14 (`+0x18c` bit 19, with record flag bit 8) and 40 (bit 30) are not kept by Sora's
  kit, so they neither open nor shut the window [U].
- The lockout is read as "the player's own command test refuses inside a range 0..2" [I]; for
  hurt, guard, item and Drive motions, whose test differs, it is taken as run out [I].
- Samurai's Duel Stance waited out Sora's guard recoil in `s3` (38 frames); with this change the
  window follows the recoil clip's own ranges, which no run has shown yet [U].

## Verdict

PASS for the slice: enemy commands offered mid-combo are taken in the combo's window, as the
executable's test allows.

Next: Magnum Loader and Gambler in a run with this change; Merge (B_EX400, needs a finisher on one
twin while the other reels); Xigbar 491/598; Lingering Will's deck.
