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
        assert_eq!(span_at(&s, 700.), Some(0));
        assert_eq!(span_at(&s, 758.), None);
        assert_eq!(span_at(&s, 7000.), Some(2));
        assert_eq!(span_at(&s, 1100.), Some(1));
        assert_eq!(span_at(&s, 900.), None);
    }

    #[test]
    fn a_crowd_made_again_takes_fresh_places_from_the_running_generator() {
        let mut rng = enemy::world::Lcg::default();
        let floor = Flat;
        let mut placements: Vec<Placement> = Vec::new();
        for _ in 0..2 {
            let members = enemy::crowd::place_event(
                &mut rng,
                enemy::crowd::SUB_N_MU060,
                [0., 1800., -12850.],
                [18000., 0., 11500.],
                60,
                &floor,
            );
            placements.push(([0., 1800., -12850.], 0., members));
        }
        let (a, b) = (&placements[0].2, &placements[1].2);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(b).any(|(x, y)| x.position != y.position));
        // Every make starts its members' first look.
        assert!(
            b.iter()
                .all(|m| m.sprite == m.kind.group && m.frame == 0xff)
        );
        assert!(std::ptr::eq(made(&placements, 1).unwrap(), &placements[1]));
        assert!(std::ptr::eq(made(&placements, 5).unwrap(), &placements[1]));
        assert!(made(&[], 0).is_none());
    }

    struct Flat;
    impl enemy::crowd::Floor for Flat {
        fn floor(&self, from: [f32; 3], _: [f32; 3], _: u32) -> Option<[f32; 3]> {
            Some([from[0], 0., from[2]])
        }
    }
}
