# T1500: Port Royal 2's medallion hunt needs three medallions (#221's open question)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1500 |
| **Gate** | P11 story progression (#221, item 5: open questions against the exe) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T318 (mission scripts run in the VM), T1463 (the drive's flag stand-in), T1465 (where the question came up) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495 to T1497 (test build `binZ`) |

## Question

In T1465's run the medallion hunt ended in success after three of the walk's five hunt rooms, and
the last two rooms then ran other programs. Does the game do the same, or does the rewrite's
mission end early?

## Finding

The game does the same. The answer is in the mission's own script and texts, which the exe runs as
the rewrite does; no exe routine had to be traced.

- The six hunt rooms (the walk's five and the room it ends in) start missions that all carry the
  same script. [O]
- When the script starts it sets its counter to one plus the number of the six rooms' "medallion
  taken here" flags that are set. [O]
- Each "medal taken" signal adds one. The script then looks at four minus the counter: at zero it
  completes the mission, at one and at two it shows an information text. [O]
- The two texts say that one more, and that two more, medallions are to go, and to look for
  Nobodies in other areas. A third text, shown when the room's enemies are gone without the medal,
  says the Nobody has escaped. [O]

So the hunt is three medallions from any three of the six rooms, and a room whose carrier got away
is simply left for another. The walk lists every room's flag as a step because each has a flag;
steps 792 and 793 are not required, and T1463's flag stand-in for them is the right treatment. The
rooms left over run other programs once the hunt is done, as seen.

## Steps and evidence

- The mission files of three of the rooms, read from the install into a private folder with the
  `file_dump` example, and their script listed by following the code from its triggers (a private
  script; the linear listing misreads operands). The three scripts are the same.
- The texts read with the `message_dump` example.
- Run `md1` (a chain run from step 788): the counter reads 1 at the first room's start and 2 after
  the first medal, when the "two more" text is asked for; the "escaped" text is asked for when the
  room's enemies are gone.

No game bytes, listing or text is kept in the checkout.

## Checks

| Check | Verdict |
| --- | --- |
| The script's count and its end, read from the installed mission files | PASS |
| The texts agree with a count of three | PASS |
| The rewrite's counter and text calls agree with the script (`md1`) | PASS for the first room; the run's first room hit its frame limit before the second |
| The hunt played in the installed game | NOT RUN |

## Uncertainty

- The carrier escaping is read from the text and from when it is asked for; the script path that
  shows it was not followed to its end.
- In `md1` the medal was a stand-in (the carrier had got away): the drive does not catch a carrier
  in time yet.

## Verdict

PASS: the question is answered from the game's data. No code change.

## Next

The other open questions of #221: six story flags with no setter found, where Sora stands at hb05's
arrival and in al14's carpet ride, and what the exe does for a missing asset.
