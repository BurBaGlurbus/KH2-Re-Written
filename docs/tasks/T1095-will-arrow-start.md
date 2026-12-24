# T1095 — Lingering Will's arrow starts at his bow, hits, and opens his deck (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: combat (P19 work) in the test room only; no gameplay gate moves. Prerequisites: T1063 (Lingering Will's deck
traced to his arrow), T1060 (script effects on the tracked path). Build identity: local `main` at `de4b04d0` plus
this change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted made-cutscene edits were in the working tree; this change touches none of their files). Source:
the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): T1063's script listing `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\B_EX420.lst`
(TR16, L656, L3122, L2321, L687, L705, L723, L757) and its runs `dc07B`, `dc07D`..`dc07H` (the arrows at the origin
before this change); the run `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\will1` (log, captures,
`will1-sheet.png`).

## What the game does

- Motion effect 7 of his bow motions (slot 231) fires his trigger 16 with his object, the id and the effect's handle.
  For id 7 the trigger:
  - aims his facing at most 10° toward his target, from his bone 188;
  - starts a side thread (`magic_start_thread`) whose work holds the effect's handle and that direction.
- The thread's first step reads the effect's position (`effect_pos`) as the arrow's start. It then starts effect 8
  and attack 1953 (hit callback 1245), and moves the arrow from there each tick.
- The executable places an element as it starts it, so that first read is already the bow's flash.

## Cause

- In the rewrite the motion's frame effects fire the trigger before the host has taken the effect. The side thread
  steps the same tick, so `effect_pos` found no handle and answered the origin.
- Effects a motion started were also never given a start position for the ticks before the room's effect update
  tracks them (script-started effects were).

## Changes

- `enemy::env::Env::motion_effect_start`: where an element of the object's own effects starts when its motion
  starts it bound.
- `effect_pos` (0:53): when the host does not know the handle, an element a motion started this tick (still in the
  world's events) answers where it starts.
- The script brain's host:
  - keeps its object's PAX (`BrainFx::pax`);
  - answers `motion_effect_start` from the element's bone matrix (the origin for 0x4000) on its translation, as
    `spell_fx` places it, on the pose the object was last drawn in;
  - records that start for a motion's effect until the room tracks it.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main -p enemy --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Lingering Will in dc07 (`area-tt05-01.json` with dc07 programs 0 / 73, `KH2RW_AREA_ENEMIES=1 KH2RW_ENEMY_BOSSES=1 KH2RW_TOUR_RC_MASH=1`, `KH2RW_TOUR_ACT_SWEEP=150 KH2RW_TOUR_ACTS=atk_bow_single,atk_bow_fire`, `--enemy-combat-tour`, 1100 ticks), `will1` | PASS. The arrows of the bow acts hit Sora (attack 1953 at 414, 568, 718). The hits capture him into slot 252 (415, 719). His deck then offers its rows (command 103 from 421, 722 from 521, 723 at 581), and the mashed reaction commands 722 and 723 are taken. The capture at 800 shows Sora held by Will with the deck menu up. In T1063's runs the arrows started at the origin and never hit |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The start is computed on the pose of the object's last draw (one tick old), as the script's own bone reads are.
  The body-centre bone codes (0x4001, 0x4009) take the origin here.
- The deck's rows in the capture at 800 read "-": command 103's own name (message 0x81df). The rows turn to
  722 "Fall" and 723 "Escape" later in the capture (`reaction_inventory`).
- Whether the follow-up after commands 722 / 723 plays as in the game was not compared.

## Verdict

PASS at run level: Lingering Will's arrow starts at his bow, hits Sora and opens his deck.

## Next task

The rest of #190: Merge (B_EX400), B_EX420's deck motions, Xigbar's 491 / 598, Samurai's
Duel Stance, Zexion's book, Xemnas in eh19, final Xemnas, ranges 14 / 40, camera 3.
