//! When an event crowd is on the stage. SeqMob (0x4F, FUN_1402d23b0) makes
//! the crowd's object only while the actor has none, and SeqLeave (0x1A) on
//! the crowd's actor takes it away, so each SeqMob after a SeqLeave makes a
//! new crowd. mu09 event 118 shows its townspeople this way in eleven shots:
//! each SeqMob falls on a camera cut and each SeqLeave on the next cut.
//!
//! A new crowd is a new object: its vt+0xf0 (FUN_1403e5990 for the
//! townspeople, FUN_14041eed0 for CROWD_EVENT) fills its cells again, each
//! moved within its cell by the generator FUN_140412bf0 steps
//! (DAT_140783ca0 · 0x10dcd), so the places differ every time; the pool
//! the leave freed (FUN_14041f350 -> FUN_14041f880, the last user gone)
//! is made anew with all its records. Here each span's places are drawn at
//! load from the event's own generator (`load::event_crowds`) and the
//! crowd takes them when it stands up again. [I] The exe's generator is
//! shared with the whole game, so its numbers differ from these.
use data::event_script::Command;
use enemy::crowd::Member;

/// What one SeqMob makes: the crowd object's place (script space), its yaw
/// (radians) and its members.
pub type Placement = ([f32; 3], f32, Vec<Member>);

/// The frames `actor`'s crowd stands, as [start, end) spans: from each
/// SeqMob made while it had none to the next SeqLeave on it.
pub fn spans(commands: &[Command], actor: i16) -> Vec<(f32, f32)> {
    let mut marks: Vec<(i16, bool)> = commands
        .iter()
        .filter_map(|c| match c {
            Command::Mob {
                frame, actor: a, ..
            } if *a == actor => Some((*frame, true)),
            Command::ActorLeave { frame, actor: a } if *a == actor => Some((*frame, false)),
            _ => None,
        })
        .collect();
    // A leave and a make on one frame: the leave first (FUN_1402d23b0
    // then finds no object and makes one).
    marks.sort_by_key(|&(f, make)| (f, make));
    let mut out = Vec::new();
    let mut since: Option<i16> = None;
    for (frame, make) in marks {
        match (make, since) {
            (true, None) => since = Some(frame),
            (false, Some(start)) => {
                out.push((f32::from(start), f32::from(frame)));
                since = None;
            }
            _ => {}
        }
    }
    if let Some(start) = since {
        out.push((f32::from(start), f32::INFINITY));
    }
    out
}

/// The span that holds `frame`, if one does.
pub fn span_at(spans: &[(f32, f32)], frame: f32) -> Option<usize> {
    spans.iter().position(|&(a, b)| (a..b).contains(&frame))
}

/// The crowd made for span `span`: its own placement, or the last one
/// drawn when the event names fewer (a SeqMob the loader did not find).
/// Its members start their kind's look (sprite group from its first
/// frame, 0xff, FUN_1404118e0), as `place_event` makes them.
pub fn made(placements: &[Placement], span: usize) -> Option<&Placement> {
    placements.get(span).or_else(|| placements.last())
}
