# T1495: A display that goes away no longer closes the game (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1495 |
| **Gate** | P11 story progression (#221, bugs seen in long runs); the fault is in every part of the game, not only in story runs |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T433 (one window host) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus this change (test build `binX`); Bevy 0.19.1 |

## Question

Long story runs ended with "Monitor removed" then "Closing window" in the log when the displays
switched off. Why does the window close, does a normal player hit it, and how is it stopped?

## Finding

Bevy 0.19.1 links the window to the monitor it is on: the window gets `OnMonitor`, and the monitor's
entity holds the windows on it as a relationship target that is spawned and despawned together with
it (`linked_spawn`). When Windows reports the monitor gone (the display sleeps, is switched off or
is unplugged, or the desktop is rearranged), `bevy_winit` despawns the monitor's entity, and the
window on it is despawned with it. The game then has no window: the part's finish system sees a
close, or the process is left with nothing to draw to.

A normal player hits this whenever the display the game is on goes away while the game runs.

## Change

`source/main/src/host.rs`: an observer takes `OnMonitor` off the window as soon as it is put on, so
no monitor holds the window. Nothing in the game reads that link.

Two test aids, off unless set:

- `KH2RW_TEST_DROP_MONITOR=<seconds>`: every monitor's entity is despawned once after that long, as
  `bevy_winit` does for a removed display.
- `KH2RW_TEST_MONITOR_LINK=1`: the engine's link is kept (the fault as it was).

## Steps and evidence

Two unattended runs of one room (`--frames 1500 --autoplay`), each with
`KH2RW_TEST_DROP_MONITOR=8`. Logs are private, outside the checkout (runs `mon-link`, `mon-nolink`).

| Run | Result |
| --- | --- |
| Link kept (`KH2RW_TEST_MONITOR_LINK=1`) | "Closing window" after the monitors were dropped; the room's log stops at tick 405; the process hung until its time limit |
| The fix | ran to tick 1500, exit event with `window_closed: false` |

An older chain run's output shows the same pair of lines ("Monitor removed", "Closing window") from
a real display switch-off.

## Checks

| Check | Verdict |
| --- | --- |
| Monitor entities dropped, link kept: the window closes (fault reproduced) | PASS |
| Monitor entities dropped, with the fix: the game runs on | PASS |
| A real display switched off or unplugged during a run with the fix | NOT RUN |
| `rustfmt --check` on `host.rs` | PASS |
| `cargo clippy` | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers the window) |

## Uncertainty

- The test drops the monitor entities as the engine does; a real display loss was not staged with
  the fix in. The swapchain's own handling of a lost display (T433's minimized swapchain) is a
  separate path and was not exercised here.
- The window keeps no record of its monitor now. Nothing in the game reads it; a later engine
  version may.

## Verdict

PASS at the level of the two unattended runs.

## Next

T1496 (the chain test's real Save and title Load).
