# T1250: Cutscenes drawn at the display's rate, as Mythril Studio plays them

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1250
- Gate: the event player's presentation; no gate moves
- Owner: Claude for burba, 2026-12-10 ("cutscenes play better on mythril studio than on the rewrite, go get the
  relevant changes from mythril studio and put them here and further improve cutscenes on the rewrite")
- Prerequisites: T500 (event player), T986 (animation records), the raw motions sampled between stored poses
  (`data::raw_motion`, in fe8fc6e4)
- Build/source identity: local `main` at `97fca9a8` plus this change, built over the working tree's uncommitted
  cutscene work (the replay split and made scenes, not this task's); the release `KH2RW.exe` built from it on
  2026-12-10; the selected Steam KH2FM build, validated at each run; the install was only read
- Private evidence (outside the checkout): runs and pictures in `%USERPROFILE%\kh2-cutscene-out\`

## What differed

Mythril Studio plays a game cutscene with the rewrite's own event player code (`cutscene::replay`, uncommitted in
this checkout): the same posing, camera, fades, subtitles and effects. What it does differently is how often it
draws:

- The Studio's views draw at the display's refresh rate (240 Hz on the owner's monitor), divided by 1 to 4 to the
  fastest rate whose frame time holds the frame's work, so frames come on an even beat (`even_rate` in Mythril
  Studio's `studio/src/lib.rs`, uncommitted there). Its playhead moves by the wall clock every frame, so with the
  raw motions sampled between their stored poses every frame shows a new pose.
- The game's event player put the frame cap back to 60 (`FrameLimit::new(ORIGINAL_FPS)`) at every event, whatever
  the Frame Rate setting said, so a cutscene moved 60 times a second.
- The Studio's "Cutscene frame rate" (`KH2RW_EVENT_FPS`, the picture held between N pictures a second) was already
  in the working tree's `cutscene.rs`, uncommitted. It moves to `pacing.rs` here.

None of the Studio's cutscene code is committed in its repository, so there are no Studio commits to name.

## Built

- `visual::frame_limit::even_rate`: the Studio's even-beat rate, shared.
- `cutscene::pacing` (new):
  - `rate`: while an event plays, the cap is the refresh rate of the monitor the window stands on (30..360; the
    primary monitor's until the window has a place) through `even_rate` on the frame's measured work. The Studio
    takes the fastest monitor's; on this PC (three monitors, the game's at 240 Hz) a window on a slower one would
    get uneven frames that way. An unattended run keeps 60. `KH2RW_EVENT_RATE=N` sets a rate, `display` the
    attended rule. When the event is over the cap goes back to 60 for the part that follows.
  - `drawn_frame`: the event frame each picture shows (the last tick plus the fixed clock's overstep, the Studio's
    `KH2RW_EVENT_FPS` hold, no later than the end). The presenter used it before; the fades and subtitles
    (`compose`) now use it too, so a fade moves on every frame drawn rather than once a tick.
  - `grounds_ahead`: tells the map collision how far past the last tick the picture is.
- `collide::Grounds::offset`: between two ticks a falling object's offset carries on from the tick before, as
  the script's own moves are drawn at the picture's frame. An object on the ground stands as the last tick left
  it. The Studio's replay leaves `ahead` at 0 and is unchanged.
- `KH2RW_EVENT_FRAME_LOG=1` prints each drawn frame (`event_drawn`: the event frame, the frame's milliseconds, the
  measured work and the cap) to see the pacing.
- The old comment that said `compose` drew letterbox bars is corrected: no bars are drawn in a scene.

[rewrite design] The original draws its events at 60. The owner asked for the Studio's playback, so the rate is
the display's; the event clock, the sounds and every tick-stepped system still run on the 60 Hz tick.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` on the touched files; `cargo clippy -p main` shows no warning in them (other threads' files fail `-D warnings` today: `gummi::ship_model`, `data::bbs_font`) | PASS |
| `cargo build -p main --bin KH2RW --release --locked` over the working tree | PASS |
| Mythril Studio `cargo check --locked` against this tree (the changes only add) | PASS |
| tt19 613 unattended, `--captures 150,300,450,600`, before (the old build) and after (`KH2RW_EVENT_RATE=display`): the same pictures apart from effect particles and blink timing (2 to 10% of pixels); sheet `kh2-cutscene-out	t19-613-before-after.jpg` | PASS |
| `KH2RW_EVENT_FRAME_LOG=1`, after, display path: the window's monitor read as 240 Hz; 2225 frames, 94% between 16 and 18 ms, drawn frame +0.5 a picture, none backwards | PASS at the log |
| The same with `KH2RW_EVENT_RATE=240`: the unattended window (behind the owner's windows) still presents about every 16.7 ms, so even_rate steps the display path back to 60 there | NOT RUN above 60 |
| Playing a cutscene at 240 Hz in a window in front, by eye | NOT RUN |
| Unit tests | none added (the suite is kept small by the owner's rule) |

## Uncertainty

- Drawing above 60 was not seen: the unattended window presents at about 60 whatever the cap. The rule that picks
  the rate was seen working (the 240 Hz monitor found, the beat stepped down to what the frames held).
- At the owner's Resolution 200% and 4x anti-aliasing, a cutscene at 240 Hz loads the GPU four times as much as at
  60. `even_rate` steps down when the frames take longer, but heat is not measured.
- The effects' particles, the map's UV scrolls and the layouts still step once a tick, as on the Studio's stage.
- The made-scene player (`cutscene/made.rs`, uncommitted, another thread's) still holds 60.

## Verdict

PASS at build and unattended-run level; playback above 60 by a person NOT RUN.

## Next

- burba plays a cutscene from the CUTSCENES row on the 240 Hz monitor and says whether it now plays as in the
  Studio. If the 60 Frame Rate cap should hold cutscenes too, a "Cutscene frame rate" row (the Studio's setting)
  on the Graphics page is the place.
- The same rate for made scenes once `made.rs` is committed.
