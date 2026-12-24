# T1235: Hollow Bastion's missions play through; the HB22 switches need the door a player uses

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1235 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1234 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 54217901 |

## Problem

Three Hollow Bastion missions were on the skipped list (T1211, T1213):
HB17_MS405 (the 1000 Heartless), HB24_CONFINE and HB24_CONFINE_2, and
HB22_FM_SWITCH (step 498, event 712).

HB17 and HB24 needed no code. The combat tour with a longer end and a
later defeat aid clears them (see Evidence). In HB24_CONFINE_2, defeating
early loses the DEAD_ALL: the script spawns groups 2 and 4, waits 80
ticks, and only then resets its state to 0. That is a tour artifact.

HB22_FM_SWITCH ("ms_gimmick") clears on 130 and fails on signal 8. In a
run of step 498 only F_HB050/F_HB060 and the examine point stood in
the room. There were no switches.

From hb22's spawn sets:

- **The switches.** The three F_HB080 switches of the mission (set m_50,
  a2 = 1) are spawn type 1 with argument 2: they stand only when Sora
  comes in by entrance 2. Set m_53 holds the same switches without the
  mission (a2 = 0). The story walk's hop takes entrance 0, so the
  switches never stood.
- **A switch.** At init it sets its HP floor to 1 (1:231). While off or
  on it heals 1 HP every 6 ticks (1:155, timer sp*+108). At its floor it
  turns on ('on_loop', [+24] = 1). At its maximum while on it turns off.
- **All three on.** 'on_loop' is shouted to every switch. Its handler
  counts the lit switches (sp*+112), and 'off_loop' lowers the count.
  When the count reaches 3 and the shouter is the switch itself, that
  switch plays 'game_success'. With a2 set, 'game_success' raises 130.
  After 480 ticks it puts the HP back to its maximum.

With the tour Sora's level the hits cost about 1 HP each. That is less
than the healing, so no switch reached its floor.

## Change

Two tour aids, both unattended-run only:

- `KH2RW_STORY_ENTRANCE=<n>` (`debug_menu/field.rs` `story_jump`): the
  story step's place by that entrance instead of the hop's.
- `KH2RW_TOUR_DAMAGE=<percent>` (`story_events.rs`, read with
  `KH2RW_STORY_STEP`): the debug menu's player damage rate, for a tour
  Sora far below the story's level.

## Steps

1. Read hb22's sets and disassembled F_HB080 (act table: on_loop 3428
   with shout handler 3431, off_loop 3502/3505, all_off 3524/3527,
   game_success 3547/3697). Read the regeneration at 293..418.
2. Ran step 498 under the combat tour, area mode:

       KH2RW_TOUR_DAMAGE=1500 KH2RW_STORY_ENTRANCE=2 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=3000 KH2RW_TOUR_KEEP=70 KH2RW_TOUR_KEEP_CYCLE=F_HB080:200 KH2RW_TOUR_PRIZES=1 KH2RW_TOUR_TAP_ATTACK=8 ... --enemy-combat-tour, step 498, 3000 frames

## Evidence

Private run logs, outside the checkout: `kh2-story-flags-out/runs/`.

- h474d (HB17_MS405): 1000 kills, COUNTMAX at 3722, the bonus and story
  flag `hb17_ms405`.
- h495b (HB24_CONFINE, CONFINE_2, with `KH2RW_TOUR_DEFEAT=600:300`): clears
  at 600 and 900, flags FM_TSUURO1_CLEAR and FM_TSUURO2_CLEAR.
- h498a: entrance 0. No F_HB080 stands, only mission_start.
- h498b: entrance 2. Three F_HB080 stand.
- h498c/h498d (normal damage, Sora kept by each switch in turn): the hits
  take the HP from 98 to about 87, and the healing brings it back.
  No switch lights.
- h498e (1500 %):
  - The switches light at 344, 452 and 629.
  - 'game_success' at 630, 130 (CLEAR_GIMMICK) at 660, mission end
    code 7.
  - Story flag FM_712_END (4265) and the jump to hb22 entrance 50.
  - 'all_off' at 1140.

## Checks

- `cargo clippy -p main --all-targets --locked -- -D warnings` in a clean
  worktree of 54217901 plus this change: PASS.
- `rustfmt --check` on the changed files: PASS.
- `cargo test`: NOT RUN (no test covers the tour aids).

## Uncertainty

- The damage rate stands in for a Sora at the story's level. How hard a
  real player's hits strike these switches (and whether a player needs
  magic) was not measured.
- Which door a real player takes into hb22 for event 712 was inferred
  from the spawn sets, not traced in the story walk. The walk still
  arrives by entrance 0.
- HB24_CONFINE_3 starts after CONFINE_2 and did not clear in h495b (one
  defeat at 1200). It was not on the skipped list and was not looked
  into.

## Verdict

PASS for the test runs with aids. P11 is not advanced.

## Next

Agrabah's skipped missions (AL09_GIMMICK, AL13_TRAP, AL13_TRAP_FREE).
