//! The flight's HUD (`visual::gummi_hud`) on `gumibattle/sprite/us/sprite.bar`,
//! stepped with the flight's tick and laid on the 2D layer.

use super::{Flight, destroyed_count};
use bevy::prelude::*;
use data::{path_lookup::Library, probe_source::ProbeSource};
use visual::gummi_hud::{FlightHud, Numbers};
use visual::gummi_item_window::ItemWindow;
use visual::gummi_result::{ResultEvent, ResultInput, ResultPanel};
use visual::gummi_treasure::{Entry, TreasureList};
use visual::menu_screen::Menu2ld;
use visual::overlay::Ui2dFrame;
use visual::world_map_menu::Sheet;

/// The sprite set FUN_1401f3270's system loads (the result panel's).
const SPRITES: &str = "gumibattle/sprite/us/sprite.bar";

#[derive(Resource, Default)]
pub struct Hud {
    menu: Option<Menu2ld>,
    hud: FlightHud,
    /// Each image's sheet on the 2D layer, once uploaded.
    sheets: Option<Vec<Option<usize>>>,
    /// The mission window of the opening (gb::MENU_RESULT), and whether it
    /// was opened already.
    window: Option<ResultPanel>,
    window_shown: bool,
    /// The route's name (sys `route_name`) and the system font the window's
    /// text draws with, and its sheet once uploaded.
    route_name: Vec<u8>,
    font: Option<visual::hud::SystemFont>,
    font_sheet: Option<usize>,
    /// The Treasure List: the box's label (message 0x184b), the level's
    /// treasures and rank prizes, the list once the window is up, and the
    /// font's icon plane its texts' icons draw from.
    treasure_label: Vec<u8>,
    treasures: Vec<Entry>,
    prizes: [Option<Entry>; 6],
    treasure: Option<TreasureList>,
    icons: Option<visual::hud::SystemFont>,
    icon_sheet: Option<usize>,
    /// Every row of the list by its bit, and the item window
    /// (FUN_140233580) a treasure picked up opens.
    by_bit: Vec<(u32, Entry)>,
    item_window: ItemWindow,
}

/// The box's label (FUN_140238500).
const TREASURE_LABEL: u32 = 0x184b;

/// The list's label, its left panel's rows, the rank prizes, and every
/// row by its bit.
type Entries = (Vec<u8>, Vec<Entry>, [Option<Entry>; 6], Vec<(u32, Entry)>);

/// `gumibattle/treasure.bin` for this route and level as the list shows it
/// (FUN_140208240, FUN_1402082e0 with 0x1405b5550's slots 6, 5, .. 0), with
/// each item's name and kind icon (`gumibattle/item.bin`, FUN_1402093c0 /
/// FUN_140209340) from `msg/us/gumi.bar` and its bit in the handed-over save
/// (DAT_1409ba810). Returns the box's label, the left list (the first
/// clear's prize, then the treasures by place) and the prizes by
/// FUN_1402082e0's argument 1..=6, and every row by its bit (the item
/// window's text). [I] The route byte is the flight's route
/// less one, as rank.bin's.
fn treasure_entries(
    source: &ProbeSource,
    library: &mut Library,
    route: u8,
    level: u8,
    ex: bool,
    save: Option<&[u8]>,
) -> Entries {
    use data::gummi_table::{read_items, read_treasure};
    let table = library
        .read("gumibattle/treasure.bin")
        .ok()
        .and_then(|b| read_treasure(&b))
        .unwrap_or_default();
    let items = library
        .read("gumibattle/item.bin")
        .ok()
        .and_then(|b| read_items(&b))
        .unwrap_or_default();
    let r = route.saturating_sub(1);
    let prize_level = gummi::rules::table_level(level, ex);
    const SLOTS: [u8; 7] = [6, 5, 4, 3, 2, 1, 0];
    let prize = |n: usize| {
        table
            .iter()
            .find(|t| t.route == r && t.level == prize_level && t.stage == 0 && t.slot == SLOTS[n])
    };
    let treasure = |k: u8| {
        table
            .iter()
            .find(|t| t.route == r && t.level == level && t.stage == k)
    };
    let left: Vec<_> = prize(0)
        .into_iter()
        .chain((1..=254).filter_map(treasure))
        .collect();
    let right: [Option<&data::gummi_table::Treasure>; 6] = std::array::from_fn(|n| prize(n + 1));
    let mut ids = vec![TREASURE_LABEL];
    let item = |id: u32| items.iter().find(|i| i.id == id);
    for t in left.iter().chain(right.iter().flatten()) {
        let i = item(t.item);
        ids.push(i.map_or(0, |i| i.name));
        ids.push(data::gummi_table::item_icon_message(i.map(|i| i.kind)));
    }
    let texts = library
        .find("msg/us/gumi.bar")
        .map(|f| (f.index, f.ordinal, f.name_hash))
        .and_then(|(i, o, h)| visual::hud::load_messages_optional(source, i, o, h, &ids).ok())
        .unwrap_or_default();
    let text = |k: usize| texts.get(k).cloned().flatten().unwrap_or_default();
    let mut k = 1;
    let mut entry = |t: &data::gummi_table::Treasure| {
        let e = Entry {
            name: text(k),
            icon: text(k + 1),
            obtained: save.is_some_and(|s| gummi::record::obtained(s, t.bit)),
            found: false,
        };
        k += 2;
        e
    };
    let bits: Vec<u32> = left
        .iter()
        .chain(right.iter().flatten())
        .map(|t| t.bit)
        .collect();
    let left: Vec<Entry> = left.into_iter().map(&mut entry).collect();
    let right = right.map(|t| t.map(&mut entry));
    let by_bit = bits
        .into_iter()
        .zip(left.iter().chain(right.iter().flatten()).cloned())
        .collect();
    (text(0), left, right, by_bit)
}

pub fn load(
    source: &ProbeSource,
    library: &mut Library,
    route: u8,
    level: u8,
    ex: bool,
    save: Option<&[u8]>,
) -> Hud {
    let (treasure_label, treasures, prizes, by_bit) =
        treasure_entries(source, library, route, level, ex, save);
    let menu = library
        .find(SPRITES)
        .ok_or_else(|| format!("{SPRITES} is not in the installed packages").into())
        .and_then(|f| visual::menu_screen::load(source, f.index, f.ordinal, f.name_hash));
    let find = |name: &str| {
        library
            .find(name)
            .map(|f| (f.index, f.ordinal, f.name_hash))
    };
    let mut planes = find("msg/us/fontimage.bar")
        .zip(find("msg/us/fontinfo.bar"))
        .map(|(image, info)| {
            visual::hud::load_fonts(source, image, info, &[b"sys\0", b"icon"])
                .into_iter()
                .map(|p| {
                    p.map_err(|e| eprintln!("Gummi window font unavailable: {e}"))
                        .ok()
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter();
    let (font, icons) = (planes.next().flatten(), planes.next().flatten());
    let id = ::world_map::gummi::route_name(route) & 0x7fff;
    let route_name = find("msg/us/sys.bar")
        .and_then(|(i, o, h)| visual::hud::load_messages_optional(source, i, o, h, &[id]).ok())
        .and_then(|mut t| t.pop().flatten())
        .unwrap_or_default();
    match menu {
        Ok(menu) => Hud {
            menu: Some(menu),
            route_name,
            font,
            treasure_label,
            treasures,
            prizes,
            icons,
            by_bit,
            ..Hud::default()
        },
        Err(e) => {
            eprintln!("Gummi HUD unavailable: {e}");
            Hud::default()
        }
    }
}

/// The mission window (FUN_1402378a0 states 4, 5 and 9) for one tick: it
/// opens with the opening's state 2 while the ship idles and fades out at
/// the launch or the skip. Its sounds go to the flight's list.
pub fn window_tick(mut flight: ResMut<Flight>, mut hud: ResMut<Hud>) {
    let f = &mut *flight;
    let Hud {
        menu,
        window,
        window_shown,
        route_name,
        treasure_label,
        treasures,
        prizes,
        treasure,
        by_bit,
        item_window,
        ..
    } = &mut *hud;
    let Some(menu) = menu.as_ref() else {
        return;
    };
    let seqs = &menu.layout.sequences;
    // FUN_140208cd0's state 3: FUN_140233820 on the treasure picked up.
    for (bit, item) in std::mem::take(&mut f.treasures.picked) {
        let e = by_bit.iter().find(|(b, _)| *b == bit).map(|(_, e)| e);
        item_window.open(
            gummi::treasure::Notice::Treasure,
            e.map_or_else(Vec::new, |e| e.icon.clone()),
            e.map_or_else(Vec::new, |e| e.name.clone()),
        );
        f.log.push(
            serde_json::json!({"event":"gummi_item_window","tick":f.tick,
            "bit":bit,"item":item,"named":e.is_some()}),
        );
    }
    item_window.tick(seqs, 1.);
    if f.window && !*window_shown {
        *window_shown = true;
        let saved = f.saved.unwrap_or_default();
        let first = f.saved.is_none_or(|m| m.level == 1 && !m.cleared);
        // FUN_140238a30: a target while the saved rank is below the top.
        let target = f.rank.row.as_ref().and_then(|r| {
            (saved.rank < gummi::rules::max_rank(f.level))
                .then(|| gummi::rules::shown_threshold(saved.rank, &r.thresholds).max(0) as u32)
        });
        let kind = f.rank.row.as_ref().map_or(f.level - 1, |r| r.kind);
        *treasure = Some(TreasureList::new(
            first,
            f.ex,
            treasures.clone(),
            prizes.clone(),
        ));
        *window = Some(ResultPanel::window(ResultInput {
            route_name: route_name.clone(),
            level: f.level,
            ex: f.ex,
            kind,
            run: gummi::Mission::default(),
            saved,
            first,
            target,
        }));
        if let Some(w) = window.as_mut() {
            w.treasure_label = Some(treasure_label.clone());
        }
        f.log.push(
            serde_json::json!({"event":"gummi_window_open","tick":f.tick,
            "first":first,"kind":kind,"target":target,"saved_rank":saved.rank}),
        );
    }
    let Some(w) = window.as_mut() else {
        // The list's close plays on past the window's.
        if let Some(t) = treasure.as_mut() {
            f.sounds.extend(t.tick(seqs, 0));
        }
        return;
    };
    let mut list_sounds = Vec::new();
    if !f.window {
        // FUN_1402381c0: the close also closes the list.
        if let Some(t) = treasure.as_mut()
            && f.treasure_open
        {
            list_sounds.extend(t.close());
        }
        f.treasure_open = false;
        w.close();
    } else {
        // FUN_140238500 while the window is up: Triangle opens or closes
        // the list. [Tour aid] KH2RW_GUMMI_TREASURE_KEYS=<tick>:<hex bits>,...
        // presses on the flight pad at those ticks.
        let extra = visual::env::var("KH2RW_GUMMI_TREASURE_KEYS").map_or(0, |v| {
            v.split(',')
                .filter_map(|p| p.split_once(':'))
                .filter(|(t, _)| t.trim().parse::<u64>().ok() == Some(f.tick))
                .filter_map(|(_, b)| u64::from_str_radix(b.trim(), 16).ok())
                .fold(0, |a, b| a | b)
        });
        f.treasure_pressed = f.pad.pressed | extra;
        if f.treasure_pressed & visual::gummi_treasure::pad::TOGGLE != 0
            && let Some(t) = treasure.as_mut()
        {
            if f.treasure_open {
                list_sounds.extend(t.close());
            } else {
                t.open();
            }
            f.treasure_open = !f.treasure_open;
            f.log.push(serde_json::json!({"event":"gummi_treasure_list",
                "tick":f.tick,"open":f.treasure_open}));
        }
    }
    for e in w.tick(seqs, false) {
        let ResultEvent::Sound(id) = e;
        f.sounds.push(id);
    }
    if let Some(t) = treasure.as_mut() {
        let pressed = if f.treasure_open {
            f.treasure_pressed
        } else {
            0
        };
        list_sounds.extend(t.tick(seqs, pressed));
    }
    f.sounds.extend(list_sounds);
    if w.done {
        *window = None;
        f.log
            .push(serde_json::json!({"event":"gummi_window_closed","tick":f.tick}));
    }
}

/// The HUD task's frame (FUN_140211970) after the flight's.
pub fn tick(mut flight: ResMut<Flight>, mut hud: ResMut<Hud>) {
    let f = &mut *flight;
    let Hud { menu, hud, .. } = &mut *hud;
    let Some(menu) = menu.as_ref() else {
        return;
    };
    // FUN_1401e1ba0's phase 6: the HUD opens (FUN_140211b80) 30 ticks after
    // the opening.
    if !hud_open(f) {
        return;
    }
    // The flight's phase 0xe (the goal reached) or 10 (the ship destroyed)
    // closes the HUD (FUN_140211820).
    if (f.goal.is_some() || f.failure.is_some()) && !hud.closed() {
        hud.close();
        println!(
            "{}",
            serde_json::json!({"event":"gummi_hud_close","tick":f.tick})
        );
    }
    let n = Numbers {
        medal_value: f.medal.value,
        medal_tens: f.medal.tens,
        medal_risen: f.medal.flags & 2 != 0,
        destroyed: destroyed_count(f),
        score: f.score.value,
        hp: f.ship.hp.map(|h| (h.hp as i32, h.max)),
        hp_low: f.ship.hp.is_some_and(|h| h.low()),
        hits: f.ship.hits_taken,
        hit_kind: f.ship.hp.map_or(0, |h| h.kind),
        rank: f.rank.value,
        rank_steps: f.rank.steps,
        rank_first: f.rank.first_step,
    };
    let reticle = f.lock_screen.map(|p| {
        let o = super::RETICLE_OFFSET;
        [p[0] + o[0], p[1] + o[1]]
    });
    hud.reticle(&menu.layout.sequences, f.lock.zip(reticle));
    // FUN_1401f56d0: the view-turn alert's marks.
    let sounds = hud.alert(&menu.layout.sequences, f.alert, f.field.turning(), 1.);
    if f.alert != 0 {
        let (tick, bits) = (f.tick, f.alert);
        f.log.push(
            serde_json::json!({"event":"gummi_alert","tick":tick,"bits":bits,
            "sounds":sounds}),
        );
    }
    f.sounds.extend(sounds);
    hud.tick(
        &menu.layout.sequences,
        &n,
        [f.ship.offset[0], f.ship.offset[1]],
        1.,
    );
}

/// Whether the HUD has opened: [`gummi::goal::HUD_WAIT`] after the flight
/// started playing.
fn hud_open(f: &Flight) -> bool {
    f.playing_since
        .is_some_and(|t| f.tick as f32 > t as f32 + gummi::goal::HUD_WAIT)
}

/// Each image of the sprite set on the 2D layer, uploaded once.
fn upload<'a>(
    sheets: &'a mut Option<Vec<Option<usize>>>,
    menu: &mut Menu2ld,
    frame: &mut Ui2dFrame,
    images: &mut Assets<Image>,
) -> &'a Vec<Option<usize>> {
    sheets.get_or_insert_with(|| {
        (0..menu.image_sizes.len())
            .map(|k| {
                let t = menu.replacements.get_mut(k).and_then(Option::take)?;
                Some(frame.add_sheet(images, t.rgba, t.size, t.texel_scale))
            })
            .collect()
    })
}

impl Hud {
    /// The system font's sheet on the 2D layer (uploaded once) and its
    /// glyph widths.
    pub fn font(
        &mut self,
        frame: &mut Ui2dFrame,
        images: &mut Assets<Image>,
    ) -> (Option<usize>, Vec<u8>) {
        if self.font_sheet.is_none()
            && let Some(f) = self.font.as_mut()
        {
            self.font_sheet = Some(frame.add_sheet(
                images,
                std::mem::take(&mut f.rgba),
                f.size,
                f.texel_scale as f32,
            ));
        }
        let widths = self
            .font
            .as_ref()
            .map_or_else(Vec::new, |f| f.widths.clone());
        (self.font_sheet, widths)
    }
}

/// The mission window on the 2D layer, its text in the system font.
pub fn window_draw(
    mut hud: ResMut<Hud>,
    frame: Option<ResMut<Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut frame) = frame else {
        return;
    };
    let Hud {
        menu,
        sheets,
        window,
        font,
        font_sheet,
        treasure,
        icons,
        icon_sheet,
        item_window,
        ..
    } = &mut *hud;
    let Some(menu) = menu.as_mut() else {
        return;
    };
    if window.is_none()
        && !treasure.as_ref().is_some_and(TreasureList::is_open)
        && !item_window.is_open()
    {
        return;
    }
    let sheets = upload(sheets, menu, &mut frame, &mut images);
    if font_sheet.is_none()
        && let Some(f) = font.as_mut()
    {
        *font_sheet = Some(frame.add_sheet(
            &mut images,
            std::mem::take(&mut f.rgba),
            f.size,
            f.texel_scale as f32,
        ));
    }
    if icon_sheet.is_none()
        && let Some(f) = icons.as_mut()
    {
        *icon_sheet = Some(frame.add_sheet(
            &mut images,
            std::mem::take(&mut f.rgba),
            f.size,
            f.texel_scale as f32,
        ));
    }
    let widths = font.as_ref().map_or(&[][..], |f| &f.widths[..]);
    let text_font = visual::field_command_menu::Font { widths, pad: 0 };
    let seqs = &menu.layout.sequences;
    let parts = window
        .iter()
        .flat_map(|w| w.draw(seqs, &text_font))
        .chain(treasure.iter().flat_map(|t| t.draw(seqs, &text_font)))
        .chain(item_window.draw(seqs, &text_font));
    for (sheet, quads) in parts {
        let to = match sheet {
            Sheet::Image(k) => sheets.get(k).copied().flatten(),
            Sheet::Font => *font_sheet,
            Sheet::Icon => *icon_sheet,
            _ => None,
        };
        if let Some(to) = to {
            frame.draws.push((to, quads));
        }
    }
}

pub fn draw(
    flight: Res<Flight>,
    mut hud: ResMut<Hud>,
    frame: Option<ResMut<Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mut frame), true) = (frame, hud_open(&flight)) else {
        return;
    };
    let Hud {
        menu, hud, sheets, ..
    } = &mut *hud;
    let Some(menu) = menu.as_mut() else {
        return;
    };
    let sheets = upload(sheets, menu, &mut frame, &mut images);
    for (k, quads, mask) in hud.draw(&menu.layout.sequences) {
        if let Some(Some(sheet)) = sheets.get(k) {
            match mask {
                Some(mask) => frame.push_masked(*sheet, quads, mask),
                None => frame.draws.push((*sheet, quads)),
            }
        }
    }
}
