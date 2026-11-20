//! The Output panel along the bottom: everything the Studio says (what an
//! action did, checks, problems) and everything the game says while Play
//! runs, one timestamped line each, errors in red and warnings in amber.
//! Two menus narrow it (All Messages, All Contexts) and a filter box finds
//! words; Copy puts the shown lines on the clipboard for a bug report.
use super::theme::{self, Ctx, Icon};
use super::{Field, Kit, Layout, PANEL_HEAD, Purpose, Ui, actions};
use crate::launcher::paint::Face;
use std::sync::atomic::{AtomicI32, Ordering};

/// Lines kept.
const KEEP: usize = 2000;
const LINE_H: f32 = 17.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    /// A finished step (green).
    Good,
    Warn,
    Error,
}

/// Where a line came from (the "All Contexts" menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Studio,
    /// Checks of a recipe or a project against the game.
    Check,
    Game,
}

impl From {
    pub fn word(self) -> &'static str {
        match self {
            From::Studio => "Studio",
            From::Check => "Checks",
            From::Game => "Game",
        }
    }
}

impl Level {
    pub fn word(self) -> &'static str {
        match self {
            Level::Info => "Information",
            Level::Good => "Done",
            Level::Warn => "Warnings",
            Level::Error => "Errors",
        }
    }
}

pub struct Line {
    /// When, in milliseconds since 1970 (UTC); shown in local time.
    pub at: i64,
    pub text: String,
    pub level: Level,
    pub from: From,
}

#[derive(Default)]
pub struct Output {
    pub lines: Vec<Line>,
    pub level: Option<Level>,
    pub from: Option<From>,
    pub filter: String,
    /// Lines up from the newest (0: the newest shows at the bottom).
    pub back: usize,
    /// What was last said and checked, so each is written once.
    said: String,
    problem: Option<String>,
}

/// The local time's offset from UTC in seconds, read once from Windows in
/// the background (UTC until then).
static OFFSET: AtomicI32 = AtomicI32::new(i32::MIN);

fn offset() -> i64 {
    let v = OFFSET.load(Ordering::Relaxed);
    if v != i32::MIN {
        return i64::from(v);
    }
    OFFSET.store(0, Ordering::Relaxed);
    #[cfg(windows)]
    std::thread::spawn(|| {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "[int][System.TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalSeconds",
            ])
            .creation_flags(0x0800_0000)
            .output();
        if let Ok(out) = out
            && let Ok(secs) = String::from_utf8_lossy(&out.stdout).trim().parse::<i32>()
        {
            OFFSET.store(secs, Ordering::Relaxed);
        }
    });
    0
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// A moment as the local clock shows it, "16:24:11.342".
fn clock(at: i64) -> String {
    let ms = (at + offset() * 1000).rem_euclid(86_400_000);
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// One line into the Output.
pub fn say(k: &mut Kit, level: Level, from: From, text: impl Into<String>) {
    // The Output opens itself on an error (it starts hidden).
    if level == Level::Error {
        k.store.show_output = true;
    }
    let text = text.into();
    if text.trim().is_empty() {
        return;
    }
    let o = &mut k.output;
    if o.back > 0 {
        o.back += 1;
    }
    o.lines.push(Line {
        at: now_ms(),
        text,
        level,
        from,
    });
    if o.lines.len() > KEEP {
        o.lines.remove(0);
    }
}

/// Each frame: what the Studio said and the shown recipe's check are
/// written once each, and the running game's new lines are moved in.
pub fn follow(k: &mut Kit) {
    if !k.said.is_empty() && k.said != k.output.said {
        k.output.said = k.said.clone();
        let level = if k.said.starts_with("That did not work") {
            Level::Error
        } else {
            Level::Info
        };
        let said = k.said.clone();
        say(k, level, From::Studio, said);
    }
    if k.problem != k.output.problem {
        k.output.problem = k.problem.clone();
        if let Some(p) = k.problem.clone() {
            say(k, Level::Warn, From::Check, format!("Needs a fix: {p}"));
        }
    }
    let new: Vec<String> = k
        .run
        .as_ref()
        .and_then(|run| run.log.lock().ok().map(|mut l| l.drain(..).collect()))
        .unwrap_or_default();
    for line in new {
        if let Some(run) = k.run.as_mut() {
            if run.lines.len() >= 600 {
                run.lines.remove(0);
            }
            run.lines.push(line.clone());
        }
        let level = match super::tools::severity(&line) {
            2 => Level::Error,
            1 => Level::Warn,
            _ => Level::Info,
        };
        say(k, level, From::Game, line);
    }
}

/// The lines the menus and the filter leave.
pub fn shown(o: &Output) -> Vec<&Line> {
    let wanted = o.filter.to_lowercase();
    o.lines
        .iter()
        .filter(|l| o.level.is_none_or(|lv| lv == l.level))
        .filter(|l| o.from.is_none_or(|f| f == l.from))
        .filter(|l| wanted.is_empty() || l.text.to_lowercase().contains(&wanted))
        .collect()
}

pub fn wheel(k: &mut Kit, by: f32) {
    let count = shown(&k.output).len();
    let step: i32 = if by > 0. { 3 } else { -3 };
    k.output.back = (k.output.back as i32 + step).clamp(0, count.saturating_sub(1) as i32) as usize;
}

/// The shown lines as text, for the clipboard.
pub fn text(k: &Kit) -> String {
    shown(&k.output)
        .iter()
        .map(|l| format!("{}  [{}] {}", clock(l.at), l.from.word(), l.text))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A small dropdown like the mockup's: its words and a caret.
fn dropdown(c: &mut Ctx, r: [f32; 4], words: &str, act: Ui) {
    let (hot, _) = c.hit(r, act, 4.);
    c.round(r, 4., if hot { theme::RAISED } else { theme::PANEL }, 1.);
    c.round(
        theme::grow(r, -1.),
        3.,
        theme::BG_LOW,
        if hot { 0. } else { 1. },
    );
    let ty = c.mid(r[1], r[3], 12.5);
    c.write(
        Face::Plain,
        12.5,
        [r[0] + 10., ty],
        0.,
        words,
        theme::INK,
        1.,
    );
    c.icon(
        Icon::Down,
        [r[0] + r[2] - 12., r[1] + r[3] / 2.],
        8.,
        theme::SOFT,
        1.,
    );
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    let Some(r) = Layout::of(k).output else {
        return;
    };
    super::shell::panel_frame(c, r, "Output", Some(super::Panel::Output));
    let o = &k.output;
    let y = r[1] + PANEL_HEAD + 4.;
    let level = o.level.map_or("All Messages", Level::word);
    dropdown(c, [r[0] + 6., y, 128., 22.], level, Ui::OutLevelMenu);
    let from = o.from.map_or("All Contexts", From::word);
    dropdown(c, [r[0] + 140., y, 120., 22.], from, Ui::OutFromMenu);
    let typing = k
        .typing
        .as_ref()
        .filter(|t| matches!(t.purpose, Purpose::Ws(Field::OutputFilter)))
        .map(|t| t.text.as_str());
    let fw = 200.;
    c.field(
        [r[0] + r[2] - fw - 70., y, fw, 22.],
        "",
        &o.filter,
        "Filter...",
        typing,
        Ui::Type(Field::OutputFilter),
        false,
    );
    c.icon_button(
        [r[0] + r[2] - 62., y - 1., 26., 24.],
        Icon::Copy,
        "Copy the shown lines",
        false,
        Some(Ui::OutCopy),
    );
    c.icon_button(
        [r[0] + r[2] - 32., y - 1., 26., 24.],
        Icon::Close,
        "Clear the Output",
        false,
        Some(Ui::OutClear),
    );
    let list = shown(o);
    let top = y + 30.;
    let room = ((r[1] + r[3] - top - 4.) / LINE_H).max(1.) as usize;
    let end = list
        .len()
        .saturating_sub(o.back.min(list.len().saturating_sub(1)));
    let start = end.saturating_sub(room);
    let mut ly = top;
    for line in &list[start..end] {
        let colour = match line.level {
            Level::Error => theme::BAD,
            Level::Warn => theme::WARN,
            Level::Good => theme::GOOD,
            Level::Info => theme::INK,
        };
        c.write(
            Face::Mono,
            12.,
            [r[0] + 14., ly],
            0.,
            &clock(line.at),
            theme::FAINT,
            1.,
        );
        let text = c.fit(Face::Mono, 12., &line.text, r[2] - 130.);
        c.write(Face::Mono, 12., [r[0] + 112., ly], 0., &text, colour, 1.);
        ly += LINE_H;
    }
    if list.is_empty() {
        c.write(
            Face::Plain,
            12.5,
            [r[0] + 14., top],
            0.,
            "Nothing to show with these filters.",
            theme::FAINT,
            1.,
        );
    }
    if o.back > 0 {
        c.write(
            Face::Plain,
            11.5,
            [r[0] + r[2] - 12., r[1] + r[3] - 18.],
            1.,
            "scrolled up · wheel down for the newest",
            theme::FAINT,
            1.,
        );
    }
}

/// The two menus of the Output.
pub fn level_menu(k: &mut Kit) {
    let mut choices = vec![actions::choice(
        "All Messages",
        "",
        Icon::Log,
        Ui::OutLevel(None),
    )];
    for (level, icon) in [
        (Level::Error, Icon::Cross),
        (Level::Warn, Icon::Warn),
        (Level::Good, Icon::Check),
        (Level::Info, Icon::Info),
    ] {
        choices.push(actions::choice(
            level.word(),
            "",
            icon,
            Ui::OutLevel(Some(level)),
        ));
    }
    let at = Layout::of(k)
        .output
        .map(|r| [r[0] + 6., r[1] + PANEL_HEAD + 2. - (74. + 5. * 38.)]);
    actions::open_chooser(k, "Show", choices, false, at);
}

pub fn from_menu(k: &mut Kit) {
    let mut choices = vec![actions::choice(
        "All Contexts",
        "",
        Icon::Log,
        Ui::OutFrom(None),
    )];
    for (from, icon) in [
        (From::Studio, Icon::Studio),
        (From::Check, Icon::Shield),
        (From::Game, Icon::Play),
    ] {
        choices.push(actions::choice(
            from.word(),
            "",
            icon,
            Ui::OutFrom(Some(from)),
        ));
    }
    let at = Layout::of(k)
        .output
        .map(|r| [r[0] + 140., r[1] + PANEL_HEAD + 2. - (74. + 4. * 38.)]);
    actions::open_chooser(k, "Context", choices, false, at);
}
