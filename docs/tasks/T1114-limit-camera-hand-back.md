# T1114 — The field camera comes back from a limit's last view (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: development of the party limits in the test room; no gate moves. Prerequisites: T721 (limit cameras), T1106
(Sora moved off the walls). Build identity: local `main` at `3fd16a02` plus this change, Rust 1.99.0 Windows MSVC, a
`perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g191a\` .. `g191i\`: FUN_1402cc0b0, FUN_140177f20, FUN_1402d26f0, FUN_1402c87f0,
FUN_1402cc180, FUN_140166100, FUN_140164d00, the camera getters FUN_14019ce40 .. FUN_14019d000, and the references to
DAT_140b64fa0 / fa2 / fa3 / fa8 and DAT_140abe708 .. 710); the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\
mul7` (before, from T1106), `mulH1` (Mulan in reserve, no limit) and `mulH2` with its captures.

## What T721 left

"Op 0x31's end (the field camera coming back from the event's last view) and 0x46's mode byte: the field camera
takes over at once."

## What the game does

- **Op 0x31, mode 0** (`SeqObjCamera`, FUN_1402d26f0): while the event plays (state 3), it waits for its frame
  (FUN_1402c87f0), then sets DAT_140b64fa0, unless DAT_140728440 is set. 16 of the 28 installed limit events have
  one (corrected in T1115 from a census of the events; T721 had said all of them). Mulan's "00" has one at frame 94,
  "10" has none.
- **Op 0x13** (the event's camera) sets DAT_140b64fa8 as the event loads (FUN_1402cc180).
- **The event's end** (FUN_1402cc0b0): when DAT_140b64fa8 is set, it calls FUN_140177f20(DAT_140b64fa0 != 0). With 1,
  that function keeps the event camera's last view: its eye (+0x48) and look point (+0x58) and two more words (+0x44,
  +0x78). It then sets DAT_140abe710.
- **The field camera's update** (FUN_140166100), after its mode has set its goals: when DAT_140abe710 is set, it makes
  the kept view its current eye, look point and two words (+0x28, +0x2c), then clears the flag. Its ease
  (FUN_140165700) then moves on from there toward its goals. FUN_140164d00 does the same for another camera.
- Without op 0x31, the field camera stays where it was and takes over at once.

## Changes

- `boss::Overlay` keeps op 0x31 mode 0's frame and the last view it showed. `Overlay::hand_over` gives that view
  when the event has passed the op's frame.
- `current_event::limit_camera_tick`: on the tick the limit's event ends, `limit_camera` holds that view, with no
  event left.
- `room_simulate::camera_tick`: before the follow camera's update, such a view becomes its current eye and look
  point, and it eases on from there. Logged as `limit_camera_hand_over`.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Before: Mulan's limit in mu00 (`mul7`, T1106) | The event ends at 1188. The follow camera's eye is (−1250, −202, 31) at 1140, 1200 and 1260: it is where it was before the limit |
| After: `limits-area-mu.json`, `KH2RW_GUEST_LIMIT_TOUR=1 KH2RW_TOUR_SORA_HP=999`, captures at 1185, 1189, 1200, 1230 (`mulH2`) | PASS. Camera "00" ends at 1188, and `limit_camera_hand_over` gives its last eye and look point the same tick. At 1189 the view is still at the event's close shot of Mulan. At 1200 it has moved behind Sora, close and still turning, with eye (−1284, −200, −30). By 1230 it is further round behind him |
| The same with `--sandbox` (`mulH1`) | NOT RUN in effect: Mulan is in reserve there, so no limit was offered |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The two other kept words (+0x44 and +0x78 of the event camera, the field camera's +0x28 / +0x2c) are not handed
  over. They are probably the roll and the field of view; not confirmed.
- Whether the kept eye is the event camera's eye before or after its collision (op 0x46) was not read. The rewrite
  hands over the eye before collision, and the follow camera's own collision clips it.
- DAT_140728440 is taken as clear.
- Op 0x46's mode byte (DAT_140b64fa3, read by FUN_1402d37b0) is still not used: both modes collide alike.

## Verdict

PASS for the change: when a limit's camera event ends, the field camera starts from its last view and eases back.

## Next task

#191: op 0x46's mode byte (FUN_1402d37b0), Mulan's second weapon slot object, and the room's test enemy push.
