# T721 — Limits: their own camera cuts and sound banks, the world guests' limits

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba (through the project coordinator): "all the limits work perfectly ... all the
camera movement animations and attacks all 1:1", sounds and controls included; limit code only (a summons thread
ran beside this one). Gate: none advanced. Prerequisites: the party limits (T203), Limit Form's (T210, T218,
T296), the party change (T702), the camera events of the room (T602, the big chest's). Build identity: branch
`claude/project-thread-o802hc` from local `main` at `8763766c`. Source: the selected Steam KH2FM build, validated
by each run; the install was only read.

Evidence, private and outside the checkout (`%USERPROFILE%\kh2-limits\`): decompiles `out\d1`..`d11`, the
disassembly `out\a1.txt`, data dumps `out\dd1`..`dd4`; the listing of every `limt` row with its file's entries,
motion keys, camera events and remaster assets (`limt\list.txt`) and of each limit program (`limt\*.limi.txt`);
headless runs of the nine guests' programs (`out\probe-*.txt`); unattended room runs with captures (`runs\`).

## What the audit found

Read against the executable, the limits lacked four things:

1. **The cameras.** A limit's program starts its camera cuts with trap 2:50; the room timed them and drew
   nothing. Trinity Limit has two, every guest's limit two to five.
2. **The sounds.** Trinity Limit's file and every guest's carry a sound bank of their own (bank 400 to 409,
   the file's type-31 stub `se/limit/se4NN`; Beast's is `se/obj/se401`), and Mulan's a voice bank (type 34,
   `voice/battle/us/mushu`). None was loaded, so the 4NNxxx sounds their motions ask for were silent.
3. **The guests.** The nine world guests' limits (Auron, Beast, Mulan, Aladdin, Jack Sparrow, Simba, Jack
   Skellington, Tron, Riku) were listed in the Limit menu but never loaded: picking one was refused. Timeless
   River's own files (`*_wi.bar`, world 13) were left out too.
4. **Ten script calls** their programs use had no routine.

## What the executable does

- **Camera start** (2:50, FUN_140432f00 -> FUN_1403d8cf0(limit, name, radius, flag)): the type-22 entry `name`
  of the limit's file (a summon's limit takes its object's own, FUN_1403daea0). Sora's wished heading becomes his
  heading (FUN_1403b65c0); FUN_1403b9ac0(Sora, 500, flag) moves him off the walls until a sphere of 500 around him
  is clear, grown 100 a step; with a positive radius (500 in all but one call) every enemy inside it is pushed
  out (FUN_1403dba40 -> FUN_14040b0c0 adds the push-out to the enemy's +0xa48). The event is made of kind 0xb
  (FUN_1403abdc0), based on Sora (FUN_1403ad270) and made current (FUN_1403ad2d0).
- **Camera base.** The limits' events are camera type 0, so FUN_1403ad270 gives FUN_140406bc0 state 2:
  FUN_140406a90 copies Sora's +0x808 matrix once and goes to state 0. The base does not follow him. +0x808
  (FUN_1403cca30) is his matrix (+0x40) less his motion's root (FUN_1403c7b20: the root bone's place and turn;
  none while the motion blends in): the frame his model is drawn from.
- **Camera records** in the 28 installed limit events: one camera each, `SeqCameraCollision` (0x46, mode 0 or 1:
  FUN_1402d34a0 sets DAT_140b64fa2 and stores the mode in DAT_140b64fa3), `SeqObjCamera` (0x31, mode 0 in all:
  FUN_1402d26f0 sets DAT_140b64fa0, and the event's end FUN_1402cc0b0 then calls FUN_140177f20(1)), `SeqFocus`
  in Tron's, an effect sequence (0x3C) in Tron's.
- **Limit file load** (FUN_1403d96d0): four entries by type, 0x14 the motion set, 0x12 the effects, 3 the
  program, 0x22 the voice record, which becomes the limit's YS::VOICE_EE (mode 2).
- **Motion keys.** FUN_1403c64a0 names a participant's motion `"%03d0"` of its objentry +7 byte
  (FUN_1403b5c10), not of its character: Riku's is 19 (character 13), the lion Sora's 20. Its weapon slots count
  the last digit up whether filled or not (FUN_1403c65e0): Mulan's sword is slot 1, key `0062`.
- **Script calls**: 6:6 `obj_stop` (FUN_1403b6730 -> FUN_14040a920: a stop request of a key, unless dead);
  6:10 `obj_is_hit_attack` (FUN_1403ba900: +0x640's count above 0); 6:17 / 6:18 the lock-on element (kind 0x11)
  shown / hidden; 6:22 the searcher's count of shapes seen (FUN_14053fb80 with a thrown-away record); 6:31
  Aladdin's prize drain (FUN_1403dc0d0: every prize that has started to fall goes to Sora; FUN_1403f8110 for the
  objects of class bit 18); 6:38 / 6:44 physics modes 0x32 / 0x39 (table 0x140750d30: entry FUN_14053da20 /
  FUN_14053daa0 loads PRTY record 0x3c / 0x3f and FUN_14053d700 zeroes the velocity; the step is mode 5's
  FUN_140421c80; the exit FUN_14053d960 loads record 1); 7:12 the place of Aladdin's "!" (the first kind-0 or
  kind-1 shape's centre raised by its height and 30); 7:13 `magic_calc_speed`.
- **Props.** Jack Sparrow's, Tron's and Riku's programs make an object of their own with `sysobj_appear`
  (0x61a, 0x6db, 0x861: the entry their `limt` row names at +0x24).

## What the rewrite does now

- `current_event::start_limit_camera` builds the limit file's event as a `boss::Overlay` on Sora's drawing frame
  (his place less the root of the motion he plays, none while it blends in), taken once; `limit_camera_tick`
  advances it at the event rate times the game speed and `camera_control` shows it (`Game::limit_camera`), with
  the map collision of 0x46. [I] The base's turn is the scene yaw plus a half turn, as the big chest's event
  (also state 2) was fitted: with it Twin Howl's first shot shows Sora's legs from the front, as footage of the
  game does; without it the shot showed his heels. The trap now holds Sora's heading.
- `party_limit::load` takes each limit file's sound and voice banks from its remaster assets and the room
  registers them (`LimitSource::take_banks`).
- `party_limit::load` takes the rows of world 0 and of the room's own world (first row of a command wins), with
  participants who can stand in the room: Donald, Goofy, the room's party, and the guests whose home world it
  is. Motions go by the objects' own keys (`member_anb`, `LimitSource::keys`), a guest's weapon by either slot.
  A limit loads only when its file holds Sora's motions under his object's key.
- The ten calls: `traps::limit` (6:6, 6:10, 6:17, 6:18, 6:31, 6:38, 6:44, 7:12, 7:13) and `traps::searcher`
  (6:22). `Sysobj::to_limit_idle` is modes 0x32 / 0x39 (the room reads PRTY 0x3c / 0x3f); `Sysobj::attack_hit`
  is set by the room from the participants' own swings; the reticle hides while a program says so; a prize
  drain takes every fallen prize in the prize room.
- `KH2RW_GUEST_LIMIT_TOUR=1` (`guest_limit_tour.rs`, with `--autoplay <dir> --capture-at ...` and `--sandbox`):
  the world's guest joins the row, Donald is changed for the guest, the guest's limit is asked for, the reaction
  button is pressed every 12 ticks and the row's command once none has come for 240.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, release build (`cargo build --locked --release -p main`) | PASS |
| The nine guests' programs headless (`limit_probe`, 1500 ticks, every offer pressed) | no missing trap in any; no fault in eight; Jack Sparrow's faults twice on its prop (the probe makes no objects) |
| `--party-limit-tour` in the arena (run `t4`: Whirli-Goof, Knocksmash, Comet, Duck Flare, Trinity) | exit 0; all five start and none faults; Trinity Limit's camera `00` plays and ends; its sounds 409006, 409010, 409018 are requested with bank 409 registered (run `t1`) |
| Guest tour, Olympus (Auron, Overdrive) | starts, camera `00` 229 ticks, Bushido / Shooting Star / Banishing Blade offered and taken, no fault |
| Guest tour, Beast's Castle (Twin Howl) | starts, cameras `00` and `10`, Outcry on the Attack row, Stalwart Fang and Last Howl offered and taken, no fault |
| Guest tour, Agrabah (Speedster) | starts, cameras `00` `01` `10` `11`, Quickplay and Trickster, 8 follow-ups, no fault |
| Guest tour, Halloween Town (Applause, Applause) | starts, camera `00`, 5 follow-ups, ends by itself, no fault |
| Guest tour, Space Paranoids (Setup) | starts, cameras `00` and `10`, 5 follow-ups, ends by itself, no fault |
| Guest tour, The World That Never Was (Eternal Session) | starts, camera `10`, Last Saber and Dark Cannon shown, no fault; one follow-up taken in the run |
| Guest tour, Port Royal (Bluff, `runs\ca4`) | starts, cameras `00` and `10`, 8 follow-ups, ends by itself, no fault (two faults on the prop before the bare prop object, `runs\ca1`) |
| Camera against footage of the game (a public video, frames read by eye) | Twin Howl's first shot (low at Sora's feet, his legs from the front, Beast beside him) and Overdrive's and Session's close shots agree in kind; no frame-by-frame comparison |
| Smoke `cargo run -p main --locked -- --frames 180` | NOT RUN (the room runs above stand in) |
| Side-by-side with the installed game | NOT RUN |
| Unit tests | NOT RUN (owner's rule: no suite; the three kept tests do not touch limits) |

## Not built, not checked

- A first try of the loader's rule (a limit needs Sora's motions in its file) refused Comet and Duck Flare,
  whose files hold Donald's motions only; the arena tour caught it and the rule now is the one above.
- Simba's limit does not load: the lion Sora is a kit swap in the room, so the loader sees the human Sora's key
  (1) and Simba's file holds only key 20. For the same reason Donald's, Goofy's and Trinity's files still load
  in the Pride Lands, where the game has no motions for them.
- Mulan's limit was run headless only: the Land of Dragons room at hand has Ping, who has no limit.
- The props of Jack Sparrow's, Tron's and Riku's limits are bare objects: not drawn, their own motions and
  scripts not run.
- FUN_1403b9ac0 (Sora moved off the walls for the camera) and the enemies' push out of the camera's radius.
- Op 0x31's end (the field camera coming back from the event's last view) and 0x46's mode byte: the field
  camera takes over at once, and both modes collide alike. Tron's `SeqFocus` and effect sequence are not drawn.
- [I] The root's own turn in +0x808 is taken as none; `obj_stop`'s third word and `obj_is_hit_attack`'s
  +0x120 bit 3 are not kept; Aladdin's "!" stands over the first TARGET shape.
- The second deck is not opened by the guest tour, so its captures show the first deck's rows.
- Not compared with the installed game: every guest limit's motions, hit timing, damage, effects and sounds.

## Verdict

PARTIAL. The limits' cameras and sound banks play, and seven guest limits run in their rooms with their
commands; Simba's is not loaded, Mulan's is unrun in a room, three props are not drawn, and nothing is compared
frame by frame with the installed game.

## Next task

The lion Sora's motion key for Simba's limit (and the Pride Lands gate for the others), the three props'
models, then the enemies' push out of the camera's radius.
