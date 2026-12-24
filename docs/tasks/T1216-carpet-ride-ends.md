# T1216 — The Jafar fight's carpet ride ends in the next place (#194)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1216
- Gate: Agrabah's carpet ride; no gate moves
- Owner: Claude for burba, 2026-12-10 (issues pass: "keep working on github issues until they are all closed")
- Prerequisites: T1171, T1176, T1213
- Build/source identity: local `main` at `b5ec729a`, the release `KH2RW.exe` built 2026-12-09 (it holds T1171,
  T1176 and T1213); the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): `%USERPROFILE%\kh2-issues-out\pass-20261210\runs\al5e*`, `al5f*`
  (`room.sh`, the ignored config `.local\test-room\carpet-al05-go.json`, which is `carpet-al05.json` with
  `stay: false`)

## What was left

T1176's next step: a run through the end of AL05_MS203 (the Jafar fight, al05 program 62) into the next place, to
see the ride end. T1171 had traced that the game has no get-off command: the next place's enter makes the player from
that place's own `memt` row again.

## Steps

1. `al5e`: al05 program 62, `KH2RW_STORY_EVENTS=1`, `KH2RW_TOUR_DEFEAT=650:30`, 1800 frames, no chain.
2. `al5f`: the same with `KH2RW_CHAIN=1`, so the unattended run hands over to the story event and on to the next
   room (`KH2RW_CHAIN_ARGS_EVENT` / `KH2RW_CHAIN_ARGS_ROOM` give each part its own capture folder and log).

No code changed.

## Checks

| Check | Result |
|---|---|
| `al5e`: the fight on the carpet, then its end | PASS. `area_player_body` 1279 at tick 30, the ride starts at 31; the defeat aid kills Jafar (serial 12) at 650; `mission_end` code 16 "Defeat Jafar" at 651; `mission_clear` at 838; story signal 0x10 (209_END_L) at 839 with its jump to al00 entrance 0. Without the chain switch the unattended room stays (`started: false`), as built |
| `al5e`: blows while riding after the fight | PASS. `carpet_blow` at 1501 and 1701, `Landed` back on the ride at 1530 and 1730 (T1092's rule) |
| `al5f`: hand-over to event 209 and on to al00 | PASS. `story_event` al:5:209 `started: true` at 839; the event plays (10 actors, captures `event-00..09`, Sora riding the carpet past the palace in `event-05`); the next room is al00 entrance 0 |
| `al5f`: the ride has ended in al00 | PASS. The al00 room's first `state`: action `Idle`, Sora on the ground at (864.6, 0, 2564.6), the party placed at the entrance's friend points; no `area_player_body` and no `carpet_*` record in that room. al00 then hands over at tick 32 to its arrival event 210 (`then_map`), so the room took no captures |
| Compared with the installed game | NOT RUN |

## Uncertainty

- The kill comes from the tour aid, not from hits Sora landed. The death path is the game's own (T1213).
- al00 hands over to event 210 after 32 ticks, so Sora was not seen in al00 on screen. The log shows him on foot.
- The render log has bevy `slab_allocator` "use-after-free" errors at the first room's hand-over. They are logged by
  the renderer when a part's meshes are freed and did not stop the chain. They were not looked into here.

## Verdict

PASS at run level: the ride starts with the fight's set and ends at the next place's enter, as T1171 traced. #194's
last item is done.

## Next

None for #194.
