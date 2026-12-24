# T846 — An enemy dropped onto Groundshaker's mesh: the second actor is a still prop (#155)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T846 |
| **Gate** | G-ENEMY, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 21) |
| **Prerequisites** | T822 (`KH2RW_TOUR_RIDE_BODY`), T821 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at local main 9402acfd (no code change) |

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\lk15-enemy` and `lk15-enemy.jsonl`. The command:

`KH2RW_ENEMY_BOSSES=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_END=2400 KH2RW_TOUR_RIDE_BODY=1800,1,a2 KH2RW.exe room <Steam> <manifest> issues-i37-lk15.json --enemy-combat-tour <dir> --log <file>`

## Findings

- At tick 1,800 the tour put actor 2 60 units above the largest floor polygon of Groundshaker's (actor 1) mesh, at height 3,462 over his back (floor 3,402).
- For the 150 probed ticks, actor 2 stayed exactly there: not falling, `riding` empty.
- Over the whole run actor 2 only switched pose once (tick 41) and was pushed by the party member (body push 529..667). It never acted.
- So the only other actor in that fight is a still prop, not an enemy that moves. Riding needs a room with an ordinary enemy and a moving mesh at once. None was found among the configured test rooms.

## Checks

| Check | Result |
| --- | --- |
| An enemy riding a moving mesh in a run | NOT RUN (no suitable actor in lk15) |

## Verdict

NOT RUN; #155 stays open.

## Next

#155: a room with an ordinary enemy near a moving mesh (a ship deck or a lift), or a tour that spawns an ordinary enemy into lk15.
