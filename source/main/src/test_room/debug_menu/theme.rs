//! The debug menu's colours: the themes it ships (the game's menu blue,
//! dark and light ones and a few others), the five colours a person can
//! change (accent, background, panel, text and highlight), and every
//! colour the window draws with, worked out from those five so a person's
//! own choice stays readable (text on a pale bar turns dark).

/// The five colours a theme is made of, each red, green, blue in 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Edges, bars, headings and the cursor's edge.
    pub accent: [f32; 3],
    /// The window's body.
    pub background: [f32; 3],
    /// The title bar.
    pub panel: [f32; 3],
    pub text: [f32; 3],
    /// The cursor's bar and the row under the mouse.
    pub highlight: [f32; 3],
}

/// The slots, in order, with their names and what they colour.
pub const SLOTS: [(&str, &str); 5] = [
    ("Accent", "Edges, bars, headings and the cursor's edge."),
    ("Background", "The window's body."),
    ("Panel", "The title bar."),
    ("Text", "Labels and values."),
    ("Highlight", "The cursor's bar and the row under the mouse."),
];

pub const KH2_BLUE: Palette = Palette {
    accent: [0.55, 0.72, 1.0],
    background: [0.10, 0.17, 0.38],
    panel: [0.22, 0.36, 0.75],
    text: [1.0, 1.0, 1.0],
    highlight: [0.25, 0.50, 1.0],
};

pub const DARK: Palette = Palette {
    accent: [0.52, 0.66, 0.95],
    background: [0.10, 0.10, 0.12],
    panel: [0.19, 0.19, 0.23],
    text: [0.93, 0.93, 0.95],
    highlight: [0.30, 0.34, 0.46],
};

pub const LIGHT: Palette = Palette {
    accent: [0.16, 0.40, 0.85],
    background: [0.94, 0.95, 0.97],
    panel: [0.80, 0.85, 0.94],
    text: [0.09, 0.10, 0.13],
    highlight: [0.60, 0.74, 0.98],
};

/// The themes, in the Theme row's order. The first is the default.
pub const PRESETS: [(&str, Palette); 7] = [
    ("KH2 Blue", KH2_BLUE),
    ("Dark", DARK),
    ("Light", LIGHT),
    (
        "Organization",
        Palette {
            accent: [0.80, 0.80, 0.86],
            background: [0.06, 0.06, 0.07],
            panel: [0.16, 0.16, 0.18],
            text: [0.95, 0.95, 0.97],
            highlight: [0.40, 0.40, 0.46],
        },
    ),
    (
        "Twilight",
        Palette {
            accent: [1.0, 0.72, 0.42],
            background: [0.20, 0.09, 0.05],
            panel: [0.52, 0.24, 0.10],
            text: [1.0, 0.97, 0.93],
            highlight: [0.85, 0.45, 0.16],
        },
    ),
    (
        "Crimson",
        Palette {
            accent: [1.0, 0.55, 0.55],
            background: [0.19, 0.05, 0.07],
            panel: [0.46, 0.10, 0.14],
            text: [1.0, 0.96, 0.96],
            highlight: [0.75, 0.18, 0.24],
        },
    ),
    (
        "Forest",
        Palette {
            accent: [0.55, 0.92, 0.62],
            background: [0.05, 0.14, 0.09],
            panel: [0.12, 0.34, 0.20],
            text: [0.96, 1.0, 0.97],
            highlight: [0.20, 0.58, 0.34],
        },
    ),
];

/// The name a theme goes by when it is none of the presets.
pub const CUSTOM: &str = "Custom";

impl Default for Palette {
    fn default() -> Self {
        KH2_BLUE
    }
}

impl Palette {
    pub fn get(&self, slot: usize) -> [f32; 3] {
        match slot {
            0 => self.accent,
            1 => self.background,
            2 => self.panel,
            3 => self.text,
            _ => self.highlight,
        }
    }

    pub fn set(&mut self, slot: usize, rgb: [f32; 3]) {
        let rgb = rgb.map(|c| c.clamp(0., 1.));
        match slot {
            0 => self.accent = rgb,
            1 => self.background = rgb,
            2 => self.panel = rgb,
            3 => self.text = rgb,
            _ => self.highlight = rgb,
        }
    }

    /// A dark theme: light text on a dark body.
    pub fn dark(&self) -> bool {
        luma(self.background) < 0.45
    }

    /// `self` moved `t` of the way to `to`.
    pub fn toward(&self, to: &Self, t: f32) -> Self {
        let m = |a: [f32; 3], b: [f32; 3]| mix(a, b, t);
        Self {
            accent: m(self.accent, to.accent),
            background: m(self.background, to.background),
            panel: m(self.panel, to.panel),
            text: m(self.text, to.text),
            highlight: m(self.highlight, to.highlight),
        }
    }

    /// The preset this palette is, if any.
    pub fn preset_name(&self) -> &'static str {
        PRESETS
            .iter()
            .find(|(_, p)| p.same(self))
            .map_or(CUSTOM, |(n, _)| n)
    }

    fn same(&self, other: &Self) -> bool {
        (0..5).all(|s| {
            self.get(s)
                .iter()
                .zip(other.get(s))
                .all(|(a, b)| (a - b).abs() < 0.002)
        })
    }

    /// The five colours as JSON hex strings.
    pub fn to_json(self) -> serde_json::Value {
        serde_json::json!({
            "accent": hex(self.accent),
            "background": hex(self.background),
            "panel": hex(self.panel),
            "text": hex(self.text),
            "highlight": hex(self.highlight),
        })
    }

    /// A palette from `to_json`'s object; missing colours keep KH2 Blue's.
    pub fn from_json(v: &serde_json::Value) -> Option<Self> {
        let o = v.as_object()?;
        let mut p = KH2_BLUE;
        for (slot, key) in ["accent", "background", "panel", "text", "highlight"]
            .iter()
            .enumerate()
        {
            if let Some(rgb) = o.get(*key).and_then(|v| v.as_str()).and_then(parse_hex) {
                p.set(slot, rgb);
            }
        }
        Some(p)
    }
}

pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    a.map(|c| c * k)
}

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn rgba(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

/// "#RRGGBB".
pub fn hex(c: [f32; 3]) -> String {
    let b = c.map(|v| (v.clamp(0., 1.) * 255.).round() as u8);
    format!("#{:02X}{:02X}{:02X}", b[0], b[1], b[2])
}

/// "RRGGBB" or "#RRGGBB".
pub fn parse_hex(s: &str) -> Option<[f32; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([
        f32::from(byte(0)?) / 255.,
        f32::from(byte(2)?) / 255.,
        f32::from(byte(4)?) / 255.,
    ])
}

/// Hue (degrees), saturation and value (0..1) of `c`.
pub fn to_hsv(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 0. {
        0.
    } else if max == r {
        60. * ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        60. * ((b - r) / d + 2.)
    } else {
        60. * ((r - g) / d + 4.)
    };
    let s = if max <= 0. { 0. } else { d / max };
    [h, s, max]
}

pub fn from_hsv(hsv: [f32; 3]) -> [f32; 3] {
    let [h, s, v] = hsv;
    let h = h.rem_euclid(360.);
    let c = v * s;
    let x = c * (1. - ((h / 60.).rem_euclid(2.) - 1.).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.) as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    [r + m, g + m, b + m]
}

/// The font's sheet is dim: a white glyph is drawn at this gain.
const FONT_GAIN: f32 = 1.406;

/// Every colour the window draws with. Text colours carry the font's gain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub dark: bool,
    pub panel_top: [f32; 4],
    pub panel_bottom: [f32; 4],
    pub side: [f32; 4],
    pub title_top: [f32; 4],
    pub title_bottom: [f32; 4],
    pub title_idle_top: [f32; 4],
    pub title_idle_bottom: [f32; 4],
    pub border: [f32; 4],
    pub border_idle: [f32; 4],
    pub rule: [f32; 4],
    pub cursor_left: [f32; 4],
    pub cursor_right: [f32; 4],
    pub cursor_edge: [f32; 4],
    pub hover: [f32; 4],
    pub button_hover: [f32; 4],
    pub close_hover: [f32; 4],
    /// The title bar's icons (and its text, at the font's gain).
    pub icon: [f32; 4],
    pub title_text: [f32; 4],
    pub pin: [f32; 4],
    pub pin_hint: [f32; 4],
    pub text: [f32; 4],
    /// Text on the cursor's bar.
    pub text_chosen: [f32; 4],
    pub text_dim: [f32; 4],
    pub value: [f32; 4],
    pub section: [f32; 4],
    pub tab_dim: [f32; 4],
    pub info: [f32; 4],
    /// The search line and result notices.
    pub notice: [f32; 4],
    pub description: [f32; 4],
    pub hint: [f32; 4],
    /// Arrows and chevrons, and the one under the mouse.
    pub mark: [f32; 4],
    pub mark_hot: [f32; 4],
    /// A toggle's track off and on, and its knob.
    pub track_off: [f32; 4],
    pub track_on: [f32; 4],
    pub knob: [f32; 4],
    /// The flash of a row as it is used.
    pub flash: [f32; 4],
}

impl Default for Colours {
    fn default() -> Self {
        Self::of(&KH2_BLUE)
    }
}

impl Colours {
    pub fn of(p: &Palette) -> Self {
        let dark = p.dark();
        let black = [0.; 3];
        let white = [1.; 3];
        let g = |c: [f32; 3], a: f32| rgba(scale(c, FONT_GAIN), a);
        // Text drawn on a colour: dark on a pale one, light on a deep one.
        let on = |under: [f32; 3]| {
            if luma(under) > 0.55 {
                mix(p.text, black, 0.6).map(|c| c.min(0.12))
            } else if luma(p.text) > 0.5 {
                p.text
            } else {
                white
            }
        };
        let bar = mix(p.background, p.highlight, 0.65);
        let title_ink = on(p.panel);
        let chosen = on(bar);
        Self {
            dark,
            panel_top: rgba(p.background, 1.),
            panel_bottom: rgba(
                if dark {
                    scale(p.background, 0.25)
                } else {
                    mix(p.background, black, 0.07)
                },
                1.,
            ),
            side: if dark {
                rgba(scale(p.background, 0.12), 0.55)
            } else {
                rgba(mix(p.background, black, 0.09), 0.65)
            },
            title_top: rgba(p.panel, 1.),
            title_bottom: rgba(
                if dark {
                    scale(p.panel, 0.5)
                } else {
                    mix(p.panel, black, 0.12)
                },
                1.,
            ),
            title_idle_top: rgba(mix(p.panel, p.background, 0.55), 1.),
            title_idle_bottom: rgba(
                mix(
                    if dark {
                        scale(p.panel, 0.5)
                    } else {
                        mix(p.panel, black, 0.12)
                    },
                    p.background,
                    0.55,
                ),
                1.,
            ),
            border: rgba(p.accent, 0.9),
            border_idle: rgba(mix(p.accent, p.background, 0.45), 0.8),
            rule: rgba(p.accent, 0.45),
            cursor_left: rgba(p.highlight, if dark { 0.6 } else { 0.75 }),
            cursor_right: rgba(mix(p.highlight, p.background, 0.4), 0.05),
            cursor_edge: rgba(
                if dark {
                    mix(p.accent, white, 0.7)
                } else {
                    p.accent
                },
                0.95,
            ),
            hover: rgba(
                mix(p.accent, p.highlight, 0.5),
                if dark { 0.16 } else { 0.24 },
            ),
            button_hover: rgba(p.accent, if dark { 0.30 } else { 0.40 }),
            close_hover: [0.85, 0.20, 0.22, 0.95],
            icon: rgba(mix(title_ink, p.accent, 0.1), 1.),
            title_text: g(title_ink, 1.),
            pin: [1.0, 0.82, 0.30, 1.],
            pin_hint: rgba(mix(p.accent, white, 0.4), 0.45),
            text: g(p.text, 1.),
            text_chosen: g(if dark { scale(chosen, 1.28) } else { chosen }, 1.),
            text_dim: g(mix(p.text, p.background, 0.45), 1.),
            value: g(mix(p.text, p.accent, 0.35), 1.),
            section: g(
                if dark {
                    scale(p.accent, 1.15)
                } else {
                    mix(p.accent, black, 0.15)
                },
                1.,
            ),
            tab_dim: g(
                if dark {
                    scale(mix(p.text, p.accent, 0.3), 0.85)
                } else {
                    mix(p.text, p.background, 0.25)
                },
                1.,
            ),
            info: g(mix(p.text, p.accent, 0.45), 1.),
            notice: if dark {
                [1.80, 1.60, 0.85, 1.]
            } else {
                g([0.62, 0.38, 0.02], 1.)
            },
            description: g(scale(p.text, if dark { 1.06 } else { 1. }), 1.),
            hint: g(
                if dark {
                    scale(mix(p.text, p.accent, 0.3), 0.8)
                } else {
                    mix(p.text, p.background, 0.35)
                },
                1.,
            ),
            mark: rgba(mix(p.text, p.accent, 0.3), 1.),
            mark_hot: if dark {
                [1.0, 0.95, 0.60, 1.]
            } else {
                [0.85, 0.52, 0.05, 1.]
            },
            track_off: rgba(mix(p.text, p.background, 0.7), 0.7),
            track_on: rgba(p.accent, 0.95),
            knob: if dark {
                [0.97, 0.98, 1.0, 1.]
            } else {
                [1.0, 1.0, 1.0, 1.]
            },
            flash: rgba(mix(p.accent, white, 0.5), 0.55),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_colours_round_trip() {
        for (_, p) in PRESETS {
            let back = Palette::from_json(&p.to_json()).expect("palette");
            assert!(back.same(&p));
            for slot in 0..5 {
                let c = p.get(slot);
                let again = from_hsv(to_hsv(c));
                assert!(c.iter().zip(again).all(|(a, b)| (a - b).abs() < 0.001));
            }
        }
        assert_eq!(parse_hex("#4A7BFF").map(hex).as_deref(), Some("#4A7BFF"));
        assert!(LIGHT.preset_name() == "Light" && !LIGHT.dark() && DARK.dark());
        // Text on a pale highlight turns dark.
        let pale = Palette {
            highlight: [1.0, 1.0, 0.9],
            ..KH2_BLUE
        };
        assert!(Colours::of(&pale).text_chosen[0] < 0.5);
    }
}
