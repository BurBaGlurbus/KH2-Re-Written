//! Each page's rows. The tabs sort the original debug menu's pages by what
//! they are for; a pinned row on Quick is the same row as on its own page.
use super::super::extension;
use super::*;
use std::collections::HashMap;

/// What the rows are built from.
pub(super) struct Ctx<'a> {
    pub game: &'a Game,
    pub area: Option<&'a AreaRes>,
    pub camp: Option<&'a CampRes>,
    pub gallery: &'a enemy_gallery::EnemyGallery,
}

fn row(label: &str, action: Action, enabled: bool) -> Row {
    Row::new(label, action, enabled)
}

/// `page`'s rows.
pub(super) fn rows(page: Page, menu: &DebugMenu, ctx: &Ctx) -> Vec<Row> {
    let (game, area, camp, gallery) = (ctx.game, ctx.area, ctx.camp, ctx.gallery);
    match page {
        Page::Tab(Tab::Quick) => quick_rows(menu, ctx),
        Page::Tab(Tab::Player) => player_rows(game, camp),
        Page::Tab(Tab::Party) => party_rows(game),
        Page::Tab(Tab::Enemies) => enemy_rows(menu, gallery),
        Page::Tab(Tab::Items) => item_rows(game, camp),
        Page::Tab(Tab::Tools) => tools::rows(menu, game),
        Page::Tab(Tab::World) => world_rows(menu, area),
        Page::Tab(Tab::Models) => model_rows(menu, gallery),
        Page::Tab(Tab::Settings) => setting_rows(menu),
        Page::Tab(Tab::Help) => help_rows(),
        Page::Status => status::status_rows(menu, game, area),
        Page::Bonuses => status::bonus_rows(game),
        Page::Magic => magic_rows(game),
        Page::Forms => form_rows(game),
        Page::Growth => growth_rows(game, camp),
        Page::Body => bodies::sora_body_rows(game, gallery),
        Page::Crown => crown_rows(game, camp),
        Page::MemberBody(c) => bodies::member_body_rows(c, game, gallery),
        Page::Rooms(w) => room_rows(w, area),
        Page::Bosses => boss_rows(area),
        Page::LocalWorlds => field::local_worlds(),
        Page::LocalSet(w) => field::local_set(w, area),
        Page::ProgressWorlds => field::progress_worlds(),
        Page::Progress(w) => field::progress(w, area),
        Page::Signals => field::signals(),
        Page::MissionWorlds => field::mission_worlds(),
        Page::Missions(w) => field::missions(w, area),
        Page::StoryParts => field::story_parts(area),
        Page::StoryPart(p) => field::story_part(p, area),
        Page::Objects(t) => object_rows(t, gallery),
        Page::Unused => unused_rows(game, gallery),
        Page::Actors => actor_rows(gallery),
        Page::Preview(tab) => preview_rows(tab, game, gallery),
        Page::Tuning => tuning_rows(game, gallery),
        Page::Tune(block) => tune_rows(block, game, gallery),
        Page::WorldEvents => field::world_events(area),
        Page::MenuFlags => field::menu_flags(area),
        Page::Theme => theme_rows(menu),
        Page::HudParts => super::HUD_PARTS
            .iter()
            .map(|&(bit, name)| {
                row(name, Action::HideHudPart(bit), true).value(if menu.hud_hidden & bit != 0 {
                    "Hidden"
                } else {
                    "Shown"
                })
            })
            .collect(),
        Page::Colour(slot) => colour_rows(slot, menu),
    }
}

/// Quick: the pinned rows, each the row of its own page (so its value and
/// whether it can be used are the same as there).
fn quick_rows(menu: &DebugMenu, ctx: &Ctx) -> Vec<Row> {
    if menu.prefs.pins.is_empty() {
        return vec![
            info("Nothing pinned yet", ""),
            info("Click a row's star, or right-click it,", ""),
            info("to put it on this page.", ""),
        ];
    }
    let mut pages: HashMap<Page, Vec<Row>> = HashMap::new();
    let mut list = Vec::new();
    for key in &menu.prefs.pins {
        let Some(action) = Action::from_key(key) else {
            continue;
        };
        let Some(home) = action.home() else { continue };
        let found = pages
            .entry(home)
            .or_insert_with(|| rows(home, menu, ctx))
            .iter()
            .find(|r| r.action == action)
            .cloned();
        list.push(found.unwrap_or_else(|| {
            let label = match action {
                Action::Page(p) => p.title(),
                Action::ReloadRoom => "Reload this room".into(),
                Action::SaveStart => "Start here next launch".into(),
                _ => home.title(),
            };
            row(&label, action, false).value("Not here")
        }));
    }
    list
}

/// An extension's rows, as the page's own.
fn extension_rows(game: &Game) -> Vec<Row> {
    (hooks().debug_rows)(game)
        .into_iter()
        .map(|r| match r {
            extension::DebugRow::Section(label) => section(label),
            extension::DebugRow::Row {
                label,
                value,
                id,
                enabled,
                steps,
                help,
            } => row(label, Action::Extra { id, steps, help }, enabled)
                .value(value.as_deref().unwrap_or_default()),
        })
        .collect()
}

/// Player: Sora's health, level, abilities and look.
fn player_rows(game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let battle = game.enemy.as_ref();
    let level = battle.map(|b| {
        let level = game.sora.vitals.level;
        (level, (level as usize) < b.sora_levels.len())
    });
    let drive = game.drive.as_ref();
    let form = drive
        .filter(|d| d.active)
        .and_then(|d| FORMS.iter().find(|&&(f, _)| f == d.form))
        .map_or("None", |&(_, name)| name);
    let bonus = next_bonus(game);
    let body = drive
        .and_then(|d| {
            let id = d.outfit?;
            d.src.outfits.iter().find(|o| o.object_id == id)
        })
        .map_or("Default", |o| o.label.as_str());
    let crown = match game.unattended.cheats.crown {
        Some(level) => outfit::CROWN_NAMES[usize::from(level).min(3)],
        None => "Follows the Proofs",
    };
    let mut list =
        vec![
            section("Health"),
            row("Restore HP, MP and Drive", Action::Restore, true),
            row("Knock Sora out", Action::KnockOut, battle.is_some()),
            row("Status", Action::Page(Page::Status), true).e3("STATUS"),
            section("Munny"),
            row("Munny", Action::Munny, battle.is_some())
                .value(&battle.map_or_else(String::new, |b| b.munny.to_string())),
            row("Max out munny", Action::MaxMunny, battle.is_some()).e3("TOZAWA, max munny"),
            section("Level"),
            row("Level up", Action::LevelUp, level.is_some_and(|l| l.1))
                .value(&level.map_or_else(String::new, |(l, _)| format!("Lv {l}"))),
            row(
                "Take the next bonus level",
                Action::BonusLevel,
                bonus.is_some(),
            )
            .value(&bonus.map_or_else(String::new, |id| format!("No. {id}"))),
            row(
                "Bonus levels",
                Action::Page(Page::Bonuses),
                battle.is_some() && drive.is_some(),
            ),
            section("Abilities and magic"),
            row("Magic", Action::Page(Page::Magic), game.magic.is_some()),
            row("Drive forms", Action::Page(Page::Forms), drive.is_some())
                .value(if drive.is_some() { form } else { "" }),
            row("Growth abilities", Action::Page(Page::Growth), true),
            row(
                "Unlock everything",
                Action::UnlockAll,
                game.party_state.party_reload.is_some(),
            ),
            row(
                "Give all puzzle pieces",
                Action::PuzzlePieces,
                camp.is_some(),
            ),
            section("Look"),
            row("Change body", Action::Page(Page::Body), drive.is_some())
                .value(body)
                .e3("CAPTURE"),
            row("Crown", Action::Page(Page::Crown), drive.is_some()).value(crown),
        ];
    let extra = extension_rows(game);
    if !extra.is_empty() {
        list.push(section("More"));
        list.extend(extra.into_iter().filter(|r| r.selectable()));
    }
    list
}

/// Party: restore everyone, each member's health and bodies.
fn party_rows(game: &Game) -> Vec<Row> {
    let here: Vec<_> = game.party.iter().filter(|m| !m.stored).collect();
    let mut list = vec![row(
        "Restore the party",
        Action::RestoreParty,
        here.iter().any(|m| !m.away),
    )];
    if here.is_empty() {
        list.push(info("No party member in this room", ""));
        return list;
    }
    for m in here {
        let character = m.kind.member.character;
        // The member's own name (guests too); a body of another name says
        // which in the footer of its rows.
        let name = match bodies::member_name(character) {
            "Party member" => bodies::body_name(m.kind.name),
            name => name.to_string(),
        };
        list.push(section(&name));
        list.push(info(
            "HP",
            &if m.away {
                "Away".to_string()
            } else {
                format!("{} / {}", m.hp, m.max_hp)
            },
        ));
        list.push(info("MP", &format!("{} / {}", m.mp.cur, m.mp.max)));
        list.push(
            row(
                "Change body",
                Action::Page(Page::MemberBody(character)),
                true,
            )
            .detail(format!(
                "{}  ({})",
                bodies::body_name(m.kind.name),
                m.kind.name
            ))
            .e3("FRIEND"),
        );
    }
    list
}

/// A catalog enemy's name as the game prints it. An enemy the journal does
/// not name takes OpenKH's object list's name for its record (so `_RTN` and
/// `_BTL` variants have their own), else is "Unidentified enemy"; its model
/// code goes in the footer.
pub(super) fn entry_name(entry: &enemy_catalog::Entry) -> Vec<u8> {
    match &entry.name_bytes {
        Some(bytes) => bytes.clone(),
        None if entry.name != entry.model_name => text(&entry.name),
        None => match crate::dev_names::object_entry_label(entry.object_id, &entry.model_name) {
            Some(label) => text(&label),
            None if entry.category == enemy_catalog::Category::Unresolved => {
                text("Unidentified enemy")
            }
            None => text(&entry.name),
        },
    }
}

fn enemy_name(
    gallery: &enemy_gallery::EnemyGallery,
    actor: &enemy_gallery::GalleryActor,
) -> Vec<u8> {
    entry_name(&gallery.catalog.entries[actor.entry])
}

/// Enemies: one press spawns, grouped by family, sorted by name.
fn enemy_rows(menu: &DebugMenu, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    use enemy_catalog::Category;
    let entries = &gallery.catalog.entries;
    let spawned = gallery.actors.len();
    let last = menu
        .last_spawn
        .and_then(|(e, n)| Some((entries.get(e)?, n)))
        // The game's own name bytes as the list shows them (taken through
        // plain text they lost their capitals and gained stray marks).
        .map(|(e, n)| {
            let mut v = text(&format!("{n} x "));
            v.extend(entry_name(e));
            v
        });
    let mut list = vec![
        section("Spawn"),
        row("How many", Action::SpawnCount, true)
            .value(&menu.spawn_count.to_string())
            .e3("OBJENTRY, 1 / 3 / 5 / 10 / 20 / 30 / 50 OBJ"),
        row("Infinite health", Action::SpawnEndlessHp, true)
            .value(on_off(menu.prefs.spawn_endless_hp)),
        row("Doesn't attack back", Action::SpawnHarmless, true)
            .value(on_off(menu.prefs.spawn_harmless)),
        {
            let mut r = row("Spawn again", Action::SpawnAgain, last.is_some());
            r.value = last.unwrap_or_default();
            r
        },
        row("Defeat all", Action::DefeatAll, true),
        row("Bring them back", Action::ReviveAll, spawned > 0),
        row("Remove all spawned", Action::ClearActors, spawned > 0).e3("OBJENTRY > LEAVE ALL"),
        row("Spawned", Action::Page(Page::Actors), spawned > 0)
            .value(&format!("{spawned} / {}", enemy_gallery::MAX_ACTORS)),
    ];
    let boss = |e: &enemy_catalog::Entry| matches!(e.object_type, 3 | 12);
    type Keep<'a> = &'a dyn Fn(&enemy_catalog::Entry) -> bool;
    let groups: [(&str, Keep); 4] = [
        ("Heartless", &|e| {
            e.category == Category::Heartless && !boss(e)
        }),
        ("Nobodies", &|e| e.category == Category::Nobody && !boss(e)),
        ("Bosses", &|e| e.category != Category::Object && boss(e)),
        ("Other enemies", &|e| {
            e.category == Category::Unresolved && !boss(e)
        }),
    ];
    for (heading, keep) in groups {
        let mut found: Vec<(String, Row)> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| keep(e))
            .map(|(i, e)| {
                let name = entry_name(e);
                let sort = plain(&name);
                let mut r = row("", Action::Spawn(i), e.model_available)
                    .value(if !e.model_available {
                        "No model"
                    } else if !e.motions_available {
                        "No motions"
                    } else {
                        ""
                    })
                    .detail(e.model_name.clone());
                r.label = name;
                (sort, r)
            })
            .collect();
        if found.is_empty() {
            continue;
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        list.push(section(heading));
        list.extend(found.into_iter().map(|(_, r)| r));
    }
    list
}

/// The menu's own Enemies tab while the page opens in a window of its own.
pub(super) fn enemies_elsewhere_rows() -> Vec<Row> {
    vec![
        row(
            "Open the Enemies window",
            Action::Page(Page::Tab(Tab::Enemies)),
            true,
        ),
        row("Show the enemies in this menu", Action::EnemiesHere, true),
        info("The list, the model preview and the", ""),
        info("spawn options open in a window of their own.", ""),
    ]
}

/// An item kind's heading (the item table's kind byte).
fn kind_heading(kind: u8) -> &'static str {
    match kind {
        0 => "Battle items",
        1 => "Camp items",
        2 => "Keyblades",
        3 => "Donald's staffs",
        4 => "Goofy's shields",
        5 => "Mulan's weapons",
        6 => "Auron's weapons",
        7 => "Beast's weapons",
        8 => "Jack Skellington's weapons",
        9 => "Dummy weapons",
        10 => "Riku's weapons",
        11 => "Simba's weapons",
        12 => "Jack Sparrow's weapons",
        13 => "Tron's weapons",
        14 => "Armor",
        15 => "Accessories",
        16 => "Synthesis materials",
        17 => "Key items",
        18 => "Magic",
        19 => "Abilities",
        20 => "Summons",
        21 => "Drive forms",
        22 => "Maps",
        23 => "Reports",
        _ => "Other",
    }
}

/// Items: Fill, then every named item under its kind.
fn item_rows(game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let usable = game.items.is_some() || camp.is_some();
    let mut list = vec![row("Fill every item", Action::FillItems, usable).e3("ITEM")];
    let item = |id: u16, name: &[u8]| {
        let mut r = row("", Action::Item(id), true)
            .value(&stock_of(game, camp, id).to_string())
            .detail(format!("item {id}"));
        r.label = name.to_vec();
        r
    };
    let Some(c) = camp else {
        list.extend(
            item_list(None, game)
                .into_iter()
                .map(|(id, name)| item(id, &name)),
        );
        return list;
    };
    let named: Vec<_> = c
        .source
        .items
        .table
        .iter()
        .filter(|r| r.name.iter().any(|&b| b >= 0x20))
        .collect();
    let mut kinds: Vec<u8> = named.iter().map(|r| r.kind).collect();
    kinds.sort_unstable();
    kinds.dedup();
    for kind in kinds {
        list.push(section(kind_heading(kind)));
        list.extend(
            named
                .iter()
                .filter(|r| r.kind == kind)
                .map(|r| item(r.id, &r.name)),
        );
    }
    list
}

/// World: this room, boss fights, the story's lists and the worlds.
fn world_rows(menu: &DebugMenu, area: Option<&AreaRes>) -> Vec<Row> {
    let named = crate::dev_names::names().is_some_and(|n| !n.is_empty());
    let story = |list: &mut Vec<Row>| {
        list.extend([
            section("Story"),
            row("Story chain", Action::Page(Page::StoryParts), true),
            row("Event jumps", Action::Page(Page::LocalWorlds), named).e3("LOCALSET"),
            row("Missions", Action::Page(Page::MissionWorlds), named).e3("MISSION"),
            row("Story flags", Action::Page(Page::ProgressWorlds), named).e3("PROGRESS"),
            row("Mission signals", Action::Page(Page::Signals), named).e3("SIGNAL"),
            row(
                "World events",
                Action::Page(Page::WorldEvents),
                named && area.is_some(),
            )
            .e3("world flags (worldflag.dbg)"),
            row(
                "Menu flags",
                Action::Page(Page::MenuFlags),
                named && area.is_some(),
            ),
        ]);
    };
    let Some(area) = area else {
        let mut list = vec![info("Warping needs a game room loaded", "")];
        story(&mut list);
        return list;
    };
    let busy = area.transition.is_some() || area.pending.is_some();
    let (world, here) = (area.current.world, area.current.area);
    let code = data::worlds::code_or_zz(world);
    let saved = crate::launcher::field_start(code).map(|_| {
        menu.saved
            .map_or_else(|| "Default".into(), |(n, _)| format!("{code}{n:02}"))
    });
    let mut list = vec![
        section("This room"),
        row("Reload this room", Action::ReloadRoom, !busy).detail(format!("{code}{here:02}")),
        row("Start here next launch", Action::SaveStart, saved.is_some())
            .value(saved.as_deref().unwrap_or_default())
            .detail(format!("{code}{here:02}")),
        section("Fights"),
        row("Boss fights", Action::Page(Page::Bosses), !busy),
    ];
    story(&mut list);
    list.push(section("Worlds"));
    list.extend(
        (0..data::worlds::count() as u8)
            .filter(|&w| !area.source.rooms(w).is_empty())
            .map(|w| {
                row(area::world_name(w), Action::Page(Page::Rooms(w)), !busy)
                    .value(&if w == world {
                        "Here".to_string()
                    } else {
                        format!("{} rooms", area.source.rooms(w).len())
                    })
                    .detail(data::worlds::code_or_zz(w))
                    .e3("MAPJUMP")
            }),
    );
    list
}

/// One world's rooms by their place names.
fn room_rows(world: u8, area: Option<&AreaRes>) -> Vec<Row> {
    let Some(area) = area else {
        return vec![info("Warping needs a game room loaded", "")];
    };
    let code = data::worlds::code_or_zz(world);
    let current = (area.current.world, area.current.area);
    area.source
        .rooms(world)
        .iter()
        .map(|&room| {
            let mut r = row("", Action::Warp(world, room), (world, room) != current)
                .value(if (world, room) == current { "Here" } else { "" })
                .detail(if data::worlds::of_game(world) {
                    format!("{code}{room:02}")
                } else {
                    // A made world's room by the world's own name (its file
                    // code holds for this run only).
                    data::worlds::room_name(world, room)
                });
            r.label = area
                .source
                .place_name(world, room)
                .cloned()
                .unwrap_or_else(|| text(&format!("Room {room:02}")));
            r
        })
        .collect()
}

fn boss_rows(area: Option<&AreaRes>) -> Vec<Row> {
    let busy = area.is_none_or(|a| a.transition.is_some() || a.pending.is_some());
    let mut list = Vec::new();
    let mut index = 0;
    for (group, fights) in crate::sandbox::BOSSES {
        list.push(section(group));
        for b in fights {
            list.push(
                row(b.name, Action::BossWarp(index), !busy)
                    .detail(format!("{}{:02}", b.world, b.area)),
            );
            index += 1;
        }
    }
    list
}

/// Models: the object spawner by kind (the original menu's OBJENTRY) and
/// the unused models.
fn model_rows(menu: &DebugMenu, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    let records = objects::records(&gallery.source);
    let mut list = vec![
        row("How many", Action::SpawnCount, true)
            .value(&menu.spawn_count.to_string())
            .e3("OBJENTRY, 1 / 3 / 5 / 10 / 20 / 30 / 50 OBJ"),
        section("Objects"),
        row(
            objects::type_name(objects::ALL),
            Action::Page(Page::Objects(objects::ALL)),
            !records.is_empty(),
        )
        .value(&records.len().to_string()),
    ];
    for t in 0..objects::TYPES.len() as u8 {
        let count = records.iter().filter(|r| r.object_type == t).count();
        if count > 0 {
            list.push(
                row(objects::type_name(t), Action::Page(Page::Objects(t)), true)
                    .value(&count.to_string())
                    .detail(objects::type_code(t)),
            );
        }
    }
    list.extend([
        section("Never used by the game"),
        row("Unused models", Action::Page(Page::Unused), true)
            .value(&unused::MODELS.len().to_string()),
    ]);
    list
}

/// One objentry type's records (or every record).
fn object_rows(t: u8, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    objects::records(&gallery.source)
        .iter()
        .enumerate()
        .filter(|(_, r)| t == objects::ALL || r.object_type == t)
        .map(|(i, r)| {
            let model = objects::model(r);
            row(
                &objects::label(r),
                Action::SpawnObject(i as u16),
                !model.is_empty(),
            )
            .value(if unused::failure(&model).is_some() {
                "Failed to load"
            } else if model.is_empty() {
                "No model"
            } else {
                ""
            })
            .detail(format!("{} {model}", r.object_id))
        })
        .collect()
}

/// The unused models: worn where an outfit can be, held if a Keyblade,
/// otherwise spawned.
fn unused_rows(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    let installed = unused::installed(&gallery.source);
    let outfits = game.drive.as_ref().map(|d| &d.src.outfits);
    unused::MODELS
        .iter()
        .zip(installed)
        .enumerate()
        .map(|(i, (&(model, label), &found))| {
            let wear = outfits.is_some_and(|o| o.iter().any(|o| o.model == model));
            let held = crate::keyblade_model::held().as_deref() == Some(model);
            row(label, Action::Unused(i as u8), found)
                .value(if unused::failure(model).is_some() {
                    "Failed to load"
                } else if !found {
                    "Not installed"
                } else if held {
                    "Held"
                } else if unused::keyblade(model) {
                    "Hold"
                } else if wear {
                    "Wear"
                } else {
                    "Spawn"
                })
                .detail(model)
        })
        .collect()
}

/// Settings: how the menu behaves and looks, and the Quick page.
fn setting_rows(menu: &DebugMenu) -> Vec<Row> {
    let p = &menu.prefs;
    let pref =
        |label: &str, r: PrefRow, value: &str| row(label, Action::Pref(r), true).value(value);
    vec![
        section("Behaviour"),
        pref(
            "Pause the game while open",
            PrefRow::PauseGame,
            on_off(p.pause_game),
        ),
        pref(
            "Open where I left it",
            PrefRow::OpenLast,
            on_off(p.open_last),
        ),
        pref("Menu sounds", PrefRow::Sounds, on_off(p.sounds)),
        pref(
            "Move while the menu is open",
            PrefRow::MoveWhileOpen,
            on_off(p.move_while_open),
        ),
        pref(
            "Warn before big spawns",
            PrefRow::WarnSpawns,
            on_off(p.warn_spawns),
        ),
        section("Look"),
        row("Theme", Action::Page(Page::Theme), true)
            .value(p.theme.preset_name())
            .swatch(p.theme.accent),
        row("Light or dark", Action::ThemeMode, true).value(if p.theme.dark() {
            "Dark"
        } else {
            "Light"
        }),
        pref(
            "Colour animations",
            PrefRow::ColourMotion,
            on_off(p.colour_motion),
        ),
        section("Window"),
        pref("Opacity", PrefRow::Opacity, &format!("{}%", p.opacity)),
        pref(
            "Text and row size",
            PrefRow::Scale,
            &format!("{}%", p.scale),
        ),
        pref(
            "Remember place and size",
            PrefRow::Remember,
            on_off(p.remember),
        ),
        row("Reset the window", Action::ResetWindow, true),
        section("Quick page"),
        row("Put back the first pins", Action::DefaultPins, true),
        row("Unpin everything", Action::ClearPins, !p.pins.is_empty())
            .value(&format!("{} pinned", p.pins.len())),
    ]
}

/// Theme: the presets, light or dark, the five colours, three saved
/// themes and the reset.
fn theme_rows(menu: &DebugMenu) -> Vec<Row> {
    let p = &menu.prefs;
    let mut list = vec![
        row("Theme", Action::ThemePreset, true).value(p.theme.preset_name()),
        row("Light or dark", Action::ThemeMode, true).value(if p.theme.dark() {
            "Dark"
        } else {
            "Light"
        }),
        section("Colours"),
    ];
    for (slot, (name, _)) in theme::SLOTS.iter().enumerate() {
        let rgb = p.theme.get(slot);
        list.push(
            row(name, Action::Page(Page::Colour(slot as u8)), true)
                .value(&theme::hex(rgb))
                .swatch(rgb),
        );
    }
    list.push(section("My themes"));
    for (i, mine) in p.my_themes.iter().enumerate() {
        let i = i as u8;
        let mut r = row(
            &format!("Use My theme {}", i + 1),
            Action::ThemeUse(i),
            mine.is_some(),
        )
        .value(if mine.is_some() { "" } else { "Empty" });
        if let Some(t) = mine {
            r = r.swatch(t.accent);
        }
        list.push(r);
    }
    for i in 0..3u8 {
        list.push(row(
            &format!("Keep these colours as My theme {}", i + 1),
            Action::ThemeSave(i),
            true,
        ));
    }
    list.extend([
        section("More"),
        row(
            "Colour animations",
            Action::Pref(PrefRow::ColourMotion),
            true,
        )
        .value(on_off(p.colour_motion)),
        row("Back to KH2 Blue", Action::ThemeReset, true),
    ]);
    list
}

/// One colour: typed hex, hue, saturation and brightness, red, green and
/// blue.
fn colour_rows(slot: u8, menu: &DebugMenu) -> Vec<Row> {
    let rgb = menu.prefs.theme.get(usize::from(slot));
    let typed = theme::parse_hex(&menu.search);
    let hsv = theme::to_hsv(rgb);
    let part = |label: &str, k: u8, value: String| {
        row(label, Action::ColourPart(slot, k), true).value(&value)
    };
    let byte = |c: f32| (c * 255.).round() as u32;
    let mut hex = row(
        "Use the typed colour",
        Action::ColourHex(slot),
        typed.is_some(),
    )
    .value(&typed.map_or_else(|| "Type it first".to_string(), theme::hex));
    if let Some(t) = typed {
        hex = hex.swatch(t);
    }
    vec![
        hex,
        info("Now", &theme::hex(rgb)).swatch(rgb),
        section("Hue, saturation, brightness"),
        part("Hue", 0, format!("{:.0}", hsv[0])),
        part("Saturation", 1, format!("{:.0}%", hsv[1] * 100.)),
        part("Brightness", 2, format!("{:.0}%", hsv[2] * 100.)),
        section("Red, green, blue"),
        part("Red", 3, byte(rgb[0]).to_string()),
        part("Green", 4, byte(rgb[1]).to_string()),
        part("Blue", 5, byte(rgb[2]).to_string()),
        section("What it colours"),
        info(theme::SLOTS[usize::from(slot).min(4)].1, ""),
    ]
}

/// The Help tab: what each key does. The field hotkeys are the field's
/// (`hud_tick`, `finish`), the game controls its keyboard map
/// (`visual::input`).
const HELP: &[(&str, &[(&str, &str)])] = &[
    (
        "Mouse",
        &[
            ("Move the window", "Drag the title"),
            ("Resize", "Drag an edge or corner"),
            ("Fill the screen", "Double-click the title"),
            ("Minimize, fill, close", "Title bar buttons"),
            ("Use a row", "Click"),
            ("Change a value", "Click < or >"),
            ("Pin to Quick", "Star, or right-click"),
            ("Reorder Quick", "Drag a row"),
            ("Scroll", "Wheel"),
            ("Give the game the keys", "Click outside"),
        ],
    ),
    (
        "Keyboard",
        &[
            ("Move the cursor", "Arrows"),
            ("Use", "Enter"),
            ("Change a value", "Left, Right"),
            ("Back", "Esc, Backspace"),
            ("Next tab", "Tab, Shift+Tab"),
            ("Search a long list", "Type letters"),
            ("Pin or unpin", "Ctrl+P"),
            ("Reorder Quick", "Ctrl+Up, Ctrl+Down"),
            ("Unpin on Quick", "Delete"),
            ("Jump through a list", "PgUp, PgDn, Home, End"),
            ("Help", "F2"),
            ("Open or close", "F3"),
        ],
    ),
    (
        "Controller",
        &[
            ("Move, change", "D-pad"),
            ("Use", "A"),
            ("Back", "B"),
            ("Tabs", "LB, RB"),
            ("Menu or game", "View / Select"),
            ("Open or close", "Both sticks"),
        ],
    ),
    (
        "Field hotkeys",
        &[
            ("Collision overlay", "F1"),
            ("Test blow on Sora", "F4"),
            ("HP -2 / +2, F6 refills", "F5, F6"),
            ("MP -10 / +10, no battle", "F7, F8"),
            ("Drive +10, no battle", "F9"),
            ("Refill the Drive gauge", "F11"),
            ("Stand-in Drive party", "F12"),
            ("Leave the test room", "Esc"),
        ],
    ),
    (
        "Game controls",
        &[
            ("Move", "WASD"),
            ("Walk", "hold Left Alt"),
            ("Jump", "Space, Backspace"),
            ("Attack, decide", "Enter, left click"),
            ("Choose a command", "Up, Down, wheel"),
            ("Guard", "Right click, Right Shift"),
            ("Reaction, talk", "F, Right Ctrl"),
            ("Lock on", "R"),
            ("Shortcuts", "hold Left Shift"),
            ("First-person view", "N"),
            ("Turn the camera", "Mouse"),
            ("Recentre the camera", "Middle click"),
            ("Pause menu", "M"),
        ],
    ),
];

fn help_rows() -> Vec<Row> {
    HELP.iter()
        .flat_map(|&(heading, entries)| {
            std::iter::once(section(heading))
                .chain(entries.iter().map(|&(what, keys)| info(what, keys)))
        })
        .collect()
}

fn magic_rows(game: &Game) -> Vec<Row> {
    let Some(mg) = game.magic.as_ref() else {
        return vec![info("No magic in this room", "")];
    };
    SPELLS
        .iter()
        .enumerate()
        .map(|(t, name)| {
            let level = mg.levels[t];
            // The tier's own name, as the command menu shows it; a spell
            // Sora lacks is named by its first tier.
            let label = mg
                .command_at(t as u8, level.max(1))
                .and_then(|c| mg.src.names.get(&c))
                .filter(|n| n.iter().any(|&b| b >= 0x20))
                .cloned()
                .unwrap_or_else(|| text(name));
            let mut r = row("", Action::Spell(t as u8), true).value(&if level == 0 {
                "Not owned".to_owned()
            } else {
                format!("Tier {level} / {MAX_SPELL}")
            });
            r.label = label;
            r
        })
        .collect()
}

fn form_rows(game: &Game) -> Vec<Row> {
    let drive = game.drive.as_ref();
    let idle = drive.is_some_and(|d| !d.active && d.change.is_none());
    let current = drive.filter(|d| d.active).map(|d| d.form);
    let mut list: Vec<Row> = FORMS
        .iter()
        .map(|&(form, name)| {
            row(name, Action::Form(form), idle).value(if current == Some(form) {
                "Active"
            } else {
                ""
            })
        })
        .collect();
    list.push(row(
        "Revert",
        Action::Form(0),
        drive.is_some_and(|d| d.active && d.change.is_none()),
    ));
    list
}

fn growth_rows(game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let inventory = &game.sora_record.ability_source.inventory;
    let slots = &game.sora_record.ability_slots;
    let list: Vec<Row> = (0..inventory.growth.len())
        .filter_map(|family| Some((family, inventory.tiers(family, slots)?)))
        .filter_map(|(family, tiers)| {
            let slot = game
                .sora_record
                .ability_slots
                .iter()
                .find(|s| tiers.contains(&(**s & 0x7fff)))?;
            let id = *slot & 0x7fff;
            let label = camp
                .and_then(|c| c.source.items.table.iter().find(|r| r.id == id))
                .map(|r| r.name.clone())
                .unwrap_or_else(|| text(&format!("Growth {}", family + 1)));
            let mut r = row("", Action::Growth(family), true).value(if *slot & 0x8000 != 0 {
                "Equipped"
            } else {
                "Not equipped"
            });
            r.label = label;
            Some(r)
        })
        .collect();
    if list.is_empty() {
        return vec![info("Sora has no growth ability yet", "")];
    }
    list
}

fn crown_rows(game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let on_model = outfit::wears_crown(game);
    let picked = |choice: Option<u8>| {
        if game.unattended.cheats.crown == choice {
            "Chosen"
        } else {
            ""
        }
    };
    let mut list = vec![
        section("Crown"),
        row("Follow the Proofs held", Action::Crown(None), on_model).value(picked(None)),
    ];
    list.extend(outfit::CROWN_NAMES.iter().zip(0u8..).map(|(&name, level)| {
        row(name, Action::Crown(Some(level)), on_model).value(picked(Some(level)))
    }));
    list.push(section("Proofs"));
    for id in outfit::PROOFS {
        let mut r = row("", Action::Item(id), game.items.is_some() || camp.is_some())
            .value(&stock_of(game, camp, id).to_string());
        r.label = camp
            .and_then(|c| c.source.items.table.iter().find(|r| r.id == id))
            .map_or_else(|| text(&format!("Item {id}")), |r| r.name.clone());
        list.push(r);
    }
    if !on_model {
        list.push(info("This body has no crown", ""));
    }
    list
}

/// A motion's name for the menu. The motion set names its entries with bare
/// codes ("02A"), so a motion is named by the script actions that request
/// it ("appear, idle").
fn motion_title(kind: &enemy_catalog::Kind, index: usize) -> String {
    let names = kind.action_names_for_slot(kind.motions[index].slot);
    match names.as_slice() {
        [] => "Unnamed motion".into(),
        [one] => one.clone(),
        [first, second] => format!("{first}, {second}"),
        [first, second, rest @ ..] => format!("{first}, {second} and {} more", rest.len()),
    }
}

/// The motion set's own code for a motion, with its slot number.
fn motion_code(kind: &enemy_catalog::Kind, index: usize) -> String {
    let motion = &kind.motions[index];
    match motion.name.trim() {
        "" => format!("Slot {}", motion.slot),
        code => format!("{code}, slot {}", motion.slot),
    }
}

/// "12.5 / 48": the frame now showing and the motion's last frame.
fn frame_text(actor: &enemy_gallery::GalleryActor) -> String {
    match actor.timeline() {
        Some(timeline) => format!("{:.1} / {:.0}", actor.frame, timeline.end),
        None => "No motion".into(),
    }
}

/// The two lines above a preview's rows: the enemy and motion, then the
/// frame, speed and play state.
pub(super) fn preview_info(
    gallery: &enemy_gallery::EnemyGallery,
    actor: Option<&enemy_gallery::GalleryActor>,
) -> Vec<Vec<u8>> {
    let Some(actor) = actor else {
        return vec![text("Nothing selected"), Vec::new()];
    };
    let motion = if actor.battle.is_some() {
        "AI is in control".to_string()
    } else if let Some(choice) = actor.motion_choice {
        format!(
            "{}, {}",
            motion_title(&actor.kind, choice),
            motion_code(&actor.kind, choice)
        )
    } else {
        "Bind pose".into()
    };
    let mut first = enemy_name(gallery, actor);
    first.extend(text(&format!(" - {motion}")));
    let state = if actor.battle.is_some() {
        "AI"
    } else if actor.paused {
        "Paused"
    } else if actor.looping {
        "Playing, looping"
    } else {
        "Playing"
    };
    let second = match actor.timeline() {
        Some(timeline) => format!(
            "Frame {}   {:.0} fps   {:.2}x   {state}",
            frame_text(actor),
            timeline.fps,
            actor.rate
        ),
        None => "Pick a motion on the Motions tab".into(),
    };
    vec![first, text(&second)]
}

/// Everything spawned; each opens its inspector.
fn actor_rows(gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    if gallery.actors.is_empty() {
        return vec![info("Nothing spawned", "")];
    }
    gallery
        .actors
        .iter()
        .map(|actor| {
            let mut label = enemy_name(gallery, actor);
            label.extend(text(&format!(" No. {}", actor.id)));
            let state = match &actor.battle {
                Some(b) if !b.brain.alive() => "Defeated".to_string(),
                Some(b) => format!("HP {}", b.brain.hp()),
                None => match actor.motion_choice {
                    Some(choice) => motion_title(&actor.kind, choice),
                    None => "Bind pose".into(),
                },
            };
            let mut r = row("", Action::SelectActor(actor.id), true)
                .value(&state)
                .detail(gallery.catalog.entries[actor.entry].model_name.clone());
            r.label = label;
            r
        })
        .collect()
}

/// The inspector's tabs.
fn preview_rows(tab: PreviewTab, game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    let Some(actor) = gallery.selected_actor() else {
        return vec![info("Spawn an enemy first", "")];
    };
    let controllable = actor.battle.is_none();
    let playable = controllable && actor.timeline().is_some();
    match tab {
        PreviewTab::Playback => {
            let length = actor.timeline().map_or_else(String::new, |t| {
                format!("{:.0} frames, {:.2} s", t.length(), t.seconds())
            });
            vec![
                section("Play"),
                row("Play / pause", Action::PlayPause, playable).value(if actor.paused {
                    "Paused"
                } else {
                    "Playing"
                }),
                row("Step forward one frame", Action::StepFrame(true), playable),
                row("Step back one frame", Action::StepFrame(false), playable),
                row("Go to frame", Action::GoToFrame, playable).value(&frame_text(actor)),
                section("Jump"),
                row("Jump to start", Action::JumpToPercent(0), playable),
                row("Jump to middle", Action::JumpToPercent(50), playable),
                row("Jump to end", Action::JumpToPercent(100), playable),
                row("Replay from start", Action::Replay, playable),
                section("Settings"),
                row("Loop", Action::ToggleLoop, playable).value(on_off(actor.looping)),
                row("Playback speed", Action::PlaybackSpeed, playable)
                    .value(&format!("{:.2}x", actor.rate)),
                info("Length", &length),
            ]
        }
        PreviewTab::Motions => actor
            .kind
            .motions
            .iter()
            .enumerate()
            .map(|(index, motion)| {
                row(
                    &motion_title(&actor.kind, index),
                    Action::PlayMotion(index),
                    controllable && motion.status.is_none(),
                )
                .value(if motion.status.is_some() {
                    "Unavailable"
                } else if actor.motion_choice == Some(index) {
                    "Playing"
                } else {
                    ""
                })
                .detail(motion_code(&actor.kind, index))
            })
            .collect(),
        PreviewTab::Actions => actor
            .kind
            .action_choices()
            .into_iter()
            .map(|(label, index)| {
                row(
                    &label,
                    Action::PlayMotion(index),
                    controllable && actor.kind.motions[index].status.is_none(),
                )
                .value(if actor.motion_choice == Some(index) {
                    "Playing"
                } else {
                    ""
                })
                .detail(motion_code(&actor.kind, index))
            })
            .collect(),
        PreviewTab::View => vec![
            section("Overlays"),
            row("Skeleton", Action::ToggleSkeleton, true).value(on_off(gallery.overlays.skeleton)),
            row("Hide model", Action::ToggleHideModel, true)
                .value(on_off(gallery.overlays.hide_model)),
            row(
                "Collision and push shapes",
                Action::ToggleCollisionOverlay,
                true,
            )
            .value(on_off(game.unattended.show_collision)),
            section("Motion"),
            row("Root motion", Action::ToggleRootMotion, controllable)
                .value(on_off(actor.apply_root)),
        ],
        PreviewTab::Enemy => {
            let stats = actor.battle.as_ref().map_or_else(String::new, |b| {
                let id = b.assets.enmp_id;
                match data::openkh_names::enemy(id) {
                    Some(name) => format!("ENMP {id} {}", data::openkh_names::ascii(name)),
                    None => format!("ENMP {id}"),
                }
            });
            vec![
                section("Battle"),
                row(
                    "Turn on its AI",
                    Action::EnableBattle,
                    actor.battle.is_none()
                        && super::super::enemy_battle::supported(
                            &gallery.catalog.entries[actor.entry],
                        ),
                )
                .value(&actor.battle.as_ref().map_or_else(
                    || "Preview only".into(),
                    |b| format!("HP {} {}", b.brain.hp(), b.brain.description()),
                ))
                .detail(stats),
                row("Defeat it", Action::DefeatSummoned, actor.battle.is_some()),
                row(
                    "Bring it back",
                    Action::RespawnSummoned,
                    actor.battle.is_some(),
                ),
                section("Enemy"),
                row("Remove it", Action::RemoveActor, true),
                row("Choose another", Action::Page(Page::Actors), true),
            ]
        }
    }
}

/// Game values: the blocks of 03system's values, then Reset.
fn tuning_rows(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    use tuning::Block;
    let open = |block: Block, enabled: bool| {
        row(&block.title(), Action::Page(Page::Tune(block)), enabled).detail(block.code())
    };
    let (levels, magi) = tuning::counts(game);
    let mut list = vec![
        row("Back to the game's values", Action::ResetTuning, true),
        section("Sora"),
        open(Block::Prty, true),
        open(Block::Sstm, true),
        open(Block::Plyr, gallery.target_params.is_some()),
        section("Growth abilities"),
    ];
    list.extend(
        (1..=levels)
            .filter(|&l| game.sora.player.fmab.rows()[l - 1].is_some())
            .map(|l| open(Block::Fmab(l as u8), true)),
    );
    list.push(section("Magic"));
    list.extend((0..magi).map(|r| open(Block::Magi(r as u16), true)));
    list
}

/// One block's values.
fn tune_rows(block: tuning::Block, game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    (0..block.len())
        .map(|index| {
            let field = tuning::Field { block, index };
            let value = tuning::get(field, game, gallery);
            row(&block.label(index), Action::Tune(field), value.is_some())
                .value(&value.map_or_else(|| "-".into(), |v| v.text()))
        })
        .collect()
}
