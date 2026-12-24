# T1103 — Mulan's limit in a room (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: party limits (P15 work) in the test room only; no gameplay gate moves. Prerequisites: T721 (guest limits and
their tour), T1102. Build identity: local `main` at `d8d019f6` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted made-cutscene and
player edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM
build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191d\`: FUN_1403c64a0, FUN_1403c65e0). Throwaway listings, not committed
(`%USERPROFILE%\kh2-issues-out\pass-20261202\`):
- `memt_tmp.rs`: the member table's Land of Dragons rows;
- `limkeys_tmp.rs`: each limit file's motion keys and bone counts;
- `mulbones_tmp.rs`, `muldis_tmp.rs`: Mulan's motion sets and her limit program, listed with word addresses.

The runs: `runs\mul1` .. `mul6` with their captures. The room config `.local\test-room\limits-area-mu.json` is
`limits-area-eh.json` moved to mu area 0, with story flag 0x2018.

## Getting Mulan into a room

The member table gives the Land of Dragons' guest slot object 100 (Ping, `P_MU010`, character 15, no limit). Its row
under story flag 0x2018 gives object 99 (Mulan, `P_MU000`, character 6). The new room config sets that flag; the
sandbox sets none. With it, the guest limit tour changes Mulan in for Donald and starts Red Rocket (139) from
`mulan.bar`.

## What was wrong

**Her motions were all dropped.** The room logged "limit motion … left out: evaluation skeleton/frame mismatch" for
every one. Mulan stood still through the limit and offered nothing, so the reaction command 141 never came.

FUN_1403c64a0 plays the body's motion under `"%03d0"` of the objentry +7 byte. For each of the object's two weapon
slots (+0xd60, +0xd68) it raises the last digit by one more. FUN_1403c65e0 leaves a slot whose name the file lacks
without a motion.

Mulan's file holds:
- `0060`, 205 bones, her body;
- `0062`, 133 bones, the second slot's.

The rewrite gave her three-bone sword (`W_MU000`) the first of `0061` and `0062` it found, so `0062`. The sword could
not be sampled with it, and the error dropped the whole motion. T721 had read `0062` as the sword's (slot 1). The bone
counts say otherwise, and of all twelve limit files only Mulan's has a `…2` key.

**Then a script fault.** Once she played, the program faulted once at 3993 (`obj_fly`, 1:58). It passes Sora's move
request (his engine object +0x10) as the vector. The VM's loads could read object fields, but the traps' vector reads
could not.

## Changes

- `party_limit::member_anb`: a member's weapon takes only its slot 0 key (`…1`). Mulan's `0062` belongs to her second
  slot's object, which the room does not carry, so it is not played.
- `enemy::world::Ctx::object_word`: the player and object handle words that the VM's loads read (`Machine::peek`) are
  now one method. `Ctx::read_u32` falls back to it, so a trap reads an engine object's field as a load would.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p enemy -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| mu00 with Mulan (`limits-area-mu.json`, `KH2RW_GUEST_LIMIT_TOUR=1`, `KH2RW_TOUR_SORA_HP=999`), before (`mul2`) | Mulan stood still and 141 was never offered. The gauge ran out and the limit ended at 1495 |
| After the key fix (`mul3`, `mul4`) | Mulan plays 16637-16640 with Sora. 141 is offered at 1189 and taken five times (1200-1344), and the finisher 142 at 1380. One fault: `(3993, Memory(PLAYER_HANDLE + 0x10))` |
| After the read fix (`mul5`, `mul6`) | PASS. The same commands are taken, with 0 faults. The gauge holds through Sora's limit motions and runs after them. The limit ends at 1806 with 0 faults and 0 missing traps |
| Tron's limit in tr00 after the read change (`limits-area-tr.json`, `tron6`) | PASS: as in T1085's `tron5`. The eight units are made, and the limit ends at 1396 with 0 faults and 0 missing traps |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Mulan's second weapon slot (the `0062` motions, 133 bones) is not identified. Mushu is likely, since her field
  attacks call him, but nothing here confirms it, and that object is not made or drawn.
- Her sword is not drawn during the limit: a slot with no motion in the set shows no weapon (the room's existing rule,
  FUN_1403efa60). Whether the game keeps it in her hand was not watched.
- The read change reaches every trap that reads through `Ctx::read_u32`. A read that used to fault now answers from the
  engine object.
- Only the opening run's path was taken (141 five times, then 142).

## Verdict

PASS for the change: Mulan's limit plays in a room with Mulan and ends cleanly.

## Next task

#191's other items: Tron's `SeqFocus` and effect sequence, FUN_1403b9ac0 and the camera-radius push, op 0x31's end and
op 0x46's mode byte; Mulan's second-slot object.
