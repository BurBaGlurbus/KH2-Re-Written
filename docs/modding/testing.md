<h1 align="center">Testing and debugging a code mod</h1>

<p align="center">
  <b>Running a mod, reading its log, and finding out why it was turned off.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../mods.md">Mods</a> ·
  <a href="README.md">Modding</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="cookbook.md">Cookbook</a> ·
  <a href="api-reference.md">API reference</a> ·
  <b>Testing</b> ·
  <a href="publishing.md">Publishing</a> ·
  <a href="MOD-TERMS.md">Terms</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [The loop](#the-loop)
- [What the Mods screen tells you](#what-the-mods-screen-tells-you)
- [Why a mod is not run, or turned off](#why-a-mod-is-not-run-or-turned-off)
- [The log](#the-log)
- [Testing without the game](#testing-without-the-game)
- [The API tour](#the-api-tour)
- [Scripted runs (for the game's own developers)](#scripted-runs-for-the-games-own-developers)

</details>

## The loop

1. `.\pack.ps1 mods\my-mod -Install "<game mods folder>"` builds the mod and copies it
   into the game's mods folder as a folder mod (`<mods>\my-mod\mod.json` +
   `mod.wasm`).
2. Press **Shift+R** in the game (the title, the world map or the field): the mods
   folder is read again, the running code mods end (their `kh2_stop` runs) and every
   enabled one starts again from the new build in a new sandbox, so a mod's own state
   starts over. A restart is needed only when the notice says so.
3. Open **MODS** on the title screen, select your mod and read its lines.
4. Play, watch the log.

## What the Mods screen tells you

| Line | Means |
| --- | --- |
| Code mod (beside "Changes ... files") | `mod.json` has `"code"`. |
| License / Source | As written in `mod.json` (shown for players; never checked). |
| It may ... | The `permissions` you listed, in words. |
| Limits: ... | Shown only when you raised them. |
| Needs other mods: "..." | The mods your `dependencies` name, each by its own name when it is installed. |
| Needs "...", which is not installed / is turned off; Needs "..." 1.2 or later; 1.0 is installed (orange) | A mod your `dependencies` name is missing, off or older than asked for. Your mod still loads. |
| Needs ...: `<file name>` | A `needs` file that was found or chosen. |
| Needs ...: the game asks for it when it starts | A `needs` file not found by its `"find"` and not asked for yet: the launcher asks at the next start (Locate or Skip). |
| Needs ...: skipped | The player skipped it when asked (the launcher's Settings changes it: hold Shift as the game starts). |
| It was made for host API 1.N, newer than this game's ... | A warning: the mod runs while the game has every function it uses. |
| Runs from the next start | On, and will start at the next start. |
| Starting... | Compiling, or in `kh2_init`. |
| Running (0.4 ms a tick) | Running; the mean time of its last 60 ticks. |
| Turned off: ... | It stopped for this session (below). |
| Its code is not run: ... (orange) | It cannot run at all (below). |

## Why a mod is not run, or turned off

| Message | Fix |
| --- | --- |
| `"api" must say which host API the mod was made for (this game has 1.14; write "api": "1.14").` | `mod.json` has no `"api"`. Add it: the minor version of the newest function the mod uses (`1` for a mod that uses only 1.0's). The numbers in these messages are the game's own host API. |
| `"api" is ...; it must be a host API version like "1.14" or 1.` | `"api"` is not a version. Write `1` or text such as `"1.12"`. |
| `"api" 0.N is not a host API version (this game has 1.14).` | There is no version 0. |
| `"api" is best written as text, "1.1" (a number like 1.10 reads as 1.1).` | A warning: write `"1.10"` in quotes. |
| `This mod needs a newer Kingdom Hearts II Re:Written: it was made for host API 2.0, and this build has 1.14. Update the game.` | The mod is for a newer major version than the game's. |
| `This mod was made for host API 1.N, which this build no longer has (it has 2.M). Ask its author for a version built with the newer SDK.` | The mod is for an older major version than the game's (none exists yet: every game so far has major version 1). Rebuild it with the current SDK. |
| `Its code was built with the SDK for host API 2.0. ...` | The same two, found in the module itself (`kh2_api`, which `export_mod!` adds) instead of `mod.json`. |
| `It was made for host API 1.20, newer than this game's 1.14: it runs while every function it uses is here (updating the game is best).` | A warning, not a refusal. |
| `Its code "mod.wasm" is not in the mod.` | The file named by `"code"` is missing; `pack.ps1` copies it. |
| `"code" must name the mod's .wasm file.` | `"code"` is empty or not text. |
| `Its code is not valid WebAssembly: ...` | The file is not a module (a wrong file, or cut short). |
| `It imports "wasi_snapshot_preview1...."` / `"env...."` | Built for the wrong target, or a crate wants the OS. Build for `wasm32-unknown-unknown` (the kit does); drop crates that need files, threads or the clock. |
| `... it called "__wbindgen_placeholder__...." (wasm-bindgen)` | A crate that links wasm-bindgen (Bevy does on wasm32) called into JavaScript. Such imports are accepted so these crates load, but they only trap: keep the code path that calls them out of the mod. |
| `It uses "camera_set_look" of the "camera" group, which its mod.json "permissions" does not list.` | Add the group to `"permissions"`. |
| `It uses the host function "x" (and 2 more: y, z), which this game's host API 1.14 does not have. The mod was made for a newer Kingdom Hearts II Re:Written (update the game), or the name is misspelt.` | A function from a newer SDK than the game, or a typo in your own bindings. Every missing function is named at once. |
| `It uses the host function "x" as <its arguments and result>, but this game's host API 1.14 has it as <the game's>. Rebuild the mod with the SDK for host API 1.14.` | Your own `extern` declaration of a host function has other arguments or another result than the game's. |
| `It has "settings" pages, so its "permissions" must list "settings".` | Add the group. |
| `It has a "title_entry", whose menu takes the title's input, so its "permissions" must list "input".` | Add the group. |
| `"permissions" has "x", which is not a group of this game; it was left out.` | A warning: a typo, or a group of a newer game. |
| `It exports no "memory".` | The module was not built as the kit builds it (a `cdylib` for `wasm32-unknown-unknown`). |
| `It has no "kh2_tick" function (taking and returning nothing).` | Forgot `export_mod!(YourType);`. |
| `Its kh2_init said it cannot run (code 1).` | Your `init` returned `Err`; its text is in the log. |
| `kh2_init: it ran past its time` | `init` took longer than `limits.init_s` (60 s; up to 300). |
| `kh2_tick at tick N: it ran past its time` | One tick took longer than `limits.tick_ms` (16 ms) and the 250 ms more a late tick is given once (only while fewer than 3 of the mod's last 600 ticks needed it): an endless loop, or too much work. Move setup to `init`, spread work over ticks, ask for one long tick with `tick_budget`, or raise `tick_ms` (up to 50). `Code mod "..." ran past its time at tick N (... ms); it was given more this once.` is a warning: the tick finished. |
| `... the text is not UTF-8` | Bytes that are not text were given as a name or a message (only when calling `kh2mod::sys` yourself). |
| `... it stopped itself (a panic or abort in the mod)` | A Rust panic. The log has `panic: <message> at <file>:<line>` just before. |
| `... outside the mod's memory` | A raw pointer bug (only when calling `kh2mod::sys` yourself). |
| `... memory ... grow` / `unreachable` after an allocation | Out of memory: past `limits.memory_mb` (256). Raise it, or use less. |

A mod turned off releases everything it held: Sora's control, the camera, the pose, the
hidden HUD, the deck's Party row, the title, the debug menu's lock if it set it, and the
other players and the duel if it was the one showing them. Its HUD disappears. Its
`kh2_stop` is not called. The rest of the game and the other mods go on.

## The log

Lines from your mod appear as:

```
[mod My Mod] info: My code mod is ready: hold F7 (or Select).
[mod My Mod] error: panic: index out of bounds: the len is 3 but the index is 7, src\lib.rs:41:13
Code mod "My Mod" turned off: kh2_tick at tick 5120: it stopped itself (a panic or abort in the mod)
```

Where the log is: the console window when the game is started from a terminal
(`KH2RW.exe` writes to standard error), or the launcher's log file next to its other
files. Use `log::info`, `log::warn`, `kh2mod::info!` freely: 200 lines a second of
ticks at most (60 ticks; the whole of `init` counts as one), each cut to 1000
characters; past that the log says `(more lines this second left out)` once.

## Testing without the game

The game's runtime is a plain Rust package, `source/code_mods`, with no engine in it.
Its tests (`cargo test -p code_mods`) load modules, feed them a snapshot and check what
they ask for. To check your own mod's logic, keep it in plain functions you can call
from ordinary `#[test]`s built for your PC (`cargo test --target x86_64-pc-windows-msvc
-p my-mod` with the host-API calls kept out of those functions).

## The API tour

`modding/examples/api-tour` is a mod that checks the game instead of adding to it. It calls
every function that came with host API 1.13 to 1.22, listens for every event that came
with them, and reads a picture, two sounds, a text, a model, a font, two language
files, an animated model, a music file and a video from its own `assets/` folder. Each function gets one
line, on the HUD (top left; F8 hides it) and in the log:

```text
[mod API Tour] info: tour: asset_read: PASS Ok("hello from assets")
[mod API Tour] info: tour: enemy_set_hp: PASS asked 9, now Some(9)
[mod API Tour] info: tour: event 20 item used: SEEN item 3 (Some("Ether"))
```

`PASS` and `FAIL` are for answers the mod can judge; `SEEN` is for a call or an event
nothing can judge from inside (a controller that may not be there, an event that came);
a line with no word yet is still waiting (its event has not happened). Every ten seconds
the log has a summary line with the counts and the names still failing or waiting.

```powershell
cd modding
.\pack.ps1 examples\api-tour
```

Put `examples\api-tour\out\api-tour.kh2mod` in the mods folder, turn it on, and play: walk into a room with enemies, lock on, cast a spell, use an item, open a chest, talk to someone, take a Drive form, gain a level, open the menu, save. While it runs it changes one enemy's HP by one and its place a little, brings one Shadow in and takes it out again, and adds a little to the Drive gauge: it is a test, not a mod to keep on.

For the 1.14 checks it draws a blue gem (its own `.glb`) turning on Sora's right and the game's skateboard on his left, puts its ring picture on both for a few seconds, writes a line in its own font at the panel's top right, and for about six seconds holds the field's music and plays its own hum, then one of the game's tracks, then gives the field's music back. A box at the bottom of the screen shows a line in the game's own font running through it, a Potion's icon, four buttons as an Xbox pad, a PlayStation pad and any other pad show them, and a red bar, all cut to the box by a clip rectangle.

For the game state checks it lowers Fire one level (or raises it) and puts it back, takes one HP from a party member, drops a big HP orb and a munny orb ahead of Sora, and plays a hum that follows an enemy for two seconds; it lists the room's people and chests in the log (walk a town for people, a room with chests for those). Open the camp menu, save, and talk to someone for events 23 to 25.

The panel hides itself for two seconds, so the models can be seen. Its assets come from `make_assets.py` (a ring, a tone, a hum, a line of text, a gem and a dot font, all made from numbers).

For the 1.15 checks it writes five bytes to its save data and puts back what was there, scrolls a line across the information bar and adds "API tour" to the "Obtained" lines, and keeps a prompt labelled "API tour" a step ahead of Sora for its first twelve seconds: press Triangle to take it (event 28). Two seconds in it opens a talk window with two rows (decide either), then a second window that it closes itself.

From second eight to second ten it holds an enemy-side sphere on Sora until it strikes him once (1 damage with the default row; guard it and the line still passes). It asks for two cutscenes the game has not got, to see them refused. Set its option **Cutscene** (camp menu, Settings, the mod's page) to an event number of the room you stand in and it plays that scene once, twelve seconds in: the room comes back after it, and the log has the scene's start and end. Loading a save and starting a new game with the mod on give events 29 and 30.

The 1.16 checks run from second nine to second thirty and take Sora over for moments, so leave the pad alone for them. The tour puts a row "API tour" at the end of the Magic and Items lists and its label on the Attack row for five seconds (decide any of them: event 32), brings a practice dummy and keeps the tour's own volume from harming it for two seconds, sets the damage Sora takes to 0 % and strikes him, tunes his speed, holds High Jump on him and lets go, wears an accessory it adds to the stock and puts everything back, keeps hits off Sora for two seconds, has him cast Fire, swing the attack he last swung, use a Potion from his item slots and take the tour's own prompt, slows the field to half for a second, stops it for two thirds of a second, and last lends the Drive gauge three bars and changes him into Valor Form and back.

It needs a room with enemies about for the swing (the attack line stays "seen" until Sora has swung once himself), Fire learnt and a Potion in his slots; lines the room cannot serve say why. The tour asks for 50 ms a tick in its mod.json (`"limits"`), since it does a whole session's checks in one tick here and there.

The 1.17 checks run in second seven, before those. The tour turns over a menu flag, a chest's bit, a puzzle piece, this world's state on the world map and three of one material in the workshop, reads each back two ticks later and puts it back; adds one item to the first shop's goods and takes it out again; gives Sora one EXP, one munny (taken back) and one ability in an empty slot (taken back), which the new events tell; and asks for a mission the game has not got, to hear that it was not found.

Three options (camp menu, Settings, the mod's page) go further: **Mission** starts a mission of this world in the room you stand in (the mission's area × 1000 + its number: 14109 in Twilight Town asks for `TT14_MS109`), reads it after a second and drops it after three; **Shop** opens the first shop's screen; **Levels** raises Valor Form and the summons a level each, which cannot be undone. Events 37 to 41 and 43 need the player: a party member falling, a game over, a door, a summon, a party limit, a chest or a shop.

The 1.18 checks run from second two and a half to second six. The tour reads the room's exits, shuts the first one that has a zone, stands Sora in it for a few ticks (he stays in the room and event 45 comes) and opens it again; turns the fog red, the scene cold and one row of the light table red for three seconds, then gives each back; hides the room's first person and first chest for those three seconds; puts a solid box three metres over Sora, drops him on it and takes it away again; and brings in one enemy, reads its acts, holds it still and from harm for a second, turns it on the first party member, then starts one of its acts and one of its motions and takes it out.

It needs a room of a world (the bare test arena takes no boxes) with a battle part for the enemy; lines the room cannot serve say why.

The 1.19 checks run from second six to second eleven, and some of them are for the eye and the ear. The tour reads the player's language and volumes and its own two language files; shows its animated flag (a `.glb` with one clip) beside Sora and asks for shadows under its models; draws a blue box on the layer under the game's HUD around Sora's gauge (found with `hud_part_rect`) and a line on the top layer in the bottom left corner; puts two marks on the navigation map and takes one away; shakes the camera, flashes the screen white and dims it for half a second; reads the game's Fire effects file, starts one of its elements beside Sora and one on him, moves, turns, sizes and tints the first and stops both; plays its own two second video in the bottom right corner and the game's opening movie beside it for two seconds; plays one of Sora's voice lines and one of each party member's that the room has loaded; and changes its music to the streamed file.

Look for the box under the gauge, the two videos, the marks and the fire; the lines in the log say what the game answered.

The 1.20 checks are mostly for the player's hands. At the start the tour reads the clock, its own binding and the answers for another player's body, and puts its entry, **API Tour**, in the camp menu. Its F8 is on a **Controls** page in the camp menu's Abilities list: change it there and the tour hides on the new key.

Press any of the game's buttons and the `action_state` line shows the bits. Open the camp menu and choose API Tour: its page opens over the menu, counts its ticks and shows the move stick, and Cancel (or a second and a half, for a run nobody plays) closes it; the lines for `camp_page_state`, `camp_page_close` and event 46 pass then.

Use it after a change to the game's side of the API, and as a worked example of the
1.13 to 1.22 functions and of `assets/`.

## Scripted runs (for the game's own developers)

Unattended field runs load no mods unless `KH2RW_MODS_DIR` names a mods folder. With it,
a run's log has the code mods' start, their log lines and any turn-off:

```powershell
$env:KH2RW_MODS_DIR = "C:\path\to\test-mods"
target\release\KH2RW.exe room <steam root> <manifest> <config> --autoplay <empty dir> --frames 1800 --capture-at 400,1600 --log run.jsonl
```

A room of a world gives a mod's spawned enemy its AI; the test room's own arena does not (`KH2RW_AREA_ENEMIES=1` does not change that), so there the enemy is drawn but is not in `enemy_count`. The scripted tours play the events the API tour waits for: `--autoplay` in an area's config (a spell, an item, a Drive form, a level), `--chest-tour`, `--npc-tour` (a talk), `--party-camp-tour` (the camp menu), `--limit-form-tour` (a reaction command).

`KH2RW_MODS_RELOAD_AT=<seconds>` reads the mods folder again that long after the program began, as Shift+R does, for a run that takes no keys. A `travel` to another world starts the field again, and an unattended run stops there unless `KH2RW_CHAIN=1` is set; `KH2RW_CHAIN_ARGS_ROOM` then gives the next room its own options, split on `|`, with `{n}` counting the rooms started (`--autoplay|C:\runs\next{n}|--frames|600|--log|C:\runs\next{n}.jsonl`). Each run needs a capture folder and a log file that do not exist yet.

`KH2RW_TOUR_CAMP_KEYS` gives an `--autoplay` run its own camp menu presses in place of the
built-in ones: `tick:bits` pairs split by commas, the bits in hex (2 Start, which opens
and closes the menu; 10 up, 20 down, 4 decide, 8 cancel). `700:2,760:10,800:4` opens the
camp menu, goes up to its last row (a mod's entry, when one mod has one) and chooses it:
the way the API tour's camp page was checked.
