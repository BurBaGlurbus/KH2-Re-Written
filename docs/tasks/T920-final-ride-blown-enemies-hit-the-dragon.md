# T920 — Final ride: blown gauge enemies strike the dragon with Sora's attack (#171)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T920 |
| **Gate** | G-MINIGAME, no gate advanced |
| **Owner** | Claude (thread for #171 / #169, 2026-11-26) |
| **Prerequisites** | T884, T886 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `ride-phase2` off local main `919db751` |

## Findings (plain Ghidra 12.1.4, headless, read-only project; the enemy scripts' listings)

- **EH_G_EX290** (the gauge enemy of points 98/99/103):
  - OBJ_INIT turns pattern 9 on (`obj_pattern_enable(9)`), so its HP never goes below its floor (`Object::kill_veto`, FUN_1403d35f0). No hit can kill it.
  - OBJ_DAMAGE runs the reaction, then on the first hit starts the act `blow_to_boss`.
  - `blow_to_boss` plays motion 181 and flies the enemy at one of four points the dragon writes to the shared block 49 (`teamwork_alloc(49, 80)`). It speeds up by ×1.2 a tick to 4000, and leaves (`obj_leave`) within 1000 of the point or after 1200 frame-time.
  - OBJ_ATTACK: when its attack 1626 reaches its boss reference (`obj_search_by_entry(2189)`), it prints `290_dead` and dies (`obj_dead`).
- **EH_G_EX250_FLY** does the same with motion 152 and attack 1627 (`250_dead`); EH_G_EX320 (points 101/103) carries 1633.
- **ATKP rows** (00battle.bin): 1626 power 150, 1627 power 300, 1633 likewise "can kill" (flag 0x20); all three are **team 1**.
- **FUN_1403cf830** (`YS::ATTACK`'s constructor): an ATKP row whose team byte (+8) is not 0 sets the attack's team from the row, and team 1 makes Sora (DAT_142a105d0) the attack's owner (+0x10). The mask +0x39 = !(1 << team | 1) then leaves teams 0 and 1 out. So the blown enemy's window is Sora's attack: it strikes enemies (the dragon) with his numbers and never him.
- **FUN_1403dafe0 / FUN_1403d25d0**: a range-10 window runs every tick it is open. The object's attack set (+0xc10, eight slots) keeps the attack whose group (+0xc8) and owner match while its ATKP (+0x18) is the same. One attack (one hit id) lives while the window stays open, a restarted motion included.
- So the second phase never stalled on the Laser's floor alone. The rewrite tested enemy windows only against Sora, so a blown enemy never reached the dragon, never died, and its point's next wave (which waits for the wave's weight to drop) never came.

## Changes

- `enemy_battle_hits`:
  - `enemy_window_volumes`: each battle actor's open motion windows whose ATKP row is of team 1 join the volumes that strike the actors, with Sora's numbers. They do not strike their own carrier. They are keyed by actor, collision group and ATKP, so one hit id lives while the window is open.
  - On contact, the carrier's OBJ_ATTACK runs (`carried_attack_reached` in the log).
  - Such windows no longer test Sora.
- [I] The struck actor is no object of the carrier's script world, so Sora's object stands in as the victim. The carrier's boss search runs in its own world and binds nothing, so its compare passes for any victim: a blown enemy that strikes another enemy also dies.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| `t920-a` (6000 ticks, level 50, first key by brain serial) | Blown enemies hit the dragon: 1626 for 44 on the tail, 1627 for 87 on the right cannon; phase 2 at 1594 (2629 before). Two blown enemies then struck each other every tick (each hit restarted the other's motion 152) |
| `t920-b` (12000 ticks, key by group and ATKP) | The ping-pong is gone. Tail broken at ~538, right cannon at 2814, both unforced. Third phase opened at 4081, then stalled (see T921) |
| Unit tests | NOT RUN (the project keeps its two tests; none covers this) |

Runs: `%USERPROFILE%\kh2-issues-out\ride-920\` (`run-dbg.sh`, private). Settings: `minigame-eh22.json`, `--boss-fight --autoplay`, `KH2RW_AREA_ENEMIES=1 KH2RW_RIDE_TOUR=1 KH2RW_TOUR_SORA_LEVEL=50`, no forced breaks.

## Uncertainty

- [I] The struck actor stands in as Sora's object in the carrier's OBJ_ATTACK (above).
- [U] Whether the carried attack's hit also feeds Sora's Drive and combo as his own hits do. They do here, as the owner is Sora.
- Runs vary from one to the next (the scripts' random picks), so a phase can take a different time.

## Verdict

PASS for the slice. #171 stays open until a run reaches the win.

## Next

T921 (the area's list of actors), T922 (the dragon's bone points).
