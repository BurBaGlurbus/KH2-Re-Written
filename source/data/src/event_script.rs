//! Event (cutscene) scripts: ARD BAR entries of type 22. A script is a run of
//! `[u16 size][u16 opcode][payload]` records ended by a zero size. Record
//! layouts follow the opcodes the PC event player reads; opcodes this crate
//! does not decode are kept as raw payloads.
use std::io;

/// One camera channel key: interpolation code (top 3 bits of the flag word),
/// key time (low 29 bits, sign-extended), value and Hermite tangents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraKey {
    pub interpolation: u8,
    pub time: i32,
    pub value: f32,
    pub tangent_in: f32,
    pub tangent_out: f32,
}

/// Opcode 0x13: eight key channels — eye x/y/z, target x/y/z, roll, fov.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraData {
    pub id: i16,
    pub channels: [Vec<CameraKey>; 8],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub frame: i16,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    Actor {
        object: u16,
        actor: i16,
        name: String,
    },
    Motion {
        object: u16,
        actor: i16,
        delete: i16,
        name: String,
    },
    Audio(String),
    Effect {
        id: i16,
        name: String,
    },
    /// 0x3E (FUN_1402dae90): a 2D layout preloaded for SeqLayout (0x3D).
    Layout(String),
    Other {
        opcode: u16,
        payload: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// 0x00
    Project {
        memory: u32,
        version: u8,
        camera_type: u8,
        name: String,
    },
    /// 0x01
    Actor {
        object: u16,
        actor: i16,
        name: String,
    },
    /// 0x02
    ActorPosition {
        sub: i16,
        field_02: i16,
        position: [f32; 3],
        rotation: [f32; 3],
        scale: f32,
        actor: i16,
        frame: i16,
    },
    /// 0x03
    Map {
        world: String,
        place: i16,
    },
    /// 0x06
    Camera {
        camera: i16,
        start: i16,
        end: i16,
        field_06: i16,
    },
    /// 0x08
    EndFrame {
        frame: i16,
        field_02: i16,
    },
    /// 0x09
    Effect {
        start: i16,
        loop_frame: i16,
        effect: i16,
        pax: i16,
        pax_entry: i16,
        end_type: i16,
        fade: i16,
    },
    /// 0x0A
    AttachEffect {
        start: i16,
        end: i16,
        attach: i16,
        actor: i16,
        bone: i16,
        pax_entry: i16,
        kind: i16,
    },
    /// 0x0D
    Part {
        start: i16,
        end: i16,
        actor: i16,
        parts: Vec<i16>,
    },
    /// 0x0F
    Setup,
    /// 0x16 BgGrupe (FUN_1402daa70): shows or hides map background group
    /// `group` (a bit of the area's group mask) at `frame`.
    BgGroup {
        frame: i16,
        group: u8,
        show: bool,
    },
    /// 0x10
    Start {
        fade_in: i16,
        field_02: i16,
    },
    /// 0x12
    Fade {
        frame: i16,
        duration: i16,
        kind: i16,
    },
    /// 0x13
    CameraData(CameraData),
    /// 0x15
    Subtitle {
        frame: i16,
        slot: i16,
        message: u16,
        hide: i16,
    },
    /// 0x17
    Blur {
        frame: i16,
        switch: u8,
        alpha: u8,
        rotation: f32,
        x: i16,
        y: i16,
        rotation_frames: i16,
        field_0e: i16,
    },
    /// 0x19
    TextureAnimation {
        frame: i16,
        actor: i16,
        number: i16,
        flag: u8,
        field_07: u8,
    },
    /// 0x1A
    ActorLeave {
        frame: i16,
        actor: i16,
    },
    /// 0x22
    WideMask {
        frame: i16,
        flag: i16,
    },
    /// 0x23
    Voices(Vec<Voice>),
    /// 0x24
    Loads {
        start: i16,
        end: i16,
        field_06: i16,
        loads: Vec<Load>,
    },
    /// 0x2A
    SoundData {
        put: i16,
        bank: i16,
        wave: i16,
    },
    /// 0x2B
    PlaySound {
        put: i16,
        kind: i16,
        number: i32,
        frame: i16,
        field_0a: i16,
    },
    /// 0x2C
    Animation {
        start: i16,
        end: i16,
        motion_start: i16,
        loop_start: i16,
        loop_end: i16,
        actor: i16,
        blend: i16,
        name: String,
    },
    /// 0x2E
    PlayBgm {
        frame: i16,
        volume_continue: i16,
        volume_start: u8,
        volume_end: u8,
        fade: u8,
        bank: u8,
    },
    /// 0x2F
    ReadBgm {
        put: i16,
        bgm: i16,
    },
    /// 0x30
    SetBgm {
        frame: i16,
        bank: i16,
        bgm: i16,
    },
    /// 0x3F
    StopEffect {
        frame: i16,
        put: i16,
    },
    /// 0x0B SeqKage (FUN_1402d0f50): the actor's shadow off, or on in the
    /// kind its model has (entity +0xb90; FUN_1403cd500).
    Shadow {
        frame: i16,
        actor: i16,
        on: bool,
    },
    /// 0x0C SeqBgcol (FUN_1402d09a0): the actor collides with the map
    /// (entity +0x120 bit 0 clear) or not; event actors start without.
    MapCollision {
        frame: i16,
        actor: i16,
        on: bool,
    },
    /// 0x0E SeqAlpha (FUN_1402d0780, per update FUN_1402d0380): the actor's
    /// alpha goes from `from` to `to` (0x80 opaque) over `frames`, linear on
    /// the integer event frame, and stays at `to` after.
    Alpha {
        frame: i16,
        from: u8,
        to: u8,
        frames: i16,
        actor: i16,
    },
    /// 0x14: no handler in either dispatcher; always 0 in the installed
    /// events.
    Separator(i16),
    /// 0x18 SeqFocus (FUN_1402da870): depth of field off, or on at
    /// `distance` (at least 15000; FUN_140172100).
    Focus {
        frame: i16,
        off: bool,
        flag: u8,
        distance: i32,
    },
    /// 0x1B SeqCrossFade (FUN_1402d3400 -> FUN_140163040): the picture of
    /// the moment fades out over the live scene in `frames` (bit 15 the mode).
    CrossFade {
        frame: i16,
        frames: u16,
        mode: bool,
    },
    /// 0x1C SeqIk (FUN_1402d0ed0): entity +0x120 bit 30 clear when on.
    Ik {
        frame: i16,
        actor: i16,
        on: bool,
    },
    /// 0x1D SplineData (loader FUN_1402d7090): percent of the path length
    /// (0..100) against time since the move starts, in camera key format.
    SplineKeys {
        id: i16,
        keys: Vec<CameraKey>,
    },
    /// 0x1E SplinePoints (loader FUN_1402d70d0): the path of spline `id`.
    SplinePoints {
        id: i16,
        /// 0 linear, 1 Bezier, 2 uniform cubic, 3 Catmull-Rom (FUN_1402d7120).
        curve: i16,
        length: f32,
        points: Vec<SplinePoint>,
    },
    /// 0x1F SeqSpline (FUN_1402d6f70, per update FUN_1402d7850): the actor
    /// rides spline `spline` from `start` to `end`. No frame gate: it is
    /// registered as soon as the player reaches it.
    Spline {
        actor: i16,
        start: u16,
        end: u16,
        spline: u16,
    },
    /// 0x20 SeqGameSpeed (FUN_1402d8f70): the game speed goes from the last
    /// one to `speed` over `ticks` (not doubled).
    GameSpeed {
        frame: u16,
        ticks: u16,
        speed: f32,
    },
    /// 0x21 TexFade (FUN_1402d1700): entity +0xaa4 from `from` to `to` over
    /// `duration` ticks.
    TextureFade {
        frame: i16,
        actor: i16,
        from: f32,
        to: f32,
        duration: f32,
    },
    /// 0x27 SetShake (FUN_1402da950 -> FUN_140528bc0): camera shake of
    /// +-amplitude/2 per axis for `frames`; envelope 0 flat, 1 triangle,
    /// 2 ramp up, 3 ramp down.
    Shake {
        frame: i16,
        amplitude: [i16; 3],
        frames: i16,
        envelope: i16,
    },
    /// 0x28 Scale (FUN_1402d1480): one scale axis (0 y, 1 z, 2 x) from
    /// `from` to `to` over `frames`.
    Scale {
        frame: i16,
        actor: i16,
        from: f32,
        to: f32,
        frames: i16,
        axis: i16,
    },
    /// 0x29 Turn (FUN_1402d17b0): the actor turns to yaw pi - `angle`
    /// (degrees) over `frames`, direction 0 increasing, 1 decreasing.
    Turn {
        frame: i16,
        actor: i16,
        direction: u16,
        frames: i16,
        angle: f32,
    },
    /// 0x2D SeqDialog (FUN_1402d0100): mode 0 opens window (`put`,
    /// `message`), kind 0 a balloon and 1 a tutorial; mode 1 closes it;
    /// mode 2 holds the event clock until the player has read it.
    Dialog {
        frame: i16,
        put: i16,
        message: i16,
        mode: i16,
        kind: i16,
    },
    /// 0x31 SeqObjCamera (FUN_1402d26f0; no installed event uses it).
    ObjectCamera {
        frame: i16,
        mode: i16,
    },
    /// 0x32 MusicalHeader (loader FUN_1402d9e50): Atlantica's beat length.
    MusicalHeader {
        beat: i16,
        field_02: i16,
    },
    /// 0x33 (FUN_1402da0b0): one of Atlantica's button prompts.
    MusicalInput {
        frame: i16,
        kind: i16,
        beats: i16,
        offset: i16,
        window: i16,
        value: i16,
        /// +0x10: the frame op 0x34 jumps to once this note was hit.
        jump: i16,
        actor: i16,
        bone: i16,
    },
    /// 0x34 (FUN_1402da070 -> FUN_1402cef50): a musical event jumps to
    /// `target` (or to the score's branch).
    Seek {
        frame: i16,
        target: i16,
    },
    /// 0x35 VibData (FUN_1402da350 -> FUN_14019b1d0): the pad's two motors,
    /// keys of (time in 30 Hz frames, strength 0..255).
    Vibration {
        frame: i16,
        motors: [Vec<(u32, u32)>; 2],
    },
    /// 0x36 Lookat (FUN_1402d0fd0): the head turns to (yaw, pitch) degrees
    /// over `frames`, or lets go.
    LookAt {
        frame: i16,
        actor: i16,
        yaw: f32,
        pitch: f32,
        frames: i16,
        release: bool,
    },
    /// 0x37 ShadowAlpha (FUN_1402d15d0): entity +0xb8c over `frames`.
    ShadowAlpha {
        frame: i16,
        actor: i16,
        from: u8,
        to: u8,
        frames: i16,
    },
    /// 0x3A SeqMirror (FUN_1402d11d0): the actor's scale axes negated.
    Mirror {
        frame: i16,
        actor: i16,
        axes: [bool; 3],
    },
    /// 0x3B (FUN_1402dac00; no installed event uses it): system screen 7.
    SystemScreen {
        frame: i16,
        value: i16,
    },
    /// 0x3C (FUN_1402dac90; no installed event uses it): entry `entry` of
    /// the caller's effect sequences, started (mode 0) or stopped.
    SequenceEffect {
        frame: i16,
        entry: i16,
        mode: i16,
    },
    /// 0x3D SeqLayout (FUN_1402daf40 / FUN_1402daf90): plays sequence
    /// `sequence` of a preloaded 2D layout; without a name, the last one.
    Layout {
        frame: i16,
        sequence: i16,
        name: Option<String>,
    },
    /// 0x40 CacheClear (FUN_1402d8de0): every actor leaves and memory is
    /// freed; the actors flagged in `keep` (by id) keep their models.
    CacheClear {
        frame: i16,
        keep: Vec<bool>,
    },
    /// 0x41 SeqObjPause (FUN_1402da910; no installed event uses it).
    ObjectPause {
        frame: i16,
        value: u8,
    },
    /// 0x42 SeqBgse (FUN_1402d8ba0): the map ambient sounds paused or
    /// resumed.
    MapSound {
        frame: i16,
        resume: bool,
    },
    /// 0x43 SeqGlow (FUN_1402da8d0): bloom on or off.
    Glow {
        frame: i16,
        off: bool,
    },
    /// 0x44 RunMovie (FUN_1402db1c0): plays `zmovie/<lang>/<name>.mp4`;
    /// the event clock follows the movie from load.
    Movie {
        frame: i16,
        name: String,
    },
    /// 0x45 (FUN_1402d24f0; no installed event uses it): the actor appears
    /// at the origin.
    Spawn {
        frame: i16,
        actor: i16,
    },
    /// 0x46 SeqCameraCollision (loader FUN_1402d34a0): the event camera
    /// collides with the map for the whole event.
    CameraCollision {
        frame: i16,
        mode: i16,
    },
    /// 0x47 SeqPosMove (FUN_1402d6ca0): the actor moves in a line from
    /// `from` to `to` over `frames`, turned to `rotation` (degrees).
    Move {
        actor: i16,
        frame: i16,
        from: [f32; 3],
        to: [f32; 3],
        rotation: [f32; 3],
        frames: u16,
        field_2e: i16,
    },
    /// 0x48 BlackFog (FUN_1402da4d0): black fog whose far distance goes
    /// from `from` to `to` over `frames`.
    BlackFog {
        frame: i16,
        frames: i16,
        from: f32,
        to: f32,
    },
    /// 0x49 Fog (FUN_1402da5d0 -> FUN_14016f980): fog colour, near distance
    /// and clamp.
    Fog {
        frame: i16,
        min: u8,
        max: u8,
        near: i32,
        colour: [u8; 3],
    },
    /// 0x4A (FUN_1402d34f0): the event camera rides the player object.
    FollowPlayer {
        frame: i16,
        stop: bool,
    },
    /// 0x4B SkyOff (FUN_1402da9e0): the sky models shown or hidden.
    Sky {
        frame: i16,
        on: bool,
    },
    /// 0x4C (loader FUN_1402d2780): camera damping for the whole event.
    CameraDamping,
    /// 0x4D SeqHideObject (FUN_1402da660): the map objects hidden or shown.
    MapObjects {
        frame: i16,
        show: bool,
    },
    /// 0x4E Light (loader FUN_1402d8520, per update FUN_1402d8420):
    /// per-actor three-light rigs over frame ranges.
    Lights(Vec<LightRig>),
    /// 0x4F SeqMob (FUN_1402d23b0): an actor spawned with its class crowd
    /// action (`param`, `area`).
    Mob {
        frame: i16,
        actor: i16,
        position: [f32; 3],
        param: i32,
        area: [f32; 3],
        yaw: f32,
    },
    /// 0x50 Countdown (FUN_1402db9f0; no installed event uses it).
    Countdown {
        frame: i16,
    },
    /// 0x51 Tag (FUN_1402dbd40): a call to the event caller (tag < 100) or
    /// one of the built-in tags 100, 101, 200.
    Tag {
        frame: i16,
        field_06: i16,
        tag: i32,
    },
    /// 0x52 WallClip (FUN_1402daac0): 0 hides map parts between the camera
    /// and its target.
    WallClip {
        frame: i16,
        value: i16,
    },
    /// 0x53 (FUN_1402d8210): the playing event voices fade out over
    /// `time` frames.
    VoiceFade {
        frame: i16,
        time: i16,
    },
    Other {
        opcode: u16,
        payload: Vec<u8>,
    },
}

/// One point of a 0x1E path (authoring space, y and z flipped like the
/// cameras).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplinePoint {
    pub position: [f32; 3],
    pub handle_a: [f32; 3],
    pub handle_b: [f32; 3],
    /// Path length from the first point to this one.
    pub distance: f32,
}

/// One entry of 0x4E: an actor's light rig over `start..end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightRig {
    pub actor: i16,
    pub start: i16,
    pub end: i16,
    pub flags: [u8; 2],
    pub data: [f32; 21],
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&e| e <= self.bytes.len())
            .ok_or_else(|| invalid("truncated event record"))?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }
    fn i16(&mut self) -> io::Result<i16> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> io::Result<i32> {
        Ok(self.u32()? as i32)
    }
    fn f32(&mut self) -> io::Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn vec3(&mut self) -> io::Result<[f32; 3]> {
        Ok([self.f32()?, self.f32()?, self.f32()?])
    }
    fn cstr(&mut self) -> io::Result<String> {
        let rest = &self.bytes[self.at.min(self.bytes.len())..];
        let len = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| invalid("unterminated event string"))?;
        let s = rest[..len].iter().map(|&b| b as char).collect();
        self.at += len + 1;
        Ok(s)
    }
}

fn camera_key(c: &mut Cursor) -> io::Result<CameraKey> {
    let flag = c.u32()?;
    Ok(CameraKey {
        interpolation: (flag >> 29) as u8,
        time: (((flag & 0x1fff_ffff) ^ 0x1000_0000) as i32) - 0x1000_0000,
        value: c.f32()?,
        tangent_in: c.f32()?,
        tangent_out: c.f32()?,
    })
}

fn load(opcode: u16, payload: &[u8]) -> io::Result<Load> {
    let mut c = Cursor {
        bytes: payload,
        at: 0,
    };
    Ok(match opcode {
        0x38 => Load::Actor {
            object: c.u16()?,
            actor: c.i16()?,
            name: c.cstr()?,
        },
        0x25 => Load::Motion {
            object: c.u16()?,
            actor: c.i16()?,
            delete: c.i16()?,
            name: c.cstr()?,
        },
        0x26 => Load::Audio(c.cstr()?),
        0x39 => Load::Effect {
            id: c.i16()?,
            name: c.cstr()?,
        },
        0x3e => Load::Layout(c.cstr()?),
        _ => Load::Other {
            opcode,
            payload: payload.to_vec(),
        },
    })
}

/// `record` is the payload after the 4-byte header; `size` the record size.
fn command(opcode: u16, record: &[u8]) -> io::Result<Command> {
    let mut c = Cursor {
        bytes: record,
        at: 0,
    };
    Ok(match opcode {
        0x00 => Command::Project {
            memory: c.u32()?,
            version: c.u8()?,
            camera_type: c.u8()?,
            name: c.cstr()?,
        },
        0x01 => Command::Actor {
            object: c.u16()?,
            actor: c.i16()?,
            name: c.cstr()?,
        },
        0x02 => Command::ActorPosition {
            sub: c.i16()?,
            field_02: c.i16()?,
            position: [c.f32()?, c.f32()?, c.f32()?],
            rotation: [c.f32()?, c.f32()?, c.f32()?],
            scale: c.f32()?,
            actor: c.i16()?,
            frame: c.i16()?,
        },
        0x03 => {
            let place = c.i16()?;
            Command::Map {
                world: c.cstr()?,
                place,
            }
        }
        0x06 => Command::Camera {
            camera: c.i16()?,
            start: c.i16()?,
            end: c.i16()?,
            field_06: c.i16()?,
        },
        0x08 => Command::EndFrame {
            frame: c.i16()?,
            field_02: c.i16()?,
        },
        0x09 => Command::Effect {
            start: c.i16()?,
            loop_frame: c.i16()?,
            effect: c.i16()?,
            pax: c.i16()?,
            pax_entry: c.i16()?,
            end_type: c.i16()?,
            fade: c.i16()?,
        },
        0x0a => Command::AttachEffect {
            start: c.i16()?,
            end: c.i16()?,
            attach: c.i16()?,
            actor: c.i16()?,
            bone: c.i16()?,
            pax_entry: c.i16()?,
            kind: c.i16()?,
        },
        0x0d => {
            let (start, end, actor) = (c.i16()?, c.i16()?, c.i16()?);
            let parts = record[6..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b))
                .collect();
            Command::Part {
                start,
                end,
                actor,
                parts,
            }
        }
        0x0f => Command::Setup,
        0x10 => Command::Start {
            fade_in: c.i16()?,
            field_02: c.i16()?,
        },
        0x12 => Command::Fade {
            frame: c.i16()?,
            duration: c.i16()?,
            kind: c.i16()?,
        },
        0x13 => {
            let id = c.i16()?;
            let mut headers = [(0usize, 0usize); 8];
            for h in &mut headers {
                let index = c.i16()?;
                let count = c.i16()?;
                if index < 0 || count < 0 {
                    return Err(invalid("negative camera channel range"));
                }
                *h = (index as usize, count as usize);
            }
            // Keys start 4-aligned in the record (record start is 4-aligned).
            c.at = (c.at + 4).div_ceil(4) * 4 - 4;
            let total = headers.iter().map(|(i, n)| i + n).max().unwrap_or(0);
            let keys = (0..total)
                .map(|_| camera_key(&mut c))
                .collect::<io::Result<Vec<_>>>()?;
            Command::CameraData(CameraData {
                id,
                channels: headers.map(|(i, n)| keys[i..i + n].to_vec()),
            })
        }
        0x15 => Command::Subtitle {
            frame: c.i16()?,
            slot: c.i16()?,
            message: c.u16()?,
            hide: c.i16()?,
        },
        0x16 => Command::BgGroup {
            frame: c.i16()?,
            group: c.u8()?,
            show: c.u8()? != 0,
        },
        0x17 => Command::Blur {
            frame: c.i16()?,
            switch: c.u8()?,
            alpha: c.u8()?,
            rotation: c.f32()?,
            x: c.i16()?,
            y: c.i16()?,
            rotation_frames: c.i16()?,
            field_0e: c.i16()?,
        },
        0x19 => Command::TextureAnimation {
            frame: c.i16()?,
            actor: c.i16()?,
            number: c.i16()?,
            flag: c.u8()?,
            field_07: c.u8()?,
        },
        0x1a => Command::ActorLeave {
            frame: c.i16()?,
            actor: c.i16()?,
        },
        0x22 => Command::WideMask {
            frame: c.i16()?,
            flag: c.i16()?,
        },
        0x23 => {
            let count = c.u16()? as usize;
            c.u16()?;
            let mut voices = Vec::with_capacity(count);
            for i in 0..count {
                c.at = 4 + 0x20 * i;
                c.take(4)?;
                let frame = c.i16()?;
                c.u8()?;
                voices.push(Voice {
                    frame,
                    name: c.cstr()?,
                });
            }
            Command::Voices(voices)
        }
        0x24 => {
            let count = c.i16()?;
            let (start, end, field_06) = (c.i16()?, c.i16()?, c.i16()?);
            let mut loads = Vec::new();
            for _ in 0..count.max(0) {
                let at = c.at;
                let opcode = c.u16()?;
                let len = c.u16()? as usize;
                if len < 4 {
                    return Err(invalid("short event load record"));
                }
                c.at = at;
                let item = c.take(len)?;
                loads.push(load(opcode, &item[4..])?);
            }
            Command::Loads {
                start,
                end,
                field_06,
                loads,
            }
        }
        0x2a => Command::SoundData {
            put: c.i16()?,
            bank: c.i16()?,
            wave: c.i16()?,
        },
        0x2b => Command::PlaySound {
            put: c.i16()?,
            kind: c.i16()?,
            number: c.i32()?,
            frame: c.i16()?,
            field_0a: c.i16()?,
        },
        0x2c => Command::Animation {
            start: c.i16()?,
            end: c.i16()?,
            motion_start: c.i16()?,
            loop_start: c.i16()?,
            loop_end: c.i16()?,
            actor: c.i16()?,
            blend: c.i16()?,
            name: c.cstr()?,
        },
        0x2e => Command::PlayBgm {
            frame: c.i16()?,
            volume_continue: c.i16()?,
            volume_start: c.u8()?,
            volume_end: c.u8()?,
            fade: c.u8()?,
            bank: c.u8()?,
        },
        0x2f => Command::ReadBgm {
            put: c.i16()?,
            bgm: c.i16()?,
        },
        0x30 => Command::SetBgm {
            frame: c.i16()?,
            bank: c.i16()?,
            bgm: c.i16()?,
        },
        0x3f => Command::StopEffect {
            frame: c.i16()?,
            put: c.i16()?,
        },
        0x0b => {
            let frame = c.i16()?;
            c.i16()?;
            Command::Shadow {
                frame,
                actor: c.i16()?,
                on: c.i16()? != 0,
            }
        }
        0x0c => {
            let frame = c.i16()?;
            c.i16()?;
            Command::MapCollision {
                frame,
                actor: c.i16()?,
                on: c.i16()? != 0,
            }
        }
        0x0e => {
            let frame = c.i16()?;
            c.i16()?;
            Command::Alpha {
                frame,
                from: c.u8()?,
                to: c.u8()?,
                frames: c.i16()?,
                actor: c.i16()?,
            }
        }
        0x14 => Command::Separator(c.i16()?),
        0x18 => Command::Focus {
            frame: c.i16()?,
            off: c.u8()? != 0,
            flag: c.u8()?,
            distance: c.i32()?,
        },
        0x1b => {
            let frame = c.i16()?;
            let word = c.u16()?;
            Command::CrossFade {
                frame,
                frames: word & 0x7fff,
                mode: word & 0x8000 != 0,
            }
        }
        0x1c => {
            let frame = c.i16()?;
            c.i16()?;
            Command::Ik {
                frame,
                actor: c.i16()?,
                on: c.i16()? != 0,
            }
        }
        0x1d => {
            let id = c.i16()?;
            c.i16()?;
            let count = c.i16()?.max(0) as usize;
            c.i16()?;
            Command::SplineKeys {
                id,
                keys: (0..count)
                    .map(|_| camera_key(&mut c))
                    .collect::<io::Result<_>>()?,
            }
        }
        0x1e => {
            let id = c.i16()?;
            let count = c.i16()?.max(0) as usize;
            let curve = c.i16()?;
            c.i16()?;
            let length = c.f32()?;
            let mut points = Vec::with_capacity(count);
            for _ in 0..count {
                let position = c.vec3()?;
                let handle_a = c.vec3()?;
                let handle_b = c.vec3()?;
                points.push(SplinePoint {
                    position,
                    handle_a,
                    handle_b,
                    distance: c.f32()?,
                });
            }
            Command::SplinePoints {
                id,
                curve,
                length,
                points,
            }
        }
        0x1f => Command::Spline {
            actor: c.i16()?,
            start: c.u16()?,
            end: c.u16()?,
            spline: c.u16()?,
        },
        0x20 => Command::GameSpeed {
            frame: c.u16()?,
            ticks: c.u16()?,
            speed: c.f32()?,
        },
        0x21 => Command::TextureFade {
            frame: c.i16()?,
            actor: c.i16()?,
            from: c.f32()?,
            to: c.f32()?,
            duration: c.f32()?,
        },
        0x27 => Command::Shake {
            frame: c.i16()?,
            amplitude: [c.i16()?, c.i16()?, c.i16()?],
            frames: c.i16()?,
            envelope: c.i16()?,
        },
        0x28 => Command::Scale {
            frame: c.i16()?,
            actor: c.i16()?,
            from: c.f32()?,
            to: c.f32()?,
            frames: c.i16()?,
            axis: c.i16()?,
        },
        0x29 => Command::Turn {
            frame: c.i16()?,
            actor: c.i16()?,
            direction: c.u16()?,
            frames: c.i16()?,
            angle: c.f32()?,
        },
        0x2d => Command::Dialog {
            frame: c.i16()?,
            put: c.i16()?,
            message: c.i16()?,
            mode: c.i16()?,
            kind: c.i16()?,
        },
        0x31 => Command::ObjectCamera {
            frame: c.i16()?,
            mode: c.i16()?,
        },
        0x32 => Command::MusicalHeader {
            beat: c.i16()?,
            field_02: c.i16()?,
        },
        0x33 => Command::MusicalInput {
            frame: c.i16()?,
            kind: c.i16()?,
            beats: c.i16()?,
            offset: c.i16()?,
            window: c.i16()?,
            value: c.i16()?,
            jump: c.i16()?,
            actor: c.i16()?,
            bone: c.i16()?,
        },
        0x34 => Command::Seek {
            frame: c.i16()?,
            target: c.i16()?,
        },
        0x35 => {
            let frame = c.i16()?;
            c.i16()?;
            let block = &record[c.at..];
            if block.get(..4) != Some(b"VIBD".as_slice()) {
                return Err(invalid("vibration record without its VIBD block"));
            }
            let word = |at: usize| -> io::Result<u32> {
                block
                    .get(at..at + 4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .ok_or_else(|| invalid("truncated VIBD block"))
            };
            let motor = |n_at: usize| -> io::Result<Vec<(u32, u32)>> {
                let (count, offset) = (word(n_at)? as usize, word(n_at + 4)? as usize);
                (0..count)
                    .map(|k| Ok((word(offset + 8 * k)?, word(offset + 8 * k + 4)?)))
                    .collect()
            };
            Command::Vibration {
                frame,
                motors: [motor(8)?, motor(0x10)?],
            }
        }
        0x36 => Command::LookAt {
            frame: c.i16()?,
            actor: c.i16()?,
            yaw: c.f32()?,
            pitch: c.f32()?,
            frames: c.i16()?,
            release: c.i16()? != 0,
        },
        0x37 => Command::ShadowAlpha {
            frame: c.i16()?,
            actor: c.i16()?,
            from: c.u8()?,
            to: c.u8()?,
            frames: c.i16()?,
        },
        0x3a => Command::Mirror {
            frame: c.i16()?,
            actor: c.i16()?,
            axes: [c.i16()? != 0, c.i16()? != 0, c.i16()? != 0],
        },
        0x3b => Command::SystemScreen {
            frame: c.i16()?,
            value: c.i16()?,
        },
        0x3c => Command::SequenceEffect {
            frame: c.i16()?,
            entry: c.i16()?,
            mode: c.i16()?,
        },
        0x3d => {
            let (frame, sequence) = (c.i16()?, c.i16()?);
            // A record of 8 bytes reuses the name the last one built.
            let name = if record.len() > 4 {
                Some(c.cstr()?)
            } else {
                None
            };
            Command::Layout {
                frame,
                sequence,
                name,
            }
        }
        0x40 => {
            let frame = c.i16()?;
            Command::CacheClear {
                frame,
                keep: c.take(96)?.iter().map(|&b| b != 0).collect(),
            }
        }
        0x41 => Command::ObjectPause {
            frame: c.i16()?,
            value: c.u8()?,
        },
        0x42 => Command::MapSound {
            frame: c.i16()?,
            resume: c.u8()? != 0,
        },
        0x43 => Command::Glow {
            frame: c.i16()?,
            off: c.u8()? != 0,
        },
        0x44 => Command::Movie {
            frame: c.i16()?,
            name: c.cstr()?,
        },
        0x45 => Command::Spawn {
            frame: c.i16()?,
            actor: c.i16()?,
        },
        0x46 => Command::CameraCollision {
            frame: c.i16()?,
            mode: c.i16()?,
        },
        0x47 => {
            let (actor, frame) = (c.i16()?, c.i16()?);
            let from = c.vec3()?;
            let to = c.vec3()?;
            let rotation = c.vec3()?;
            Command::Move {
                actor,
                frame,
                from,
                to,
                rotation,
                frames: c.u16()?,
                field_2e: c.i16()?,
            }
        }
        0x48 => Command::BlackFog {
            frame: c.i16()?,
            frames: c.i16()?,
            from: c.f32()?,
            to: c.f32()?,
        },
        0x49 => Command::Fog {
            frame: c.i16()?,
            min: c.u8()?,
            max: c.u8()?,
            near: c.i32()?,
            colour: [c.u8()?, c.u8()?, c.u8()?],
        },
        0x4a => Command::FollowPlayer {
            frame: c.i16()?,
            stop: c.i16()? != 0,
        },
        0x4b => Command::Sky {
            frame: c.i16()?,
            on: c.i16()? != 0,
        },
        0x4c => Command::CameraDamping,
        0x4d => Command::MapObjects {
            frame: c.i16()?,
            show: c.i16()? != 0,
        },
        0x4e => {
            let count = c.i16()?.max(0) as usize;
            c.i16()?;
            let mut rigs = Vec::with_capacity(count);
            for _ in 0..count {
                let (actor, start, end) = (c.i16()?, c.i16()?, c.i16()?);
                let flags = [c.u8()?, c.u8()?];
                let mut data = [0f32; 21];
                for d in &mut data {
                    *d = c.f32()?;
                }
                rigs.push(LightRig {
                    actor,
                    start,
                    end,
                    flags,
                    data,
                });
            }
            Command::Lights(rigs)
        }
        0x4f => {
            let (frame, actor) = (c.i16()?, c.i16()?);
            let position = c.vec3()?;
            let param = c.i32()?;
            Command::Mob {
                frame,
                actor,
                position,
                param,
                area: c.vec3()?,
                yaw: c.f32()?,
            }
        }
        0x50 => Command::Countdown { frame: c.i16()? },
        0x51 => Command::Tag {
            frame: c.i16()?,
            field_06: c.i16()?,
            tag: c.i32()?,
        },
        0x52 => Command::WallClip {
            frame: c.i16()?,
            value: c.i16()?,
        },
        0x53 => Command::VoiceFade {
            frame: c.i16()?,
            time: c.i16()?,
        },
        _ => Command::Other {
            opcode,
            payload: record.to_vec(),
        },
    })
}

/// Decodes one event script.
pub fn read(bytes: &[u8]) -> io::Result<Vec<Command>> {
    let mut at = 0;
    let mut out = Vec::new();
    while at + 2 <= bytes.len() {
        let size = u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
        if size == 0 {
            return Ok(out);
        }
        if at + 4 > bytes.len() {
            break;
        }
        let opcode = u16::from_le_bytes([bytes[at + 2], bytes[at + 3]]);
        let record = bytes
            .get(at + 4..at + size)
            .filter(|_| size >= 4)
            .ok_or_else(|| invalid("event record exceeds script"))?;
        out.push(command(opcode, record)?);
        at += size;
    }
    Err(invalid("event script has no terminator"))
}

/// The type-22 entry named `name` in an ARD archive.
pub fn find_in_ard<'a>(ard: &'a [u8], name: &str) -> io::Result<&'a [u8]> {
    let table = crate::bar::read_bar(ard)?;
    let mut key = [0u8; 4];
    for (k, b) in key.iter_mut().zip(name.bytes()) {
        *k = b;
    }
    let entry = table
        .entries
        .iter()
        .find(|e| e.entry_type == 22 && e.name_bytes == key && e.offset > 0)
        .ok_or_else(|| invalid("event entry absent from ARD"))?;
    Ok(&ard[entry.offset as usize..entry.offset as usize + entry.size as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(opcode: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = ((payload.len() + 4) as u16).to_le_bytes().to_vec();
        out.extend(opcode.to_le_bytes());
        out.extend(payload);
        out
    }

    fn words(values: &[i16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn floats(values: &[f32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn one(opcode: u16, payload: &[u8]) -> Command {
        let mut script = record(opcode, payload);
        script.extend([0, 0]);
        read(&script).unwrap().remove(0)
    }

    #[test]
    fn decodes_moves_turns_and_fades() {
        let mut p = words(&[3, 120]);
        p.extend(floats(&[1., 2., 3., 4., 5., 6., 0., 90., 0.]));
        p.extend(words(&[30, 24]));
        assert_eq!(
            one(0x47, &p),
            Command::Move {
                actor: 3,
                frame: 120,
                from: [1., 2., 3.],
                to: [4., 5., 6.],
                rotation: [0., 90., 0.],
                frames: 30,
                field_2e: 24,
            }
        );
        let mut p = words(&[10, 2, 1, 15]);
        p.extend(floats(&[45.]));
        assert_eq!(
            one(0x29, &p),
            Command::Turn {
                frame: 10,
                actor: 2,
                direction: 1,
                frames: 15,
                angle: 45.
            }
        );
        let mut p = words(&[5, 0]);
        p.extend([0x00, 0x80]);
        p.extend(words(&[20, 4]));
        assert_eq!(
            one(0x0e, &p),
            Command::Alpha {
                frame: 5,
                from: 0,
                to: 0x80,
                frames: 20,
                actor: 4
            }
        );
        // The cross-fade's mode is the length word's top bit.
        assert_eq!(
            one(0x1b, &words(&[7, 0x8000u16 as i16 | 12])),
            Command::CrossFade {
                frame: 7,
                frames: 12,
                mode: true
            }
        );
    }

    #[test]
    fn decodes_a_spline_and_its_path() {
        let mut p = words(&[9, 0, 1, 0]);
        p.extend((1u32 << 29).to_le_bytes());
        p.extend(floats(&[100., 0., 0.]));
        let Command::SplineKeys { id, keys } = one(0x1d, &p) else {
            panic!()
        };
        assert_eq!((id, keys.len(), keys[0].value), (9, 1, 100.));
        let mut p = words(&[9, 2, 3, 0]);
        p.extend(floats(&[50.]));
        for k in 0..2 {
            let x = k as f32 * 50.;
            p.extend(floats(&[x, 0., 0., 0., 0., 0., 0., 0., 0., x]));
        }
        let Command::SplinePoints {
            id,
            curve,
            length,
            points,
        } = one(0x1e, &p)
        else {
            panic!()
        };
        assert_eq!((id, curve, length, points.len()), (9, 3, 50., 2));
        assert_eq!(points[1].position, [50., 0., 0.]);
        assert_eq!(points[1].distance, 50.);
    }

    #[test]
    fn decodes_vibration_keys_and_layout_names() {
        let mut p = words(&[4, 0]);
        let mut block = b"VIBD".to_vec();
        for w in [0x100u32, 1, 0x18, 1, 0x20] {
            block.extend(w.to_le_bytes());
        }
        for w in [10u32, 200, 20, 80] {
            block.extend(w.to_le_bytes());
        }
        p.extend(block);
        assert_eq!(
            one(0x35, &p),
            Command::Vibration {
                frame: 4,
                motors: [vec![(10, 200)], vec![(20, 80)]]
            }
        );
        let mut p = words(&[620, 1]);
        p.extend(b"al_107s_2\0\0\0");
        assert_eq!(
            one(0x3d, &p),
            Command::Layout {
                frame: 620,
                sequence: 1,
                name: Some("al_107s_2".into())
            }
        );
        assert_eq!(
            one(0x3d, &words(&[700, 2])),
            Command::Layout {
                frame: 700,
                sequence: 2,
                name: None
            }
        );
    }

    #[test]
    fn decodes_a_background_group_toggle() {
        let mut script = record(0x16, &[0x00, 0x00, 0x01, 0x01]);
        script.extend(record(0x16, &[0x2c, 0x01, 0x07, 0x00]));
        script.extend([0, 0]);
        assert_eq!(
            read(&script).unwrap(),
            vec![
                Command::BgGroup {
                    frame: 0,
                    group: 1,
                    show: true
                },
                Command::BgGroup {
                    frame: 300,
                    group: 7,
                    show: false
                }
            ]
        );
    }

    #[test]
    fn decodes_records_and_terminator() {
        let mut script = record(0x0f, &[]);
        script.extend(record(0x08, &[0x45, 0x04, 0x12, 0x00]));
        let mut anim = Vec::new();
        for v in [0i16, 152, 0, -1, -1, 3, 0] {
            anim.extend(v.to_le_bytes());
        }
        anim.extend(b"anm_tt/X\0\0");
        script.extend(record(0x2c, &anim));
        script.extend([0, 0]);
        let commands = read(&script).unwrap();
        assert_eq!(commands[0], Command::Setup);
        assert_eq!(
            commands[1],
            Command::EndFrame {
                frame: 1093,
                field_02: 18
            }
        );
        let Command::Animation {
            end, actor, name, ..
        } = &commands[2]
        else {
            panic!()
        };
        assert_eq!((*end, *actor, name.as_str()), (152, 3, "anm_tt/X"));
        assert!(read(&script[..script.len() - 2]).is_err());
    }

    #[test]
    fn camera_keys_split_flag_word() {
        let mut p = 7i16.to_le_bytes().to_vec();
        for ch in 0..8i16 {
            p.extend((ch.min(1)).to_le_bytes());
            p.extend(1i16.to_le_bytes());
        }
        p.extend([0, 0]); // align
        for (flag, value) in [(2u32 << 29, 1.5f32), ((1u32 << 29) | 0x1fff_fffc, -2.0)] {
            p.extend(flag.to_le_bytes());
            p.extend(value.to_le_bytes());
            p.extend(0f32.to_le_bytes());
            p.extend(0f32.to_le_bytes());
        }
        let mut script = record(0x13, &p);
        script.extend([0, 0]);
        let Command::CameraData(cam) = &read(&script).unwrap()[0] else {
            panic!()
        };
        assert_eq!(cam.id, 7);
        assert_eq!(cam.channels[0][0].interpolation, 2);
        assert_eq!(cam.channels[1][0].time, -4);
        assert_eq!(cam.channels[1][0].interpolation, 1);
    }
}
