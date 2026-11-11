//! The vehicle's side of the ride: Sora's deck in sheet mode 0xb and what B_EX270_SIDECAR's
//! script (objentry 0x841) does with the commands. The script parts are rules read from the
//! listing (word numbers given), not a VM; damage comes from the installed ATKP rows.

/// FUN_1404060e0 case 0xb (only while objentry 0x841 lives, FUN_1403ba720): rows with the
/// machine as owner (FUN_1403bee60) except Attack. (command id, slot byte).
/// Slot bytes 2/3/4 = Triangle/Square/Cross elsewhere; 1 [I] = Circle.
pub const DECK: [(u16, u8); 3] = [(0x26a, 1), (0x269, 3), (0x001, 4)];
pub const CMD_LASER: u16 = 617; // 0x269, message eh 0x4951 "Laser"
pub const CMD_DRAIN: u16 = 618; // 0x26a, message eh 0x4952 "Drain"
pub const CMD_MEGALASER: u16 = 655; // 0x28f, reaction "Megalaser", offered on record 1
/// TR11 words 39 / 77: a Laser or Drain needs 30 frames since the last one.
pub const COOLDOWN: f32 = 30.0;
/// Words 2149 / 2163: the Megalaser's aim holds 60 frames, then sweeps.
pub const BEAM_AIM_HOLD: f32 = 60.0;
pub const BEAM_SWEEP: f32 = 0.003636;
/// `teamwork_alloc(50, 48)` (B_EX270_SIDECAR word 5252, EH_G_EX290 word
/// 4894): the block both scripts call `W0`. +32 is 1 while the Drain's
/// effect 6 lives (words 1635..1655); +36 is set by an enemy shot the Drain
/// took (EH_G_EX290 words 4385..4394), which the vehicle clears (word 2808).
pub const SHARED_KEY: i32 = 50;
pub const SHARED_BYTES: u32 = 48;
pub const DRAIN_FLAG: u32 = 32;
/// +16: the vehicle's own object reference (word 5263 copies it there).
pub const VEHICLE_REF: u32 = 16;
pub const ABSORBED_FLAG: u32 = 36;
/// The Drain's effect 6 (`obj_effect_start_bind(vehicle, 6)`, word 1617)
/// runs 78 frames in the room's effect VM [I: stepped once from the
/// installed b_ex270 PAX, not timed in the original].
pub const DRAIN_LIFE: f32 = 78.0;
/// The Laser's searcher (word 393: `target_search` type 3, 500..5000).
pub const SEARCH_RANGE: (f32, f32) = (500.0, 5000.0);

/// ATKP rows (installed 00battle.bin, `atkp` v6): (id, power, element, reaction, interval).
pub const ATK_LASER_SHOT: (u16, u16, u8, u8, u8) = (1342, 100, 5, 4, 0);
pub const ATK_MEGALASER_BEAM: (u16, u16, u8, u8, u8) = (1709, 65, 5, 11, 6);
pub const ATK_MEGALASER_CORE: (u16, u16, u8, u8, u8) = (1711, 100, 5, 11, 6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Laser,
    Drain,
    Megalaser,
    Other(u16),
}

impl Command {
    pub fn from_id(id: u16) -> Command {
        match id {
            CMD_LASER => Command::Laser,
            CMD_DRAIN => Command::Drain,
            CMD_MEGALASER => Command::Megalaser,
            o => Command::Other(o),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SidecarEvent {
    /// Word 153: Riku (friend 0) plays motion 152; a volley of 3 shots starts.
    LaserVolley,
    /// One shot leaves (word 522 -> thread 559). `yaw_jitter` is the random_range(-pi/4, pi/4)
    /// the host must draw; direction = roty(-player_dir, jitter).
    ShotFired { yaw_jitter_range: (f32, f32) },
    /// Word 1552: Riku plays motion 153, effect 6 on the machine; the drain flag (W0+32) is
    /// 1 until that effect ends.
    DrainStart,
    /// Word 1657: Sora and Riku hooked (capture 252, 180 frames, capture 253), beams fire.
    MegalaserStart,
    /// Beam attacks exist (from beam frame 10 until 180).
    BeamAttack { active: bool },
    /// L2536: mission gauge 0 set to 0.0 after the Megalaser.
    GaugeReset,
    /// Word 2606: command_override(record 1, 655) while the gauge is full and the shot is armed.
    OfferMegalaser,
    /// Word 2618: trap_mission_information(19601 = 0x4c91 "Energy charged!..."), once per fill.
    EnergyCharged,
}

/// B_EX270_SIDECAR's block fields the rules use.
#[derive(Debug, Clone)]
pub struct Sidecar {
    /// W16+32 / W16+36: frames since the last Laser / Drain (added each OBJ_MAIN frame).
    /// [U] initial value; 0 assumed.
    pub laser_t: f32,
    pub drain_t: f32,
    /// W16+44: Megalaser armed (1 at init and after the gauge empties). W16+48: message shown.
    pub armed: bool,
    pub told: bool,
    /// Volley state (word 276 loop: 3 shots, 8 frames apart).
    volley_left: u8,
    volley_wait: f32,
    /// Megalaser beam clock (word 2273 loop, 0..180), None when idle.
    beam_t: Option<f32>,
    beam_attack: bool,
}

impl Default for Sidecar {
    fn default() -> Self {
        Sidecar {
            laser_t: 0.0,
            drain_t: 0.0,
            armed: true,
            told: false,
            volley_left: 0,
            volley_wait: 0.0,
            beam_t: None,
            beam_attack: false,
        }
    }
}

impl Sidecar {
    /// TR11 (word 22): a deck row taken by the player arrives here.
    pub fn command(&mut self, id: u16) -> Vec<SidecarEvent> {
        let mut ev = Vec::new();
        match Command::from_id(id) {
            Command::Laser if COOLDOWN <= self.laser_t => {
                self.laser_t = 0.0;
                self.volley_left = 3;
                self.volley_wait = 0.0;
                ev.push(SidecarEvent::LaserVolley);
            }
            Command::Drain if COOLDOWN <= self.drain_t => {
                self.drain_t = 0.0;
                ev.push(SidecarEvent::DrainStart);
            }
            Command::Megalaser => {
                self.armed = false;
                self.beam_t = Some(0.0);
                ev.push(SidecarEvent::MegalaserStart);
            }
            _ => {}
        }
        ev
    }

    /// OBJ_MAIN frame (words 2561..2731) plus the volley and beam threads.
    /// `gauge_ratio` = trap_mission_get_gauge_ratio(0).
    pub fn step(&mut self, gauge_ratio: f32, frametime: f32) -> Vec<SidecarEvent> {
        let mut ev = Vec::new();
        if 1.0 <= gauge_ratio {
            if self.armed {
                ev.push(SidecarEvent::OfferMegalaser);
            }
            if !self.told {
                ev.push(SidecarEvent::EnergyCharged);
                self.told = true;
            }
        } else {
            self.armed = true;
            self.told = false;
        }
        if self.volley_left > 0 {
            if self.volley_wait <= 0.0 {
                ev.push(SidecarEvent::ShotFired {
                    yaw_jitter_range: (-std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4),
                });
                self.volley_left -= 1;
                self.volley_wait = 8.0;
            } else {
                self.volley_wait -= frametime;
            }
        }
        if let Some(t) = self.beam_t {
            let want = (10.0..180.0).contains(&t);
            if want != self.beam_attack {
                self.beam_attack = want;
                ev.push(SidecarEvent::BeamAttack { active: want });
            }
            let t = t + frametime;
            if 180.0 <= t {
                self.beam_t = None;
                if self.beam_attack {
                    self.beam_attack = false;
                    ev.push(SidecarEvent::BeamAttack { active: false });
                }
                ev.push(SidecarEvent::GaugeReset);
            } else {
                self.beam_t = Some(t);
            }
        }
        self.laser_t += frametime;
        self.drain_t += frametime;
        ev
    }

    /// Words 2375..2461 (`trap_attack_set_line`): one beam's two lines from
    /// its position along its direction, as (from, to, radius, attack): the
    /// core 0..2000 (radius 300, attack 1711) and the long line
    /// 10000..35000 (radius 1000, attack 1709).
    pub fn beam_lines(pos: [f32; 3], dir: [f32; 3]) -> [([f32; 3], [f32; 3], f32, u16); 2] {
        let at = |k: f32| {
            [
                pos[0] + dir[0] * k,
                pos[1] + dir[1] * k,
                pos[2] + dir[2] * k,
            ]
        };
        [
            (pos, at(2000.0), 300.0, ATK_MEGALASER_CORE.0),
            (at(10000.0), at(35000.0), 1000.0, ATK_MEGALASER_BEAM.0),
        ]
    }

    /// The Megalaser's two beams while their attacks exist (beam frames
    /// 10..180): each beam's turn about Y from Sora's facing. Words
    /// 2141..2188: the aim loop holds both at 0 for 60 frames, then turns the
    /// first by +0.003636 and the second by -0.003636 a frame.
    pub fn beam_turns(&self) -> Option<[f32; 2]> {
        let t = self.beam_t?;
        if !self.beam_attack {
            return None;
        }
        let a = (t - BEAM_AIM_HOLD).max(0.0) * BEAM_SWEEP;
        Some([a, -a])
    }
}

/// One Laser shot (thread word 559 -> 609 / 893): speed 25, after 10 frames +3 per frame,
/// sphere attack 1342 radius 150, ends on a hit or at 90 frames (effect fades over 30).
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub pos: [f32; 3],
    pub dir: [f32; 3],
    pub speed: f32,
    pub age: f32,
    pub ended: bool,
    /// Homing turn limit: starts 0 (word 665), +0.05236 per frame while age <= 6, max 0.523599.
    pub turn: f32,
}

impl Shot {
    pub const RADIUS: f32 = 150.0;
    pub fn new(pos: [f32; 3], dir: [f32; 3]) -> Shot {
        Shot {
            pos,
            dir,
            speed: 25.0,
            age: 0.0,
            ended: false,
            turn: 0.0,
        }
    }

    /// One frame. `to_target` = unit vector to the target or None; `hit` = trap_attack_is_hit.
    /// Returns true on the frame the shot ends. [I] trap_vector_homing turns `dir` toward
    /// `to_target` by at most `turn` radians.
    pub fn step(&mut self, to_target: Option<[f32; 3]>, hit: bool, ft: f32) -> bool {
        if let Some(t) = to_target {
            if self.age <= 6.0 {
                self.turn = (self.turn + 0.05236 * ft).clamp(0.0, std::f32::consts::FRAC_PI_6);
            }
            self.dir = turn_toward(self.dir, t, self.turn);
        }
        self.pos = [0, 1, 2].map(|i| self.pos[i] + self.dir[i] * self.speed);
        if !self.ended {
            if 10.0 <= self.age {
                self.speed += 3.0 * ft;
            }
        } else {
            self.speed = 0.0;
        }
        self.age += ft;
        if !self.ended && (hit || 90.0 <= self.age) {
            self.ended = true;
            return true;
        }
        false
    }
}

fn turn_toward(d: [f32; 3], t: [f32; 3], max: f32) -> [f32; 3] {
    let dot = (d[0] * t[0] + d[1] * t[1] + d[2] * t[2]).clamp(-1.0, 1.0);
    let ang = dot.acos();
    if ang <= max || ang == 0.0 {
        return t;
    }
    let k = max / ang;
    let v = [0, 1, 2].map(|i| d[i] + (t[i] - d[i]) * k);
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l == 0.0 { d } else { v.map(|c| c / l) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laser_cooldown_and_volley() {
        let mut s = Sidecar::default();
        assert!(s.command(CMD_LASER).is_empty());
        for _ in 0..30 {
            s.step(0.0, 1.0);
        }
        assert_eq!(s.command(CMD_LASER), vec![SidecarEvent::LaserVolley]);
        let mut shots = 0;
        for _ in 0..30 {
            shots += s
                .step(0.0, 1.0)
                .iter()
                .filter(|e| matches!(e, SidecarEvent::ShotFired { .. }))
                .count();
        }
        assert_eq!(shots, 3);
    }

    #[test]
    fn megalaser_cycle() {
        let mut s = Sidecar::default();
        let ev = s.step(1.0, 1.0);
        assert!(
            ev.contains(&SidecarEvent::OfferMegalaser) && ev.contains(&SidecarEvent::EnergyCharged)
        );
        s.command(CMD_MEGALASER);
        assert!(!s.step(1.0, 1.0).contains(&SidecarEvent::OfferMegalaser));
        let mut reset = false;
        for _ in 0..200 {
            reset |= s.step(1.0, 1.0).contains(&SidecarEvent::GaugeReset);
        }
        assert!(reset);
        s.step(0.0, 1.0);
        assert!(s.armed);
        let l = Sidecar::beam_lines([0.; 3], [0., 0., 1.]);
        assert_eq!((l[1].0, l[1].1), ([0., 0., 10000.], [0., 0., 35000.]));
        assert_eq!(l[0].1, [0., 0., 2000.]);
    }

    #[test]
    fn beams_hold_then_sweep_apart() {
        let mut s = Sidecar::default();
        s.command(CMD_MEGALASER);
        assert_eq!(s.beam_turns(), None);
        for _ in 0..11 {
            s.step(1.0, 1.0);
        }
        assert_eq!(s.beam_turns(), Some([0.0, 0.0]));
        for _ in 0..60 {
            s.step(1.0, 1.0);
        }
        let [a, b] = s.beam_turns().unwrap();
        assert!((a - 11.0 * BEAM_SWEEP).abs() < 1e-5 && (a + b).abs() < 1e-6);
        for _ in 0..200 {
            s.step(1.0, 1.0);
        }
        assert_eq!(s.beam_turns(), None);
    }

    #[test]
    fn shot_speeds_up_and_expires() {
        let mut sh = Shot::new([0.; 3], [1., 0., 0.]);
        let mut ended_at = 0;
        for f in 0..100 {
            if sh.step(None, false, 1.0) {
                ended_at = f;
                break;
            }
        }
        assert_eq!(ended_at, 89);
        assert!(sh.speed > 25.0 + 3.0 * 79.0);
    }
}
