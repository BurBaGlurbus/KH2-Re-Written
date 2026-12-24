# T1185 — Party members start each area at the entrance's friend places, next to Sora

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator ("party members spawn far away from
Sora when he enters a room, and sometimes vanish from the party entirely"). Gate: development of the test room's party
(no gate moves). Prerequisites: T201 (the party controller), T702 (the field's party change), the area loader
(`area::loading`). Build identity: local `main` at `08c6a9de` plus this change, Rust 1.99.0 Windows MSVC (other
threads' uncommitted edits, T1072, T1183 and T1184, were in the working tree; this commit carries only this task's
lines). Source: the selected Steam KH2FM build, validated at the run; the install was only read.

## What was wrong

An area change (`room_area::area_transition`) made Sora a new object at the entrance's PLAYER place but left each
member's `Follower` as it was: the old area's coordinates, now somewhere else in the new area, often far off or over no
floor. `party_room::room_loaded` reset only the members' stance and motion. The warp (`party_warp`) brings a member
back only when it is unseen and free, and never while a battle area blocks it, so in a battle area a member could stay
out of reach for the whole visit, which reads as having left the party. At game start every member stood inside Sora.

The entrance's spawn group holds the members' own places, objentry FRIEND_1 (0x237) and FRIEND_2 (0x238), beside
PLAYER (0x236); `area` named the constants but nothing read them.

## Change

- `party_room/entry.rs` (new): `friend_places` reads FRIEND_1 and FRIEND_2 from the entrance's spawns, converted as the
  leader's place is (scene `(x, -y, -z)`, yaw `π - yaw`). `place_at_entrance` puts the k-th member in the field at
  FRIEND_(k+1); a member with no place (an entrance without the entry, a third member a code mod keeps, a place more
  than 1000 units from Sora as a test run's own spawn gives) stands at `forms::return_spot` round Sora; an away member
  stands by Sora for when it comes back. It logs `party_entrance` (each member's place and where it came from).
- `player::party_members::Follower::enter_area`: the new place and yaw, standing, with the old area's attack,
  reaction, slide, airborne state, hop, wait, fall and ground displacement cleared (the object is made anew). A KO
  stays. The member's ridden object is cleared too.
- `room_area::area_transition`: after `follow_party_table` (so a member the world's row brings back is placed too).
- `room_launch`: once at the first area, after a loaded save is applied.
- `MemberRt.stored` is not touched: a Drive form, summon, party limit or Mickey still holds its members and returns
  them as before.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` on the changed files | PASS |
| `cargo check -p main --lib --locked` | PASS |
| `cargo clippy -p main -p player --lib --locked -- -D warnings` | PASS |
| Unit tests | NOT RUN (no test covers the area change; standing rule: no full suite) |
| Release build (`cargo build -p main --bin KH2RW --release --locked`) | PASS |
| `t1185/run2`: `area-hb04-n.json` (Donald and Goofy loaded), `--soak --soak-ticks 1500 --soak-rooms 4:5,4:8,4:4 --soak-rooms-every 400` | PASS. `party_entrance` at the start and after each of the three area changes (ticks 0, 474, 874, 1274): both members `friend_point`, 141 units from Sora across the floor, within 35 up or down; no `party_warp` in the run |
| A person walking through doors, a battle area, a Drive form across a door | NOT RUN |

## Uncertain

- [I] The member-to-place order (the k-th member in the field takes FRIEND_(k+1)) follows the objentry names; the
  exe's object factory for 0x237/0x238 was not decompiled for this task.
- [I] The 1000-unit reach that rejects a place far from Sora is a rewrite guard, not an exe value.
- No run before the change through the same path; the old behaviour is read from the code.

## Verdict

PASS at build, lint and unattended-run level; play by a person NOT RUN. Next: burba walks through a few doors
(a battle area among them) and checks Donald and Goofy arrive beside Sora.
