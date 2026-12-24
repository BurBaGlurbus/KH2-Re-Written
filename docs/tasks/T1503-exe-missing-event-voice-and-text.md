# T1503: What the exe does for an event voice clip, subtitle text or music track the install lacks (#221's open questions)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1503 |
| **Gate** | P11 story progression (#221, item 5: open questions against the exe) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1432 (missing subtitle text), T1439 (missing music track), T1447 (missing voice clip) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); the exe read with plain headless Ghidra (decompiled routines and notes are private, outside the checkout) |

## Question

Some events name a piece the install does not have. The rewrite plays those events without the
piece (T1432, T1439, T1445, T1447, T1451). What does the exe do? All five were traced here, the
last two at the routine that makes an object.

## Finding

1. **A voice clip whose file is absent (T1447).** The exe does not stop. [O]
   - The size lookup gives 0 for an absent file, and the event then makes a small zero-filled
     buffer for the clip.
   - The file reader returns 0 bytes for it and raises no error; the load request completes all the
     same, and the clip's entry is marked ready.
   - At the clip's frame the event hands that empty buffer to the sound layer, counts the clip as
     playing, and on the next update drops it once the sound layer reports no live stream.
   - So the event runs on with no sound for that clip. The rewrite leaves the clip out, which gives
     the same result. What the sound layer does with the empty buffer was not traced. [U]
2. **A subtitle text whose id is in no loaded archive (T1432).** The exe does not leave the line
   out. Its message lookup searches three loaded archives and, when the id is in none, returns one
   fixed message from the system archive instead. [O] In the English install that message reads
   "FAKE" (read with the `message_dump` example). [O] So the exe would draw "FAKE" where the
   rewrite draws nothing. Whether tt08's event 297 reaches that line on screen in the installed
   game was not watched. [U]

3. **A music track whose file is absent (T1439).** The music loader builds the track's file name
   and asks for its size before anything else. With size 0 it returns at once: no buffer, no load
   request, nothing handed to the sound layer, no wait and no error. [O] So that slot gets no new
   music and the event runs on, as in the rewrite. The loader calls one routine on the slot before
   the size check; that it stops the slot's earlier track is inferred, not read. [I]

4. **An object archive with no model entry (T1451).** The routine that makes an object asks the
   archive for its first model entry. [O] With none it leaves the object's model empty, clears two
   bits of the object's state word and goes on: the object is made, nothing refuses. [O] So the
   object is there with nothing to draw, as in the rewrite. What the two cleared bits switch off
   was not read. [U]
5. **An object archive with a model but no texture entry (T1445).** After making the model the
   same routine asks the archive for its first texture entry and binds it only when there is one.
   [O] With none the model is kept with no texture bound and the object is made. [O] So the
   object loads untextured, as in the rewrite. What the draw does with such a model was not
   traced. [U]

An event's own per-object file (one of the kinds its asset list names) that is absent takes the
voice clip's path: a small zero-filled buffer, the request completes, the entry is marked ready.
[O] Its user was not found. [U]

## Difference left

The rewrite leaves a missing text out; by its lookup the exe shows the placeholder. No change was
made: the rewrite's optional lookups also serve callers whose archive the rewrite may not have
loaded where the exe has, and the placeholder would then be wrong. Owner's call whether the
event's subtitles should follow the exe here.

## Checks

| Check | Verdict |
| --- | --- |
| Voice: the load path for an absent file, from the request to the clip's release | PASS (decompiled; sound layer's part NOT RUN) |
| Text: the lookup's fallback and the message it names | PASS (decompiled; the message read from the install) |
| Music: the loader's path for an absent track file | PASS (decompiled; the call before the size check NOT RUN) |
| Any of the five watched in the installed game | NOT RUN |
| Archive without model (T1451): the object's creation with no model entry | PASS (decompiled; the entry type read from the disassembly) |
| Archive without texture (T1445): the same routine with no texture entry | PASS (decompiled; the draw's part NOT RUN) |

## Uncertainty

- That the fallback's archive is the system one is inferred from the message being found there.
- A general resource request (the kind the exe uses for most files) hands its caller a null
  buffer when the file is absent; what each caller does with it was not followed.
- That an event's actor is made by this same routine is inferred from it being the one routine
  that fills an object from its object table row; the event's own call into it was not followed.

## Verdict

PASS for the five cases answered from the exe's code, each to the depth its row says. No code
change: four agree with the rewrite, the subtitle placeholder is the one difference.

## Next

The six story flags with no setter. The owner's answer on the subtitle placeholder.
