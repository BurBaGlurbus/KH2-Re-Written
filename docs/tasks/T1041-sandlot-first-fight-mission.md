# T1041 — The Sandlot's first fight mission ends: trigger threads kept, Sora's damage record, 1:284 (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1041 |
| **Gate** | story progression (#189); no gate advanced |
| **Owner** | Claude (story chain thread, 2026-11-27) |
| **Prerequisites** | T1040 |
| **Build/source identity** | Steam KH2FM build 15194255, source manifest 02; rewrite branch `wt/story-chain` after T1040 |

## What the original does

Plain headless Ghidra 12.1.4 on a read-only project copy; private outputs `story-chain-20261127\out\th1..th3`, `tp1..tp3`, `ex1`.

- TT04_MS107 (tt04 program 77, the fight with N_EX570_BTL, objentry 1656) opens tutorial 0x3ef7, finds the fighter by entry (1:114), counts the player's hits in its OBJ_DAMAGE (trigger 6: the damage record's +0x10 attacker through `obj_is_player`, 1:309, then count 0), and on signal 0x7b (123) starts a thread (0:9) that waits 12 frames, shows pause tutorial 0x3ef9 (1:284) and exits (4:22, signal 15: entry 15, event 111, programs 78).
- A trigger runs on a throw-away thread (`FUN_1403e1840`), but `FUN_1403e1c80` makes the object's own thread the running thread (`DAT_142a25048`), so `trap_thread_start` (`FUN_14041da20` → `FUN_1403e1e30`) links the new thread as a child of the object's thread, and the trigger's kills (`FUN_1403e1f00`) act on that thread too. The throw-away thread is freed after its run (`FUN_1403e1410`).
- 1:284 is `FUN_140431680`: a YS::TUTORIAL_PAUSE over the message (trap table 1 at 0x140755370, entry 284).

## What changed

- `enemy::world::run_trigger` (used by `Object::fire`): a trigger's thread borrows the object's main thread's children for its run and gives them back with any it started; it runs only itself, not those children. Before, a thread a trigger started ran once inside the trigger and was dropped.
- `ScriptHost::peek`: Sora's damage record answers +0x14 (Sora) and +0x10 (no attacker object [I]) instead of faulting.
- 1:284 is translated as a recorded service (the pause screen is not drawn).

## Checks

`room … story-tt04-77.json` (the `struggle-tt04-hayner.json` sources, tt04 programs 77, flags 0x816..0x821 and 0x8db), `KH2RW_STORY_EVENTS=1 KH2RW_AREA_ENEMIES=1 KH2RW_TOUR_SIGNAL=600:123:0`, `--autoplay`, 800 frames; and T1040's tt07 95 run again. Outputs `%USERPROFILE%\kh2-story-out\r10`, `r11`.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`, release build | PASS |
| tt04 77: N_EX570_BTL placed (with area enemies on) and found by the mission | PASS (no fault at word 216) |
| tt04 77: OBJ_DAMAGE on Sora's hits runs without a fault | PASS (0 `mission_fault`; before: a fault every tick from tick 141) |
| tt04 77: signal 123 starts the waiting thread; 12 frames later Exit(-1), entry 15: flag 0x822, event 111, jump to programs 78 | PASS (ticks 600 → 613 → 615) |
| tt07 95 (T1040's run) still reaches event 104 | PASS |
| Who raises 123 in the fight (N_EX570_BTL's own script) | NOT RUN |
| The fight played by hand; the pause tutorial drawn | NOT RUN / not built |
| Other scripts whose triggers start threads (every enemy) | NOT RUN: the change applies to every object script; behaviour now follows the exe but no enemy room was toured |
| Unit tests | NOT RUN (the suite is kept small on purpose) |

## Uncertainty

- The attacker word of Sora's damage record is 0, not the object that struck: right for `obj_is_player`, wrong for a script that reads more of the attacker.
- In the exe a trigger's new thread first runs when the object's thread is next ticked; the rewrite ticks the main thread after the signals in the same frame, which is taken to match.
- The room needs `KH2RW_AREA_ENEMIES=1` for the fighter; story mode does not turn area enemies on by itself.

## Verdict

PASS for the slice: TT04_MS107 runs from start to event 111 when its end signal comes.

## Next

The fighter's own end signal, area enemies on in story mode, TT04_MS108 (signal 7 → event 112), TT14_MS109/110 (the first Dusks), and a New Game run through Day 1 with real input.
