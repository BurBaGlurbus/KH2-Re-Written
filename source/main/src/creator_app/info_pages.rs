//! The Studio's plain pages: Tutorials (step-by-step guides built in, each
//! with a button that does its first step), Plugins (there is no plugin
//! system yet, and the page says so), About, and the "coming later" page of
//! each part the Studio cannot change yet, saying what is missing and what
//! works today instead.
use super::theme::{self, Btn, Ctx, Icon};
use super::{Kit, Layout, Place, Template, Ui};
use crate::launcher::paint::Face;

pub fn draw(k: &Kit, c: &mut Ctx) {
    match k.place {
        Place::Tutorials => tutorials(k, c),
        Place::Plugins => plugins(k, c),
        Place::About => about(k, c),
        _ => {}
    }
}

fn title(c: &mut Ctx, m: [f32; 4], words: &str, icon: Icon) -> f32 {
    let x = m[0] + 28.;
    c.icon(icon, [x + 14., m[1] + 34.], 24., theme::SKY, 1.);
    c.write(
        Face::Bold,
        24.,
        [x + 38., m[1] + 18.],
        0.,
        words,
        theme::INK,
        1.,
    );
    m[1] + 70.
}

/// A built-in guide: its name, one line, its steps and what its button
/// does.
pub struct Guide {
    pub name: &'static str,
    pub line: &'static str,
    pub steps: &'static [&'static str],
    pub start: (&'static str, Ui),
}

pub fn guides() -> Vec<Guide> {
    vec![
        Guide {
            name: "Your first ability",
            line: "A new ability with its own move, tested in a room with an enemy.",
            steps: &[
                "Press Start: a new project opens on a new ability, at its Basics step.",
                "Basics: name the move and the ability. Stats: when it is used. Effects: how hard it hits.",
                "Animation: the animation it plays and how fast. Hitboxes: drag the blue bars to the frames where it lands.",
                "Each step has Show more for every detailed control. Next moves on; the step bar jumps anywhere.",
                "Test: Play (F5) opens the game in a test room with only this project on.",
            ],
            start: ("Start", Ui::Use(Template::Attack)),
        },
        Guide {
            name: "Change a Keyblade",
            line: "Strength, Magic, its ability, its name and description.",
            steps: &[
                "Press Start: a new project opens on a Keyblade, at its Basics step.",
                "Basics: its name, description and the Keyblade whose model it shows.",
                "Stats: Strength and Magic with the minus and plus, or type a number.",
                "Effects: the ability it gives while equipped.",
                "Test: Play, then equip it from the menu to see the change.",
            ],
            start: ("Start", Ui::Use(Template::Keyblade)),
        },
        Guide {
            name: "New words in the menus",
            line: "Any text of the game's menus, searched by its words.",
            steps: &[
                "Press Start: a text change opens with a search of all the game's text.",
                "Type a few words you see in the game and pick the line.",
                "Type the new words on the Basics step; + Change another text adds more.",
                "Delete on a line puts the game's own words back.",
            ],
            start: ("Start", Ui::Use(Template::Text)),
        },
        Guide {
            name: "A new spell",
            line: "A new entry of the Magic menu that works like one you choose.",
            steps: &[
                "Press Start: a new project opens on a new spell, at its Basics step.",
                "Basics: its name and the spell it works like. Stats: MP cost and power.",
                "Hitboxes: how far it reaches and how big it is.",
                "Test: Play, and the spell is on the Magic menu in the test room.",
            ],
            start: ("Start", Ui::Use(Template::Spell)),
        },
        Guide {
            name: "Package and share",
            line: "One .kh2mod file holding only your changes.",
            steps: &[
                "Go to the Publish step of any thing (or Publish on the Home ribbon).",
                "Fill in the checklist: title, description, cover, tags, version.",
                "Export writes one .kh2mod into the mods folder's exported folder.",
                "Send that file to a friend; they drop it into their own mods folder.",
            ],
            start: ("Open Export", Ui::Go(Place::Share)),
        },
    ]
}

fn tutorials(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    let y = title(c, m, "Tutorials", Icon::Play);
    let list = guides();
    let left = [m[0] + 28., y, 250., m[1] + m[3] - y - 16.];
    for (i, g) in list.iter().enumerate() {
        let r = [left[0], left[1] + i as f32 * 46., left[2], 42.];
        let on = i == k.tutorial;
        let (hot, _) = c.hit(r, Ui::Tutorial(i), 5.);
        if on {
            c.round(r, 5., theme::SELECT, 1.);
        } else if hot {
            c.round(r, 5., theme::RAISED, 1.);
        }
        c.write(
            Face::Body,
            14.,
            [r[0] + 12., r[1] + 5.],
            0.,
            g.name,
            if on { theme::INK } else { theme::SOFT },
            1.,
        );
        let line = c.fit(Face::Plain, 11.5, g.line, r[2] - 20.);
        c.write(
            Face::Plain,
            11.5,
            [r[0] + 12., r[1] + 24.],
            0.,
            &line,
            theme::FAINT,
            1.,
        );
    }
    let Some(g) = list.into_iter().nth(k.tutorial) else {
        return;
    };
    let x = left[0] + left[2] + 24.;
    let w = m[0] + m[2] - x - 24.;
    c.write(Face::Bold, 18., [x, y], 0., g.name, theme::INK, 1.);
    c.para(Face::Plain, 13.5, [x, y + 28.], w, g.line, theme::SOFT, 2);
    let mut sy = y + 62.;
    for (n, step) in g.steps.iter().enumerate() {
        c.round([x, sy, 22., 22.], 11., theme::ACCENT, 1.);
        c.write(
            Face::Bold,
            12.,
            [x + 11., sy + 3.],
            0.5,
            &(n + 1).to_string(),
            theme::ACCENT_INK,
            1.,
        );
        sy += c.para(
            Face::Plain,
            13.5,
            [x + 34., sy + 2.],
            w - 34.,
            step,
            theme::INK,
            3,
        ) + 10.;
    }
    let (label, act) = g.start;
    c.button(
        [x, (sy + 6.).min(m[1] + m[3] - 46.), 150., 36.],
        label,
        Some(Icon::Right),
        Btn::Primary,
        Some(act),
    );
}

fn plugins(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    let y = title(c, m, "Plugins", Icon::Box);
    let x = m[0] + 28.;
    let w = (m[2] - 56.).min(620.);
    c.panel([x, y, w, 170.], theme::PANEL);
    c.write(
        Face::Bold,
        16.,
        [x + 20., y + 18.],
        0.,
        "No plugins yet",
        theme::INK,
        1.,
    );
    c.para(
        Face::Plain,
        13.5,
        [x + 20., y + 46.],
        w - 40.,
        "KH2 Mod Studio has no plugin system yet, so there is nothing to install or turn on here. Plugins are coming later: tools other people make that add to the Studio, added by you as files, never downloaded on their own.",
        theme::SOFT,
        4,
    );
    c.button(
        [x + 20., y + 118., 150., 34.],
        "Tutorials",
        Some(Icon::Play),
        Btn::Plain,
        Some(Ui::Go(Place::Tutorials)),
    );
    c.button(
        [x + 180., y + 118., 160., 34.],
        "Documentation",
        Some(Icon::Text),
        Btn::Plain,
        Some(Ui::Docs),
    );
}

fn about(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    let y = title(c, m, "About KH2 Mod Studio", Icon::Info);
    let x = m[0] + 28.;
    let w = (m[2] - 56.).min(680.);
    let lines = [
        format!(
            "KH2 Mod Studio {} · a mod maker for Kingdom Hearts II Final Mix, part of KH2 Re:Written.",
            env!("CARGO_PKG_VERSION")
        ),
        "An unofficial fan project, not affiliated with Square Enix or Disney.".to_owned(),
        "The Kingdom Hearts II logo and art shown here are read from your own installed copy of the game while the Studio runs. None of them come with this program.".to_owned(),
        "A mod made here holds only your changes, never the game's own files. Sharing means exporting a .kh2mod file; nothing is uploaded.".to_owned(),
        "It makes mods; it does not install or manage them. The game's own Mods screen turns mods on and off.".to_owned(),
    ];
    let mut ly = y;
    for line in lines {
        ly += c.para(Face::Plain, 14., [x, ly], w, &line, theme::SOFT, 3) + 10.;
    }
    c.button(
        [x, ly + 6., 170., 34.],
        "Documentation",
        Some(Icon::Text),
        Btn::Plain,
        Some(Ui::Docs),
    );
}
