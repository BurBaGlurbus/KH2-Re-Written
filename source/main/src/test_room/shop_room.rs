//! The shop's host side: FUN_1403aabe0's signal opens the mode (FUN_1401518e0,
//! FUN_14029b600) over the paused field, as the camp does, and the screen's
//! trades go back to the stock and the save when it closes.
use super::camp_menu::CampRes;
use super::room_area::{AreaRes, RoomPart, SceneRoot};
use super::room_input::PICTURE_INDEX;
use super::room_sound::Audio;
use super::room_spawn::spawn_model;
use super::room_state::Game;
use super::{game_save, journal_model};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::collections::BTreeMap;
use std::collections::HashMap;
use visual::area_fog::FogMaterial;
use visual::overlay::Ui2dFrame;
use visual::pause_menu::shop::{self, Shop};
use visual::{field_command_menu, menu_screen, pause_menu};

/// `save+0x49e0` goods seen, `save+0x49f0` the notices shown.
const SEEN: usize = 0x49e0;
const NOTICES: usize = 0x49f0;

/// The art, loaded at the first shop.
pub struct ShopArt {
    pub menu: menu_screen::Menu2ld,
    pub sheets: [Option<usize>; 2],
}

/// What a shop reads from 03system and sys.bar.
pub struct ShopSource {
    pub table: data::shop_table::Table,
    pub prices: BTreeMap<u16, u16>,
    pub texts: shop::Texts,
    /// Each row's name, by signal.
    pub names: HashMap<i16, Vec<u8>>,
    /// `mixdata.bar` and the synthesis texts by message id.
    pub mixdata: Option<data::mixdata::MixData>,
    pub synthesis_texts: BTreeMap<u16, Vec<u8>>,
}

/// Every message synthesis shows: the screen's, the levels' and the
/// collection lists'.
pub fn synthesis_message_ids(mix: &data::mixdata::MixData) -> Vec<u16> {
    let mut ids: Vec<u16> = shop::SYNTHESIS_MESSAGES.to_vec();
    for l in &mix.levels {
        ids.extend([l.name, l.description]);
    }
    ids.extend(mix.conditions.iter().map(|c| c.text));
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Story flag 0x4837 (FUN_1402f5db0): the debug "show everything".
const SHOW_ALL: u32 = 0x4837;

/// FUN_14029f260's synthesis half: mixdata, the material list (every kind
/// 0x10 item in table order, FUN_1402ab390) and the save's block.
fn synthesis_setup(
    src: &ShopSource,
    table: &[pause_menu::items::ItemInfo],
    save: &save::data::SaveData,
    flag: impl Fn(u32) -> bool,
) -> Option<shop::SynthesisSetup> {
    use player::synthesis as s;
    let mix = src.mixdata.as_ref()?;
    let materials = table
        .iter()
        .filter(|i| i.kind == 0x10)
        .take(s::MATERIALS)
        .map(|i| s::Material {
            id: i.id,
            kind: i.amount as u8,
            rank: (i.amount >> 8) as u8,
        })
        .collect();
    let book = s::Book {
        recipes: mix
            .recipes
            .iter()
            .map(|r| s::Recipe {
                id: r.id,
                unlock: r.unlock,
                rank: r.rank,
                item: r.item,
                upgraded: r.upgraded,
                materials: r.materials.clone(),
            })
            .collect(),
        conditions: mix
            .conditions
            .iter()
            .map(|c| s::Condition {
                reward: c.reward,
                kind: c.kind,
                material_type: c.material_type,
                material_rank: c.material_rank,
                count_kinds: c.count_kinds,
                count: c.count,
                flag: c.flag,
            })
            .collect(),
        levels: mix.levels.iter().map(|l| (l.bit, l.exp)).collect(),
        per_rank: mix.exp.per_rank,
        bright: mix.exp.bright,
        recipe_flag: mix.exp.flag,
        recipe_bit: mix.exp.bit,
        materials,
    };
    Some(shop::SynthesisSetup {
        book,
        save: s::Save::read(|at| save.u8_at(at)),
        show_all: flag(SHOW_ALL),
        recipes_allowed: flag(u32::from(mix.exp.flag)),
        messages: src.synthesis_texts.clone(),
        levels: mix.levels.iter().map(|l| (l.name, l.description)).collect(),
        conditions: mix.conditions.iter().map(|c| c.text).collect(),
        story_flags: Vec::new(),
    })
}

impl ShopSource {
    pub const MESSAGES: [u32; 30] = [
        0x8acc, 0x8acd, 0xbbb5, 0x8ace, 0x8ad1, 0x8ad2, 0xbbb6, 0x8ad3, 0x8ad6, 0xc88f, 0x8ad4,
        0x8ad7, 0x8ad8, 0x8ad9, 0x8adb, 0x8ad0, 0x8acf, 0x9fcf, 0xc401, 0xc402, 0x8ad5, 0xc648,
        0xc649, 0xc64a, 0xc64b, 0xc651, 0xc652, 0xc653, 0xc654, 0xc64c,
    ];

    /// `m` in `MESSAGES`' order.
    pub fn texts(m: Vec<Vec<u8>>) -> shop::Texts {
        let mut m = m.into_iter();
        let mut next = || m.next().unwrap_or_default();
        shop::Texts {
            rows: [next(), next(), next(), next()],
            helps: [next(), next(), next(), next()],
            munny: next(),
            none: next(),
            stock: next(),
            how_many: [next(), next()],
            sure: [next(), next()],
            no: next(),
            yes: next(),
            ok: next(),
            notice: [next(), next()],
            total: next(),
            stats: std::array::from_fn(|_| next()),
        }
    }
}

/// `KH2RW_TOUR_SHOP=<tick>:<signal>[:<munny>]`: a shop opens then, in a tour.
fn tour_request(tick: u64) -> Option<(i16, Option<u32>)> {
    let v = visual::env::var("KH2RW_TOUR_SHOP")?;
    let mut parts = v.split(':');
    if parts.next()?.parse::<u64>().ok()? != tick {
        return None;
    }
    let signal = i16::from_str_radix(parts.next()?.trim_start_matches("0x"), 16).ok()?;
    Some((signal, parts.next().and_then(|m| m.parse().ok())))
}

fn load_art(
    c: &mut CampRes,
    frame: &mut Ui2dFrame,
    images: &mut Assets<Image>,
) -> Result<(), String> {
    if c.shop_art.is_some() {
        return Ok(());
    }
    let source = c.picture_source.clone().ok_or("no selected source")?;
    let library = data::path_lookup::Library::open(&source).map_err(|e| e.to_string())?;
    let found = library
        .find("menu/us/itemshop.2ld")
        .ok_or("itemshop.2ld is not in the installed packages")?;
    let mut menu = menu_screen::load(&source, found.index, found.ordinal, found.name_hash)
        .map_err(|e| e.to_string())?;
    let mut sheets = [None, None];
    for (k, slot) in sheets.iter_mut().enumerate() {
        let scale = menu.texture_for(k, k).map(|(_, s)| s);
        if let (Some(t), Some(scale)) = (menu.replacements.get_mut(k).and_then(Option::take), scale)
        {
            *slot = Some(frame.add_sheet(images, t.rgba, t.size, scale));
        }
    }
    c.shop_art = Some(ShopArt { menu, sheets });
    Ok(())
}

/// The party list (FUN_1402fc300): Sora, then the members, each with the name
/// of its face (`menu/shopface/<model>.bin`, by FUN_1403e3180's object).
fn members(c: &CampRes, game: &Game) -> Vec<(shop::Member, String)> {
    let mut out = vec![(
        shop::Member {
            equipment: c.equipment.clone(),
            sora: true,
        },
        "p_ex100".to_owned(),
    )];
    for m in &game.party {
        let s = &m.save;
        let list = |v: &[u16]| v.iter().copied().filter(|&i| i != 0).collect::<Vec<_>>();
        let equipment = pause_menu::items::Equipment {
            character: m.kind.character,
            weapon: s.weapon,
            armor: list(&s.armor),
            accessories: list(&s.accessories),
            items: list(&s.items),
            ..Default::default()
        };
        out.push((
            shop::Member {
                equipment,
                sora: false,
            },
            m.kind.name.to_lowercase(),
        ));
    }
    out
}

/// FUN_1401518e0 and FUN_1402a0440: the signal raised, the screen opens.
pub fn open(
    camp: Option<ResMut<CampRes>>,
    mut game: ResMut<Game>,
    area: Option<ResMut<AreaRes>>,
    mut audio: ResMut<Audio>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut c) = camp else { return };
    let c = &mut *c;
    let mut area = area;
    // A closed synthesis' shop unlocks (FUN_1403e3930).
    if !c.shop_flags.is_empty()
        && let Some(a) = area.as_deref_mut()
    {
        let p = a.source.progress_mut();
        for f in std::mem::take(&mut c.shop_flags) {
            if f >= 0 {
                p.set(f as u32);
            }
        }
    }
    if let Some((signal, munny)) = tour_request(game.tick) {
        game.menu_asks.shop_wanted = Some(signal);
        if let (Some(m), Some(rt)) = (munny, game.enemy.as_mut()) {
            rt.munny = m;
        }
    }
    let Some(signal) = game.menu_asks.shop_wanted else {
        return;
    };
    // FUN_1401515c0: refused while an overlay is up.
    if c.menu_up() {
        return;
    }
    game.menu_asks.shop_wanted = None;
    if let Err(e) = load_art(c, &mut frame, &mut images) {
        game.event(serde_json::json!({"event":"shop_refused","signal":signal,"error":e}));
        return;
    }
    let Some(src) = c.source.shop.as_ref() else {
        return;
    };
    let table = &c.source.items.table;
    let kind = |id: u16| table.iter().find(|r| r.id == id).map(|r| r.kind);
    let Some(row) = src.table.row(signal) else {
        return;
    };
    // FUN_1402fba40's first step: the visited flag.
    let goods = match area.as_deref_mut() {
        Some(a) => {
            let p = a.source.progress_mut();
            if row.visited >= 0 && !p.test(row.visited as u32) {
                p.set(row.visited as u32);
            }
            src.table.goods(signal, |f| p.test(f as u32), kind)
        }
        None => src.table.goods(signal, |_| false, kind),
    };
    let Some(mut goods) = goods else { return };
    // [rewrite design] What code mods add to or take from this shop
    // (`shop_stock`).
    super::mod_progress::shop_changes(
        &game.mod_ui.progress.shop_stock,
        signal,
        kind,
        &mut goods.items,
    );
    let party = members(c, &game);
    let mut seen = [0u8; 0x10];
    for (k, b) in seen.iter_mut().enumerate() {
        *b = game.save.base.u8_at(SEEN + k);
    }
    let mut stock = game.items.as_ref().map_or(&c.stock, |i| &i.stock).clone();
    // [Tour aid] `KH2RW_TOUR_STOCK=<n>`: a workshop opened by the tour hands
    // over n of every material the stock lacks and one of every recipe, so a
    // synthesis can be made without a battle first; materials already in the
    // stock (won in battle) keep their own counts.
    if goods.synthesize
        && let Some(n) = visual::env::var("KH2RW_TOUR_STOCK").and_then(|v| v.parse::<u8>().ok())
    {
        for i in table.iter().filter(|i| i.kind == 0x10) {
            stock.entry(i.id).or_insert(n);
        }
        for r in src.mixdata.iter().flat_map(|m| &m.recipes) {
            stock.entry(r.id).or_insert(1);
        }
    }
    let data = shop::Data {
        name: src.names.get(&signal).cloned().unwrap_or_default(),
        texts: src.texts.clone(),
        table: table.clone(),
        stats: c.source.equip_stats.clone(),
        prices: src.prices.clone(),
        goods: goods.items.clone(),
        buy_sell: goods.buy_sell,
        synthesize: goods.synthesize,
        own_goods: goods.own_goods,
        stock,
        munny: game.enemy.as_ref().map_or(0, |rt| rt.munny),
        seen,
        watch: src.table.watch.clone(),
        notices: game.save.base.u8_at(NOTICES),
        members: party.iter().map(|m| m.0.clone()).collect(),
        picture_sequence: c.source.picture_sequence.clone(),
        model: (row.model, [row.x, row.y], row.height),
        synthesis: if goods.synthesize {
            let flag = |f: u32| area.as_deref().is_some_and(|a| a.source.progress().test(f));
            synthesis_setup(src, table, &game.save.base, flag).map(|mut s| {
                // [Tour aid] with `KH2RW_TOUR_STOCK` the story's recipe flag
                // (mixdata's 0x814) counts as set, so the recipes are handed
                // over and one can be made.
                s.recipes_allowed |= visual::env::is_set("KH2RW_TOUR_STOCK");
                s
            })
        } else {
            None
        },
    };
    let Some(art) = c.shop_art.as_ref() else {
        return;
    };
    let (screen, sounds) = Shop::open(&art.menu.layout, data);
    c.shop = Some(screen);
    c.underneath = Some(super::camp_menu::Underneath::of(&game, &c.stock));
    // FUN_14029baf0: each member's face.
    c.shop_faces.clear();
    if let Some(source) = c.picture_source.clone() {
        for (_, name) in &party {
            let path = format!("menu/shopface/{name}.bin");
            let mut sheet = c.art_sheets.faces.get(&path).copied();
            if sheet.is_none()
                && let Ok(Some(t)) = menu_screen::load_imgd(&source, PICTURE_INDEX, &path)
            {
                let added = frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale);
                c.art_sheets.faces.insert(path, added);
                sheet = Some(added);
            }
            c.shop_faces.push(sheet);
        }
    }
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"shop_open","tick":tick,"signal":signal,
        "goods":goods.items,"buy_sell":goods.buy_sell,"synthesize":goods.synthesize}),
    );
    play(&mut audio, &mut game, &sounds);
}

fn play(audio: &mut Audio, game: &mut Game, sounds: &[u32]) {
    let tick = game.tick;
    for &n in sounds {
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":n,"cause":"shop"}));
        let Audio { output, banks, .. } = audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
}

/// The screen's frame while it's up (FUN_14029dd40, FUN_14029bfe0). Returns
/// true while it holds the pad.
pub fn tick(
    c: &mut CampRes,
    game: &mut Game,
    audio: &mut Audio,
    frame: &mut Ui2dFrame,
    images: &mut Assets<Image>,
) -> bool {
    let (Some(screen), Some(art)) = (c.shop.as_mut(), c.shop_art.as_ref()) else {
        return false;
    };
    screen.pictures.loaded = c
        .picture_sheets
        .iter()
        .filter(|(_, s)| s.is_some())
        .map(|(&id, _)| id)
        .collect();
    screen.held = c.pad.held;
    let sounds = screen.frame(&art.menu.layout, c.pad.pressed, c.pad.repeat);
    super::other_players::count_held_tick(game);
    play(audio, game, &sounds);
    // The log follows synthesis' states, so a tour can tell a recipe made
    // and a level gained from the screen's own state.
    type Progress = Option<(u8, u8, u8, u32, u64)>;
    static LAST: std::sync::Mutex<Progress> = std::sync::Mutex::new(None);
    if let (Some(now), Ok(mut last)) = (screen.synthesis_progress(), LAST.lock())
        && *last != Some(now)
    {
        *last = Some(now);
        let (state, category, level, exp, made) = now;
        let tick = game.tick;
        game.event(serde_json::json!({"event":"synthesis_state","tick":tick,
            "state":state,"category":category,"level":level,"exp":exp,"made":made}));
    }
    let wanted = screen.pictures.wanted.take();
    if let (Some(id), Some(source)) = (wanted, c.picture_source.clone())
        && !c.picture_sheets.contains_key(&id)
    {
        let path = format!("itempic/item-{id:03}.imd");
        let sheet = match menu_screen::load_imgd(&source, PICTURE_INDEX, &path) {
            Ok(Some(t)) => Some(frame.add_sheet(images, t.rgba, t.size, t.texel_scale)),
            _ => None,
        };
        c.picture_sheets.insert(id, sheet);
    }
    // (A blow that fells him in another player's fight puts the shop away.)
    let fell = game.sora.player.dead() && super::other_players::lies_on(game);
    if screen.done() || fell {
        let Some(screen) = c.shop.take() else {
            return false;
        };
        close(c, game, screen.data);
    }
    true
}

/// The stock, munny and marks go back (FUN_1403c3fe0, FUN_1403c4a40 wrote them
/// as they happened).
fn close(c: &mut CampRes, game: &mut Game, mut data: shop::Data) {
    if let Some(under) = c.underneath.take() {
        let now = super::camp_menu::Underneath::of(game, &c.stock);
        data.stock = under.stock(&now, data.stock);
        data.munny = under.munny(&now, data.munny);
    }
    let before = game.items.as_ref().map_or(&c.stock, |i| &i.stock).clone();
    match game.items.as_mut() {
        Some(i) => i.stock = data.stock,
        None => c.stock = data.stock,
    }
    if let Some(rt) = game.enemy.as_mut() {
        rt.munny = data.munny;
    }
    for (k, &b) in data.seen.iter().enumerate() {
        game.save.base.set_u8(SEEN + k, b);
    }
    game.save.base.set_u8(NOTICES, data.notices);
    if let Some(s) = data.synthesis {
        s.save.write(|at, v| game.save.base.set_u8(at, v));
        // The journal's Synthesis Notes read the save the game keeps
        // (FUN_1403397b0); the camp's copy follows the block just written.
        c.journal_save.synthesis = game_save::JournalSave::synthesis(&game.save.base);
        c.shop_flags.extend(s.story_flags);
        // `--save-dump <file>`: the save image as the workshop left it (tests).
        if let Some(path) = &game.save.dump {
            let mut image = game.save.base.clone();
            image.seal();
            if let Err(e) = std::fs::write(path, image.bytes()) {
                eprintln!("Save dump rejected: {e}");
            }
        }
        game.event(
            serde_json::json!({"event":"synthesis_close","exp":s.save.exp,
            "level":s.save.level,"made":s.save.made}),
        );
    }
    obtained(c, game, &before);
    let (tick, munny) = (game.tick, data.munny);
    game.event(serde_json::json!({"event":"shop_close","tick":tick,"munny":munny}));
}

/// FUN_1403c3fe0's side effects for each item the trades raised, by item
/// type: a consumable joins the first-consumables list (FUN_1403c47a0), and
/// the very first fills shortcut 4; a spell's first element takes the first
/// empty shortcut of the three before it; a form is owned, Anti's counter
/// starts again, and Valor, Master and Final take the first Keyblade in stock
/// into an empty slot (out of the stock). Torn pages and the Atlantica checks
/// follow the stock (`chest::sync_holdings`). [I] The screen's trades are
/// replayed at the close, by item id, not in the order they were made.
fn obtained(c: &mut CampRes, game: &mut Game, before: &BTreeMap<u16, u8>) {
    let after = game.items.as_ref().map_or(&c.stock, |i| &i.stock).clone();
    let raised: Vec<(u16, u8)> = after
        .iter()
        .filter(|&(id, &n)| n > before.get(id).copied().unwrap_or(0))
        .map(|(&id, _)| (id, before.get(&id).copied().unwrap_or(0)))
        .collect();
    if raised.is_empty() {
        return;
    }
    for &(id, _) in &raised {
        crate::mods::code::note(code_mods::frame::event::ITEM_OBTAINED, i32::from(id), 3);
    }
    item_steps(Some(&mut *c), game, &raised);
    let first: Vec<u16> = (0..save::state::FIRST_CONSUMABLE_COUNT)
        .map(|k| {
            game.save
                .base
                .u16_at(save::state::FIRST_CONSUMABLES + k * 2)
        })
        .collect();
    let (tick, shortcuts) = (game.tick, c.shortcuts);
    game.event(serde_json::json!({"event":"shop_obtained_done","tick":tick,
        "shortcuts":shortcuts,"first_consumables":first,
        "forms":game.drive.as_ref().map(|d| d.forms.owned)}));
}

/// FUN_1403c3fe0's steps by item type, for items just given (each with the
/// count it had before): the shop's trades, a chest's item (FUN_1403c3f00
/// runs them for the stock, and FUN_1403c47a0 for a consumable put in Sora's
/// slots). The shortcuts are Sora's record's, kept in step with the camp's.
pub fn item_steps(mut camp: Option<&mut CampRes>, game: &mut Game, given: &[(u16, u8)]) {
    let records = game.save.items.clone();
    let held = game.sora_record.shortcuts;
    let mut shortcuts = held;
    let mut spells = false;
    for &(id, had) in given {
        let Some(r) = records.iter().find(|r| r.id == id) else {
            continue;
        };
        match r.kind {
            0 => first_consumable(game, &mut shortcuts, r),
            0x12 if had == 0 && r.flags & 1 == 0 => {
                spells = true;
                if let Some(s) = shortcuts[..3].iter_mut().find(|s| **s == 0) {
                    *s = r.command;
                }
            }
            0x12 => spells = true,
            0x15 => obtain_form(camp.as_deref_mut(), game, &records, id),
            _ => {}
        }
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"item_obtained","tick":tick,"item":id,
            "kind":r.kind,"had":had}),
        );
    }
    // The owned spells and the shortcuts' tiers follow the stock, as the
    // camp's close does (FUN_1403f2290).
    if spells && let Some(m) = game.magic.as_mut() {
        let stock = game
            .items
            .as_ref()
            .map(|i| &i.stock)
            .or(camp.as_deref().map(|c| &c.stock));
        for (t, item) in super::camp_load::ELEMENT_ITEMS.iter().enumerate() {
            m.levels[t] = stock.and_then(|s| s.get(item)).copied().unwrap_or(0);
        }
        shortcuts = m.current_shortcuts(shortcuts);
    }
    if shortcuts != held {
        game.sora_record.shortcuts = shortcuts;
        if let Some(c) = camp {
            c.shortcuts = shortcuts;
        }
    }
}

/// FUN_1403c47a0: with the list still empty and shortcut 4 free, the item's
/// command takes shortcut 4; the item then joins the list unless it holds it.
fn first_consumable(game: &mut Game, shortcuts: &mut [u16; 4], r: &data::item_table::Item) {
    use save::state::{FIRST_CONSUMABLE_COUNT, FIRST_CONSUMABLES};
    let base = &mut game.save.base;
    let at = |k: usize| FIRST_CONSUMABLES + k * 2;
    if base.u16_at(at(0)) == 0 && shortcuts[3] == 0 {
        shortcuts[3] = r.command;
    }
    for k in 0..FIRST_CONSUMABLE_COUNT {
        match base.u16_at(at(k)) {
            0 => {
                base.set_u16(at(k), r.id);
                return;
            }
            v if v == r.id => return,
            _ => {}
        }
    }
}

/// FUN_1403c3fe0 for a form item (type 0x15): owned, with the first Keyblade
/// in stock (item order, FUN_1403e3960) taken into an empty Valor, Master or
/// Final slot.
fn obtain_form(
    camp: Option<&mut CampRes>,
    game: &mut Game,
    records: &[data::item_table::Item],
    id: u16,
) {
    use player::forms::{FINAL, FORM_ITEMS, MASTER, VALOR};
    let Some(form) = FORM_ITEMS.iter().position(|&i| i == id && i != 0) else {
        return;
    };
    let form = form as u8;
    let Some(d) = game.drive.as_mut() else {
        return;
    };
    let empty = d.forms.record(form).is_some_and(|r| r.keyblade == 0);
    let mut keyblade = 0;
    if empty && matches!(form, VALOR | MASTER | FINAL) {
        let stock = match (game.items.as_mut(), camp) {
            (Some(i), _) => &mut i.stock,
            (None, Some(c)) => &mut c.stock,
            (None, None) => return,
        };
        if let Some(r) = records
            .iter()
            .find(|r| r.kind == 2 && stock.get(&r.id).is_some_and(|&n| n > 0))
        {
            keyblade = r.id;
            if let Some(n) = stock.get_mut(&r.id) {
                *n -= 1;
            }
        }
    }
    d.forms.obtain(form, keyblade);
    let main = d.main_weapon;
    d.keyblades_changed(main);
}

/// A SHOP_POINT's model at its placement, looping its motion 0: the
/// placement's own object (SHOP_POINT 0x4a1, a Moogle under its balloon, or
/// SHOP_POINT_LOW 0x882). Its class (FUN_14041a490) isn't traced past the
/// constructor: [I] it stands and plays. Its sub-object, the Moogle 0x487,
/// stands in when the own model doesn't load.
const MOOGLE: u16 = 0x487;

/// A placement and its model's load.
type PointLoad = (
    Vec3,
    f32,
    std::thread::JoinHandle<Result<journal_model::Loaded, String>>,
);

#[derive(Default, Resource)]
pub struct ShopPoints {
    key: Option<(u8, u8, usize)>,
    loading: Vec<PointLoad>,
    shown: Vec<ShownPoint>,
}

struct ShownPoint {
    root: Entity,
    loaded: journal_model::Loaded,
    indices: Vec<Vec<u32>>,
    time: f32,
    tick: u64,
}

#[derive(Component)]
pub struct ShopPointPart {
    point: usize,
    ordinal: usize,
}

/// `shop_points`'s system parameters.
#[derive(SystemParam)]
pub struct ShopPointsParams<'w, 's> {
    commands: Commands<'w, 's>,
    points: ResMut<'w, ShopPoints>,
    game: Res<'w, Game>,
    camp: Option<Res<'w, CampRes>>,
    area: Option<Res<'w, AreaRes>>,
    world: Option<Res<'w, SceneRoot>>,
    parts: Query<'w, 's, (&'static ShopPointPart, &'static Mesh3d)>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    images: ResMut<'w, Assets<Image>>,
}

pub fn shop_points(params: ShopPointsParams) {
    let ShopPointsParams {
        mut commands,
        mut points,
        game,
        camp,
        area,
        world,
        parts,
        mut meshes,
        mut materials,
        mut images,
    } = params;
    let (Some(area), Some(camp), Some(world)) = (area, camp, world) else {
        return;
    };
    let a = &area.current;
    let key = (a.world, a.area, a.shop_points.len());
    if points.key != Some(key) {
        points.key = Some(key);
        for p in std::mem::take(&mut points.shown) {
            commands.entity(p.root).despawn();
        }
        points.loading.clear();
        if let (Some(source), Some(j)) = (&camp.picture_source, &camp.journal_source) {
            for &(object, at, yaw) in &a.shop_points {
                let (source, objects) = (source.clone(), j.objects.clone());
                let thread = std::thread::spawn(move || {
                    journal_model::load(&source, &objects, object, 0)
                        .or_else(|e| {
                            eprintln!("Shop point {object:#x}: {e}; its Moogle stands in");
                            journal_model::load(&source, &objects, MOOGLE, 0)
                        })
                        .map_err(|e| e.to_string())
                });
                points.loading.push((at, yaw, thread));
            }
        }
    }
    let mut waiting = Vec::new();
    for (at, yaw, thread) in std::mem::take(&mut points.loading) {
        if !thread.is_finished() {
            waiting.push((at, yaw, thread));
            continue;
        }
        let loaded = match thread.join() {
            Ok(Ok(l)) => l,
            Ok(Err(e)) => {
                eprintln!("Shop point rejected: {e}");
                continue;
            }
            Err(_) => continue,
        };
        let Some(pose) = journal_model::positions(&loaded, 0.) else {
            continue;
        };
        let root = commands
            .spawn((
                RoomPart,
                ChildOf(world.0),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
            ))
            .id();
        let point = points.shown.len();
        let pose: Vec<Vec3> = pose.into_iter().collect();
        for (ordinal, entity) in spawn_model(
            &mut commands,
            &loaded.model,
            &pose,
            root,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            if let Some(entity) = entity {
                commands
                    .entity(entity)
                    .insert(ShopPointPart { point, ordinal });
            }
        }
        let indices = loaded
            .model
            .parts
            .iter()
            .map(|p| p.indices.clone())
            .collect();
        points.shown.push(ShownPoint {
            root,
            loaded,
            indices,
            time: 0.,
            tick: game.tick,
        });
    }
    points.loading = waiting;
    for p in &mut points.shown {
        for _ in p.tick..game.tick {
            p.time = journal_model::clock(p.time, p.loaded.total, p.loaded.back);
        }
        p.tick = game.tick;
    }
    let poses: Vec<_> = points
        .shown
        .iter()
        .map(|p| journal_model::positions(&p.loaded, p.time))
        .collect();
    for (part, handle) in &parts {
        let (Some(p), Some(Some(pose))) = (points.shown.get(part.point), poses.get(part.point))
        else {
            continue;
        };
        if let Some(indices) = p.indices.get(part.ordinal) {
            visual::room::set_positions(
                &mut meshes,
                &handle.0,
                indices.iter().map(|&i| pose[i as usize].to_array()),
            );
        }
    }
}

pub fn present(c: &CampRes, frame: &mut Ui2dFrame, font: &field_command_menu::Font) {
    let (Some(screen), Some(art)) = (c.shop.as_ref(), c.shop_art.as_ref()) else {
        return;
    };
    for (sheet, quads) in screen.draw(&art.menu.layout, font) {
        let slot = match sheet {
            shop::Sheet::Image(k) => art.sheets.get(k).copied().flatten(),
            shop::Sheet::Font => Some(c.font_sheet),
            shop::Sheet::Icon => Some(c.icon_sheet),
            shop::Sheet::Model => c.journal_sheets.model,
            shop::Sheet::Picture(id) => c.picture_sheets.get(&id).copied().flatten(),
            shop::Sheet::Face(i) => c.shop_faces.get(i).copied().flatten(),
        };
        if let Some(slot) = slot {
            frame.draws.push((slot, quads));
        }
    }
}
