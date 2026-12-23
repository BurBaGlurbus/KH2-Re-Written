//! dk::Sprite / dk::SpriteMessage as the menus use them: a SEQD player
//! with a queued group (+0x1d8), a parent chain (FUN_140300bd0: base =
//! parent context + offset + base; flags 0x200|0x400 inherit the parent's
//! context alpha), and an optional text drawn by FUN_14016ae30 in font 1
//! (sys). Sprites update and draw in ascending priority, then creation
//! order.
use crate::dialogue;
use crate::field_command_menu::Font;
use data::sprite_sequence::{Modifiers, Player, Quad, Sequence, color};

/// System font reference height and non-JP line spacing (command-spec
/// §5.3).
const FONT_REFERENCE: f32 = 18.;
const LINE_SPACING: f32 = 5.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Id(pub usize);

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub bytes: Vec<u8>,
    /// +0x208, PS2 0xAABBGGRR.
    pub colour: u32,
    /// +0x20c (the creation group's TextScale, else 15).
    pub size: f32,
    /// +0x214: 0 left, 1 right, 2 centred.
    pub align: u8,
    /// +0x200 / +0x204.
    pub offset: [f32; 2],
    /// Flag 0x10: add the group's (LightPositionX, TextPositionY).
    pub group_position: bool,
    /// Flag 4: colour from the animation; flag 8: keep +0x208's RGB.
    pub anim_colour: bool,
    pub keep_rgb: bool,
    /// Line spacing override (else the group's UiPadding).
    pub extra: Option<f32>,
}

impl Text {
    /// FUN_14016aa50's defaults: flags 4|8|0x10, colour 0x80e5e5e5, left.
    pub fn new(bytes: Vec<u8>, size: f32) -> Self {
        Self {
            bytes,
            colour: 0x80e5e5e5,
            size,
            align: 0,
            offset: [0.; 2],
            group_position: true,
            anim_colour: true,
            keep_rgb: true,
            extra: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Sprite {
    pub prio: u32,
    /// Index of the art sheet the caller binds.
    pub sheet: usize,
    pub player: Player,
    pub queued: Option<usize>,
    pub base: [f32; 2],
    pub offset: [f32; 2],
    pub parent: Option<Id>,
    /// Flags 0x200|0x400: multiplier (1, 1, 1, parent context alpha).
    pub inherit_alpha: bool,
    /// Tz::MenuItem rows die with their parent (FUN_1402f76b0).
    pub die_with_parent: bool,
    pub multiplier: [f32; 4],
    pub text: Option<Text>,
    /// A draw callback's text (+0x220, e.g. the stock list's "×N" count,
    /// FUN_14034e330), laid out like `text` after it.
    pub after: Option<Text>,
    /// Flag 2 (FUN_140166bd0 by tag): updated but not drawn.
    pub hidden: bool,
    pub dead: bool,
    /// Set by a close: the sprite dies when its play-once group ends.
    pub die_when_done: bool,
    /// Player scale multipliers (+0x178 / +0x17c; gauge fills).
    pub scale: [f32; 2],
    /// The player's child context and colour as last found (FUN_140192be0
    /// keeps them while no IsActive animation runs).
    pub ctx: [f32; 2],
    pub ctx_color: [f32; 4],
    /// An extra Z turn (the player's +0x174, FUN_140193820).
    pub rotation: f32,
}

impl Sprite {
    fn refresh(&mut self, seq: &Sequence) {
        let m = Modifiers::default();
        if let Some(c) = seq.child_context(&self.player, &m) {
            self.ctx = c;
        }
        if let Some(c) = seq
            .context_color(&self.player, &m)
            .or_else(|| seq.current_color(&self.player))
        {
            self.ctx_color = c;
        }
    }
}

#[derive(Default)]
pub struct Sprites {
    pub list: Vec<Sprite>,
}

/// What one draw item samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Art(usize),
    Font,
    /// The font image's `icon` plane (inline 0x09 icons).
    Icon,
}

/// Splits encoded text into lines at 0x02 and drops other control codes
/// with their parameters (0x01 stays: it is a narrow space).
pub fn lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![Vec::new()];
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0x02 {
            out.push(Vec::new());
            i += 1;
        } else if b == 0x01 || b >= 0x20 {
            out.last_mut().unwrap().push(b);
            i += 1;
        } else {
            i += dialogue::code_length(b).max(1);
        }
    }
    out
}

impl Sprites {
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        &mut self,
        seq: &Sequence,
        prio: u32,
        sheet: usize,
        group: usize,
        queued: Option<usize>,
        text: Option<Text>,
    ) -> Id {
        self.list.push(Sprite {
            prio,
            sheet,
            player: Player::new(seq, group),
            queued,
            base: [0.; 2],
            offset: [0.; 2],
            parent: None,
            inherit_alpha: false,
            die_with_parent: false,
            multiplier: [1.; 4],
            text,
            after: None,
            hidden: false,
            dead: false,
            die_when_done: false,
            scale: [1.; 2],
            ctx: [0.; 2],
            ctx_color: [1.; 4],
            rotation: 0.,
        });
        let id = Id(self.list.len() - 1);
        self.list[id.0].refresh(seq);
        id
    }

    pub fn get(&self, id: Id) -> &Sprite {
        &self.list[id.0]
    }

    pub fn get_mut(&mut self, id: Id) -> &mut Sprite {
        &mut self.list[id.0]
    }

    /// FUN_140300bd0.
    pub fn attach(&mut self, child: Id, parent: Id) {
        let s = self.get_mut(child);
        s.parent = Some(parent);
        s.inherit_alpha = true;
    }

    /// Restart on `group` with `queued` next.
    pub fn set(&mut self, seq: &Sequence, id: Id, group: usize, queued: Option<usize>) {
        let s = self.get_mut(id);
        s.player = Player::new(seq, group);
        s.queued = queued;
        s.die_when_done = false;
        s.refresh(seq);
    }

    /// Plays a close group, then dies (FUN_140300c50(·, group) with no
    /// follow-up).
    pub fn close(&mut self, seq: &Sequence, id: Id, group: usize) {
        self.set(seq, id, group, None);
        self.get_mut(id).die_when_done = true;
    }

    pub fn kill(&mut self, id: Id) {
        self.get_mut(id).dead = true;
    }

    pub fn alive(&self, id: Id) -> bool {
        !self.get(id).dead
    }

    /// Settled in a play-once group with nothing queued.
    pub fn done(&self, id: Id) -> bool {
        let s = self.get(id);
        s.dead || (s.player.finished() && s.queued.is_none())
    }

    /// The live sprites, lowest priority first. (A dead one keeps its place
    /// in the list, its number being its index, and a menu that remakes its
    /// rows leaves hundreds of them.)
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.list.len())
            .filter(|&i| !self.list[i].dead)
            .collect();
        order.sort_by_key(|&i| self.list[i].prio);
        order
    }

    /// One frame for every live sprite.
    pub fn update(&mut self, seq: &Sequence) {
        for i in self.order() {
            let parent_dead = self.list[i].parent.is_some_and(|p| self.list[p.0].dead);
            let s = &mut self.list[i];
            if s.dead {
                continue;
            }
            if s.die_with_parent && parent_dead {
                s.dead = true;
                continue;
            }
            s.player.update(seq, 1.);
            if seq.groups[s.player.group].play_count != 0 && s.player.finished() {
                if let Some(next) = s.queued.take() {
                    s.player = Player::new(seq, next);
                    s.player.update(seq, 1.);
                } else if s.die_when_done {
                    s.dead = true;
                }
            }
            s.refresh(seq);
        }
    }

    fn modifiers(&self, i: usize) -> Modifiers {
        let s = &self.list[i];
        let mut m = Modifiers {
            color: s.multiplier,
            scale_x: s.scale[0],
            scale_y: s.scale[1],
            rotation: s.rotation,
            ..Modifiers::default()
        };
        if s.inherit_alpha
            && let Some(p) = s.parent
        {
            let pm = self.modifiers(p.0);
            let a = self.list[p.0].ctx_color[3] * pm.color[3];
            m.color = [s.multiplier[0], s.multiplier[1], s.multiplier[2], a];
        }
        m
    }

    /// The alpha a child attached to `id` (flags 0x200|0x400) draws with.
    pub fn child_alpha(&self, id: Id) -> f32 {
        self.list[id.0].ctx_color[3] * self.modifiers(id.0).color[3]
    }

    /// Resolved base (FUN_14016abf0): the parent's context + offset + base.
    pub fn resolved_base(&self, id: Id) -> [f32; 2] {
        let s = self.get(id);
        match s.parent {
            Some(p) => {
                let pb = self.resolved_base(p);
                let ps = self.get(p);
                [
                    pb[0] + ps.offset[0] + ps.ctx[0],
                    pb[1] + ps.offset[1] + ps.ctx[1],
                ]
            }
            None => s.base,
        }
    }

    /// Where this sprite's children sit (its context in screen space).
    pub fn context(&self, id: Id) -> [f32; 2] {
        let b = self.resolved_base(id);
        let s = self.get(id);
        [b[0] + s.offset[0] + s.ctx[0], b[1] + s.offset[1] + s.ctx[1]]
    }

    /// The draw list: art, then text, per sprite in priority order.
    pub fn draw(&self, seq: &Sequence, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        self.draw_where(seq, font, |_| true)
    }

    /// `draw` for the sprites whose priority passes `keep`.
    pub fn draw_where(
        &self,
        seq: &Sequence,
        font: &Font,
        keep: impl Fn(u32) -> bool,
    ) -> Vec<(Sheet, Vec<Quad>)> {
        self.draw_own(seq, font, keep, |_| None)
    }

    /// `draw_where`, with a sheet of their own for some sprites: `own`
    /// answers the sheet a sprite's art is drawn from in place of its own,
    /// and where on the sprite's sheet that one's left top lies (the art's
    /// texture rectangles are moved by it). [rewrite design: a made world's
    /// own icon on a save's card]
    pub fn draw_own(
        &self,
        seq: &Sequence,
        font: &Font,
        keep: impl Fn(u32) -> bool,
        own: impl Fn(Id) -> Option<(usize, [i32; 2])>,
    ) -> Vec<(Sheet, Vec<Quad>)> {
        self.draw_tagged(seq, font, keep, own)
            .into_iter()
            .map(|(_, sheet, quads)| (sheet, quads))
            .collect()
    }

    /// `draw` with each item's sprite, for a caller that treats some
    /// sprites' draws apart (a mask over one sprite).
    pub fn draw_with_ids(&self, seq: &Sequence, font: &Font) -> Vec<(Id, Sheet, Vec<Quad>)> {
        self.draw_tagged(seq, font, |_| true, |_| None)
    }

    fn draw_tagged(
        &self,
        seq: &Sequence,
        font: &Font,
        keep: impl Fn(u32) -> bool,
        own: impl Fn(Id) -> Option<(usize, [i32; 2])>,
    ) -> Vec<(Id, Sheet, Vec<Quad>)> {
        let mut out = Vec::new();
        for i in self.order() {
            let s = &self.list[i];
            if !keep(s.prio) || s.dead || s.hidden || s.parent.is_some_and(|p| self.list[p.0].dead)
            {
                continue;
            }
            let id = Id(i);
            let m = self.modifiers(i);
            let b = self.resolved_base(id);
            let origin = [b[0] + s.offset[0], b[1] + s.offset[1]];
            let mut quads = seq.quads(&s.player, origin, &m);
            let sheet = match own(id) {
                Some((sheet, [left, top])) => {
                    for q in &mut quads {
                        q.uv = [q.uv[0] - left, q.uv[1] - top, q.uv[2] - left, q.uv[3] - top];
                    }
                    sheet
                }
                None => s.sheet,
            };
            out.push((id, Sheet::Art(sheet), quads));
            for t in s.text.iter().chain(s.after.iter()) {
                let q = Self::text_draw(seq, s, &m, b, t, font);
                out.push((id, Sheet::Font, q.glyphs));
                if !q.icons.is_empty() {
                    out.push((id, Sheet::Icon, q.icons));
                }
            }
        }
        out
    }

    /// FUN_14016ae30 for one text of sprite `s` (resolved base `b`).
    fn text_draw(
        seq: &Sequence,
        s: &Sprite,
        m: &Modifiers,
        b: [f32; 2],
        t: &Text,
        font: &Font,
    ) -> TextQuads {
        let mut c = [s.ctx[0] + s.offset[0], s.ctx[1] + s.offset[1]];
        let g = &seq.groups[s.player.group];
        if t.group_position {
            c[0] += g.light_position_x as f32;
            c[1] += g.text_position_y as f32;
        }
        let mut rgba = color(t.colour);
        if t.anim_colour {
            let anim: [f32; 4] = std::array::from_fn(|k| s.ctx_color[k] * m.color[k]);
            rgba = if t.keep_rgb {
                [rgba[0], rgba[1], rgba[2], anim[3]]
            } else {
                anim
            };
            rgba = std::array::from_fn(|k| (rgba[k] * m.color[k]).min(255. / 128.));
        }
        let x = (t.offset[0].trunc() + b[0] + c[0]).trunc();
        let y = (t.offset[1].trunc() + b[1] + c[1]).trunc();
        text_quads(
            &t.bytes,
            [x, y],
            t.size,
            t.align,
            t.extra.unwrap_or(g.ui_padding as f32),
            rgba,
            true,
            font,
        )
    }
}

/// One laid-out text: glyph quads (font sheet) and inline icons (icon
/// sheet).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextQuads {
    pub glyphs: Vec<Quad>,
    pub icons: Vec<Quad>,
}

/// Lines for the draw: split at 0x02, keeping 0x01, 0x03 (reset), 0x07
/// (colour) and 0x09 (icon) with their parameters; other codes go.
fn draw_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![Vec::new()];
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let n = if b < 0x20 {
            dialogue::code_length(b).max(1)
        } else {
            1
        };
        match b {
            0x02 => out.push(Vec::new()),
            0x01 | 0x03 | 0x07 | 0x09 | 0x20.. => out
                .last_mut()
                .unwrap()
                .extend_from_slice(&bytes[i..(i + n).min(bytes.len())]),
            _ => {}
        }
        i += n;
    }
    out
}

/// FUN_1403e2130's width table (0x1405c8680): 18 for icons 0–9, 12–19 and
/// 26–29, 24 for the rest.
pub fn icon_width(icon: u8) -> u8 {
    match icon {
        0..=9 | 12..=19 | 26..=29 => 18,
        _ => 24,
    }
}

/// FUN_1403af9e0 for a pad (`kind` 1 Xbox, 2 PlayStation, 3 generic,
/// confirm not swapped): the icon drawn for `09 b`.
pub fn prompt_icon(b: u8, kind: u8) -> u8 {
    // Table 0x1405c4d40 from 0xdc: (Xbox, PlayStation, generic).
    const T: [[u8; 3]; 30] = [
        [37, 70, 92],
        [35, 68, 90],
        [36, 69, 91],
        [34, 67, 89],
        [32, 73, 95],
        [30, 71, 93],
        [33, 74, 96],
        [31, 72, 94],
        [14, 76, 14],
        [15, 75, 15],
        [20, 79, 97],
        [21, 80, 98],
        [25, 78, 25],
        [16, 77, 16],
        [60, 82, 60],
        [22, 81, 22],
        [61, 83, 61],
        [62, 84, 62],
        [63, 85, 63],
        [64, 86, 64],
        [65, 87, 65],
        [66, 88, 66],
        [99, 107, 99],
        [100, 108, 100],
        [101, 109, 101],
        [102, 110, 102],
        [103, 202, 103],
        [104, 203, 104],
        [105, 204, 105],
        [106, 205, 106],
    ];
    let k = match kind {
        2 => 1,
        3 => 2,
        _ => 0,
    };
    match b {
        0xda => [35, 68, 90][k],
        0xdb => [37, 70, 92][k],
        0xdc..=0xf9 => T[(b - 0xdc) as usize][k],
        _ => b,
    }
}

/// The key-name table the keyboard prompts read (DAT_140782820 ..
/// 0x14078285e, 32 key-name ids), as FUN_1404e89d0 fills it from the live
/// bindings when the keyboard becomes the last device. Entries 14..=19 are
/// never written there and keep the image's values (only entry 16 is read,
/// by `09 ea`, and it names no key).
pub type KeyCaps = [u16; 32];

/// FUN_1404e89d0: the table from `b`. Each entry is the Main key of a
/// runtime slot FUN_1404e6d10 copied from the config; the cross and circle
/// slots it keeps at 0x1407827a4 / 0x1407827ac swap with the confirm option.
pub fn key_caps(b: &crate::input::Bindings) -> KeyCaps {
    let m = |i: usize| key_id(b.slots[i][0]);
    let (cross, circle) = if b.swap_confirm { (2, 1) } else { (1, 2) };
    let mut t: KeyCaps = [0; 32];
    t[14..20].copy_from_slice(&[0xe3fc, 0xe3fd, 0xe3fe, 0xe400, 0xe401, 0xe402]);
    t[0] = m(1);
    t[1] = m(2);
    t[2] = m(circle);
    t[3] = m(cross);
    t[4] = m(4);
    t[5] = m(3);
    // L1, R1, L2, R2, L3, R3.
    for (k, slot) in [5, 6, 7, 8, 9, 10].into_iter().enumerate() {
        t[6 + k] = m(slot);
    }
    // Select, Start.
    t[12] = m(15);
    t[13] = m(16);
    // The D-pad keys: up, down, left, right (0x1407827d8, e0, e8, f0).
    for (k, slot) in [13, 12, 14, 11].into_iter().enumerate() {
        t[20 + k] = m(slot);
    }
    for k in 0..4 {
        // The stick: forward, back, left, right; then the camera's four.
        t[24 + k] = m(17 + k);
        t[28 + k] = key_id(b.camera[k]);
    }
    t
}

static KEY_CAPS: std::sync::LazyLock<std::sync::RwLock<KeyCaps>> =
    std::sync::LazyLock::new(|| std::sync::RwLock::new(key_caps(&Default::default())));

/// The prompts follow these bindings from now on (the exe rebuilds its table
/// as the keyboard becomes the last device, FUN_1404e6980).
pub fn set_key_caps(b: &crate::input::Bindings) {
    let t = key_caps(b);
    let same = KEY_CAPS.read().is_ok_and(|now| *now == t);
    if !same && let Ok(mut now) = KEY_CAPS.write() {
        *now = t;
    }
}

/// FUN_1404ebfe0: a DirectInput key's (or 0x1000 + a mouse code's)
/// key-name id; 0x20 for a key without one.
pub fn key_id(code: u32) -> u16 {
    match code {
        0x01 => 0xe476,
        0x02..=0x0a => 0xe491 + (code - 2) as u16,
        0x0b => 0xe490,
        0x0e => 0xe470,
        0x10 => 0xe460,
        0x11 => 0xe466,
        0x12 => 0xe454,
        0x13 => 0xe461,
        0x14 => 0xe463,
        0x15 => 0xe468,
        0x16 => 0xe464,
        0x17 => 0xe458,
        0x18 => 0xe45e,
        0x19 => 0xe45f,
        0x1c | 0x9c => 0xe474,
        0x1d => 0xe471,
        0x1e => 0xe450,
        0x1f => 0xe462,
        0x20 => 0xe453,
        0x21 => 0xe455,
        0x22 => 0xe456,
        0x23 => 0xe457,
        0x24 => 0xe459,
        0x25 => 0xe45a,
        0x26 => 0xe45b,
        0x2a => 0xe49a,
        0x2c => 0xe469,
        0x2d => 0xe467,
        0x2e => 0xe452,
        0x2f => 0xe465,
        0x30 => 0xe451,
        0x31 => 0xe45d,
        0x32 => 0xe45c,
        0x36 => 0xe49b,
        0x37 => 0xe4a9,
        0x38 => 0xe46a,
        0x39 => 0xe49c,
        0x3b..=0x44 => 0xe477 + (code - 0x3b) as u16,
        0x47 => 0xe4a6,
        0x48 => 0xe4a7,
        0x49 => 0xe4a8,
        0x4a => 0xe49d,
        0x4b => 0xe4a3,
        0x4c => 0xe4a4,
        0x4d => 0xe4a5,
        0x4e => 0xe49e,
        0x4f => 0xe4a0,
        0x50 => 0xe4a1,
        0x51 => 0xe4a2,
        0x52 => 0xe49f,
        0x53 => 0xe4ab,
        0x57 => 0xe481,
        0x58 => 0xe482,
        0x9d => 0xe472,
        0xb5 => 0xe4aa,
        0xb8 => 0xe46b,
        0xc8 => 0xe46f,
        0xcb => 0xe46d,
        0xcd => 0xe46e,
        0xd0 => 0xe46c,
        0x1000 => 0xe485,
        0x1001 => 0xe486,
        0x1002 => 0xe487,
        0x1003 => 0xe488,
        0x1004 => 0xe489,
        0x1005 => 0xe48d,
        0x1006 => 0xe48a,
        0x1007 => 0xe48b,
        0x1008 => 0xe48c,
        0x1009 => 0xe48f,
        0x100a => 0xe48e,
        _ => 0x20,
    }
}

/// FUN_1403af130's second switch: a key-name id's icon-plane cell. None: no
/// case (the exe keeps the cell it chose before).
fn key_cell(id: u16) -> Option<u8> {
    Some(match id {
        0xe450..=0xe469 => 111 + (id - 0xe450) as u8,
        0xe46a => 141,
        0xe46b => 142,
        0xe46c => 175,
        0xe46d => 176,
        0xe46e => 177,
        0xe46f => 174,
        0xe470 => 144,
        0xe471 => 139,
        0xe472 => 140,
        0xe473 => 148,
        0xe474 => 143,
        0xe476 => 146,
        0xe477..=0xe482 => 178 + (id - 0xe477) as u8,
        0xe483 => 147,
        0xe484 => 201,
        0xe485 => 190,
        0xe486 => 191,
        0xe487 => 192,
        0xe488 => 194,
        0xe489 => 193,
        0xe48a => 196,
        0xe48b => 197,
        0xe48c => 198,
        0xe48d => 195,
        0xe48e => 200,
        0xe48f => 199,
        0xe490 => 158,
        0xe491..=0xe499 => 149 + (id - 0xe491) as u8,
        0xe49a => 137,
        0xe49b => 138,
        0xe49c => 145,
        0xe49d => 171,
        0xe49e => 172,
        0xe49f => 168,
        0xe4a0..=0xe4a8 => 159 + (id - 0xe4a0) as u8,
        0xe4a9 => 170,
        0xe4aa => 169,
        0xe4ab => 173,
        _ => return None,
    })
}

/// FUN_1403af130 with FUN_1404e4a30 in keyboard mode (the stick as its four
/// keys, the mouse look as one cap): the cells `09 xx` draws from `table`.
/// None: xx is outside 0xda..=0xf9 (the raw cell is drawn).
pub fn prompt_cells(xx: u8, table: &KeyCaps) -> Option<Vec<u8>> {
    let e = |i: usize| table[i];
    let ids: Vec<u16> = match xx {
        0xda => vec![e(0)],
        0xdb => vec![e(1)],
        0xdc => vec![e(2)],
        0xdd => vec![e(3)],
        0xde..=0xe7 => vec![e(4 + (xx - 0xde) as usize)],
        // DAT_142b44a98 = 0: forward, left, back, right.
        0xe8 => vec![e(24), e(26), e(25), e(27)],
        // DAT_142b44aa0 = 0: the mouse as one cap (0xe484).
        0xe9 => vec![0xe484],
        0xea => vec![e(16)],
        0xeb => vec![e(20), e(22), e(21), e(23)],
        0xec => vec![e(20), e(21)],
        0xed => vec![e(22), e(23)],
        0xee..=0xf1 => vec![e(20 + (xx - 0xee) as usize)],
        0xf2..=0xf5 => vec![e(24 + (xx - 0xf2) as usize)],
        0xf6..=0xf9 => vec![e(28 + (xx - 0xf6) as usize)],
        _ => return None,
    };
    let mut cell = 0;
    Some(
        ids.into_iter()
            .map(|id| {
                cell = key_cell(id).unwrap_or(cell);
                cell
            })
            .collect(),
    )
}

/// The cells `09 xx` draws while the keyboard or mouse was the last device,
/// from the table the live bindings built (`set_key_caps`).
pub fn keyboard_prompt(xx: u8) -> Option<Vec<u8>> {
    let table = KEY_CAPS
        .read()
        .map_or_else(|_| key_caps(&Default::default()), |t| *t);
    prompt_cells(xx, &table)
}

/// The widest line of `bytes` at `size` (FUN_1403aed80's measure, the
/// width `text_quads` aligns by).
pub fn text_width(bytes: &[u8], size: f32, font: &Font) -> f32 {
    let k = size / FONT_REFERENCE;
    let text: Vec<u8> = bytes.iter().copied().take_while(|&b| b != 0x10).collect();
    draw_lines(&text)
        .iter()
        .map(|l| line_width(l, k, font))
        .fold(0., f32::max)
}

fn line_width(line: &[u8], k: f32, font: &Font) -> f32 {
    let narrow = (k * 6. + 0.5) as i32 as f32;
    let advance = |w: u8| (w as f64 * k as f64 + 0.5) as i32 as f32;
    let mut w = 0.;
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            0x01 | 0x20 => w += narrow,
            0x09 => w += line.get(i + 1).map_or(0., |&c| icon_width(c) as f32),
            b if b < 0x20 => {}
            _ => {
                w += dialogue::glyph_index(line, i)
                    .and_then(|g| font.widths.get(g))
                    .map_or(0., |&w| advance(w))
            }
        }
        i += if line[i] < 0x20 {
            dialogue::code_length(line[i]).max(1)
        } else {
            1
        };
    }
    w
}

/// Text white in vertex colour units (0x80 = 1.0): the exe's 0x80ffffff.
/// The HD system font's texels are grey (about 126), so colour 1.0 draws
/// grey and 0xff lifts them to white.
pub const TEXT_WHITE: [f32; 4] = [255. / 128., 255. / 128., 255. / 128., 1.];

/// Font type 2, outline (FUN_1403aff50, camp-text §1.3): before each glyph
/// eight copies in black at half its alpha, at (±2, 0), (0, ±2) and
/// (±22/16, ±22/16) px (table 0x14074ac88 and `(int)(sqrt(2)·16)`).
pub fn outline_glyphs(glyphs: &[Quad]) -> Vec<Quad> {
    const D: f32 = 22. / 16.;
    const OFFSETS: [[f32; 2]; 8] = [
        [-2., 0.],
        [2., 0.],
        [0., -2.],
        [0., 2.],
        [-D, -D],
        [D, -D],
        [-D, D],
        [D, D],
    ];
    let mut out = Vec::with_capacity(glyphs.len() * 9);
    for g in glyphs {
        let alpha = ((g.colors[0][3] * 128.) as i32 >> 1) as f32 / 128.;
        for [dx, dy] in OFFSETS {
            let mut copy = *g;
            for c in &mut copy.corners {
                c[0] += dx;
                c[1] += dy;
            }
            copy.colors = [[0., 0., 0., alpha]; 4];
            out.push(copy);
        }
        out.push(*g);
    }
    out
}

/// System font text as FUN_1403aed80 / FUN_1403afd90 / FUN_1403b0280 /
/// FUN_1404070f0 lay it out (fonts 0..2 share the sys glyphs, cell 18x24,
/// reference 18, spacing 5): `origin` is the top of the first line; each
/// glyph's cell bottom sits at line top + lineH + 2. Alignment 1 / 2 moves
/// left by the widest line's width / half of it; 3 is 2 and up by half the
/// text's height, 4 is 2 and up by all of it, 5 only up by all of it. Font 1 (`shadow`) draws a
/// black glyph at (+2, +1) with half alpha under each glyph. 0x07 replaces
/// the RGB (alpha scaled) until 0x03; 0x09 draws an icon (FUN_140406ed0,
/// text-codes-01 §1): a square of trunc(28k) − 4 px, 2 px right of the pen,
/// its bottom at line baseline + 4k − 1, untinted at the text alpha, no
/// shadow; it measures its raw width and advances width·k.
#[allow(clippy::too_many_arguments)]
pub fn text_quads(
    bytes: &[u8],
    origin: [f32; 2],
    size: f32,
    align: u8,
    extra: f32,
    rgba: [f32; 4],
    shadow: bool,
    font: &Font,
) -> TextQuads {
    let k = size / FONT_REFERENCE;
    let line_h = ((FONT_REFERENCE * k + 0.5) as i32).max((FONT_REFERENCE * k) as i32) as f32;
    let (qw, qh) = (
        ((18. * 16. * k) as i32) as f32 / 16.,
        ((24. * 16. * k) as i32) as f32 / 16.,
    );
    let narrow = (k * 6. + 0.5) as i32 as f32;
    let advance = |w: u8| (w as f64 * k as f64 + 0.5) as i32 as f32;
    let icon_advance = |w: u8| ((w as f32 * 16.) * k) as i32 as f32 / 16.;
    let text: Vec<u8> = bytes.iter().copied().take_while(|&b| b != 0x10).collect();
    let lines = draw_lines(&text);
    let w = lines
        .iter()
        .map(|l| line_width(l, k, font))
        .fold(0., f32::max);
    let x0 = match align {
        1 => origin[0] - w,
        2..=4 => origin[0] - (w as i32 >> 1) as f32,
        _ => origin[0],
    };
    // FUN_1403aeed0's 3, 4 and 5 also move up by half the text's height or
    // all of it: each line's height plus the spacing between them, rounded
    // up to even (FUN_1403aeaa0).
    let h = {
        let n = lines.len().max(1) as f32;
        let h = (n * line_h + (n - 1.) * (LINE_SPACING + extra)) as i32;
        (h + 1) & !1
    };
    let origin = match align {
        3 => [origin[0], origin[1] - (h >> 1) as f32],
        4 | 5 => [origin[0], origin[1] - h as f32],
        _ => origin,
    };
    let shadow_rgba = [0., 0., 0., ((rgba[3] * 128.) as i32 >> 1) as f32 / 128.];
    let mut out = TextQuads::default();
    let mut colour = rgba;
    for (j, line) in lines.iter().enumerate() {
        let line_top = origin[1] + j as f32 * (line_h + LINE_SPACING + extra);
        let top = line_top + line_h + 2. - qh;
        let baseline16 = (line_top + line_h) * 16.;
        let mut x = x0;
        let mut i = 0;
        while i < line.len() {
            let b = line[i];
            let n = if b < 0x20 {
                dialogue::code_length(b).max(1)
            } else {
                1
            };
            match b {
                0x01 | 0x20 => {
                    x += narrow;
                    i += n;
                    continue;
                }
                0x03 => {
                    colour = rgba;
                    i += n;
                    continue;
                }
                0x07 => {
                    if let Some(p) = line.get(i + 1..i + 5) {
                        let a = (((rgba[3] * 128.) as i32 * p[3] as i32) >> 7).min(255);
                        colour = [
                            p[0] as f32 / 128.,
                            p[1] as f32 / 128.,
                            p[2] as f32 / 128.,
                            a as f32 / 128.,
                        ];
                    }
                    i += n;
                    continue;
                }
                0x09 => {
                    let raw = line.get(i + 1).copied().unwrap_or(0);
                    // Keyboard prompts (pad 0): each bound key's cap, one
                    // after the other (FUN_1403af9e0).
                    let cells: Vec<u8> = match keyboard_prompt(raw) {
                        Some(cells) if font.pad == 0 => cells,
                        _ => vec![prompt_icon(raw, font.pad.max(1))],
                    };
                    for icon in cells {
                        let side = ((28. * k) as i32 - 4) as f32;
                        let t = (k * 64. + baseline16) as i32;
                        let bottom = (t - 16) as f32 / 16.;
                        let left = x + 2.;
                        let (u, v) = ((icon as i32 % 21) * 24, (icon as i32 / 21) * 24);
                        out.icons.push(Quad {
                            corners: [
                                [left, bottom - side],
                                [left + side, bottom - side],
                                [left, bottom],
                                [left + side, bottom],
                            ],
                            uv: [u, v, u + 24, v + 24],
                            colors: [[1., 1., 1., colour[3]]; 4],
                            blend: 0,
                        });
                        x += icon_advance(icon_width(icon));
                    }
                    i += n;
                    continue;
                }
                _ if b < 0x20 => {
                    i += n;
                    continue;
                }
                _ => {}
            }
            let Some(g) = dialogue::glyph_index(line, i) else {
                i += 1;
                continue;
            };
            i += 1;
            let Some(&gw) = font.widths.get(g) else {
                continue;
            };
            let (u, v) = (((g % 280) % 28) as i32 * 18, ((g % 280) / 28) as i32 * 24);
            let quad = |dx: f32, dy: f32, colour: [f32; 4]| Quad {
                corners: [
                    [x + dx, top + dy],
                    [x + dx + qw, top + dy],
                    [x + dx, top + dy + qh],
                    [x + dx + qw, top + dy + qh],
                ],
                uv: [u, v, u + 18, v + 24],
                colors: [colour; 4],
                blend: 0,
            };
            if shadow {
                out.glyphs.push(quad(2., 1., shadow_rgba));
            }
            out.glyphs.push(quad(0., 0., colour));
            x += advance(gw);
        }
    }
    out
}
/// Tz::LightCur's motion (FUN_1402faf40 / FUN_1402fb3f0 / FUN_14034b890):
/// the first attach snaps; a re-target glides from the last drawn position
/// over 30 ticks with f(s) = 2.74981(s^3 - 2s^2 + s) + (3s^2 - 2s^3).
#[derive(Clone, Debug, Default)]
pub struct LightCur {
    pub id: Option<Id>,
    from: Option<[f32; 2]>,
    tick: f32,
    drawn: Option<[f32; 2]>,
}

pub fn glide(s: f32) -> f32 {
    2.74981 * (s * s * s - 2. * s * s + s) + (3. * s * s - 2. * s * s * s)
}

impl LightCur {
    pub fn new(id: Id) -> Self {
        Self {
            id: Some(id),
            ..Self::default()
        }
    }

    pub fn retarget(&mut self) {
        self.from = self.drawn;
        self.tick = 0.;
    }

    /// Places the orb for this frame toward `target`: the glide clock
    /// advances (clamped at 30) before the draw, and each axis moves by
    /// (int)(f(t/30) x distance).
    pub fn place(&mut self, sprites: &mut Sprites, target: [f32; 2]) {
        let Some(id) = self.id else { return };
        self.tick = (self.tick + 1.).min(30.);
        let at = match self.from {
            Some(from) => {
                let f = glide(self.tick / 30.);
                [
                    from[0] + ((target[0] - from[0]) * f).trunc(),
                    from[1] + ((target[1] - from[1]) * f).trunc(),
                ]
            }
            None => target,
        };
        self.drawn = Some(at);
        sprites.get_mut(id).base = at;
    }

    /// Instant removal (vtable +0x20).
    pub fn kill(&mut self, sprites: &mut Sprites) {
        if let Some(id) = self.id.take() {
            sprites.kill(id);
        }
        self.from = None;
        self.drawn = None;
    }
}
