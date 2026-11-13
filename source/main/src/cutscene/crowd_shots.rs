//! When an event crowd is on the stage. SeqMob (0x4F, FUN_1402d23b0) makes
//! the crowd's object only while the actor has none, and SeqLeave (0x1A) on
//! the crowd's actor takes it away, so each SeqMob after a SeqLeave makes a
//! new crowd. mu09 event 118 shows its townspeople this way in eleven shots:
//! each SeqMob falls on a camera cut and each SeqLeave on the next cut.
//!
//! [I] A new crowd draws fresh cells in the exe (FUN_140412820's generator);
//! here the members placed at load stand again with their first look (their
//! kind's sprite group from its first frame), so the places repeat.
use data::event_script::Command;
use enemy::crowd::Member;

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

/// Whether one of the spans holds `frame`.
pub fn standing(spans: &[(f32, f32)], frame: f32) -> bool {
    spans.iter().any(|&(a, b)| (a..b).contains(&frame))
}

/// A new crowd's members: each takes its kind's sprite group again from a
/// first frame the draw picks (0xff, FUN_1404118e0).
pub fn renew(members: &mut [Member]) {
    for m in members {
        m.sprite = m.kind.group;
        m.frame = 0xff;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mob(frame: i16, actor: i16) -> Command {
        Command::Mob {
            frame,
            actor,
            position: [0.; 3],
            param: 1,
            area: [0.; 3],
            yaw: 0.,
        }
    }

    #[test]
    fn each_make_stands_until_the_next_leave_and_a_second_make_waits_for_one() {
        let commands = [
            mob(696, 19),
            Command::ActorLeave {
                frame: 758,
                actor: 19,
            },
            mob(1042, 19),
            mob(1050, 19),
            Command::ActorLeave {
                frame: 1124,
                actor: 7,
            },
            Command::ActorLeave {
                frame: 1124,
                actor: 19,
            },
            mob(6422, 19),
        ];
        let s = spans(&commands, 19);
        assert_eq!(
            s,
            vec![(696., 758.), (1042., 1124.), (6422., f32::INFINITY)]
        );
        assert!(standing(&s, 700.) && !standing(&s, 758.) && !standing(&s, 900.));
        assert!(standing(&s, 7000.));
    }
}
