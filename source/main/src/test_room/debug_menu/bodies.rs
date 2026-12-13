//! CAPTURE and FRIEND, after the original debug menu's rows of those
//! names (OpenKH's page on the E3 2014 demo menu): CAPTURE puts Sora in any
//! PLAYER object (a Drive form's object becomes that form, any other is
//! worn as Outfits wears one), FRIEND puts a party member in any FRIEND
//! object's body, so all of them can be Goofy. Both list the install's
//! 00objentry records of that type, named from OpenKH's object list.
use super::super::party_room;
use super::*;
use data::objentry::ObjectEntry;
use data::probe_source::ProbeSource;

/// The objentry types: PLAYER and FRIEND.
const PLAYER: u8 = 0;
const FRIEND: u8 = 1;

/// The PLAYER records, as (index into `objects::records`, record).
pub fn players(source: &ProbeSource) -> Vec<(u16, &'static ObjectEntry)> {
    of_type(source, PLAYER)
}

/// The FRIEND records.
pub fn friends(source: &ProbeSource) -> Vec<(u16, &'static ObjectEntry)> {
    of_type(source, FRIEND)
}

fn of_type(source: &ProbeSource, t: u8) -> Vec<(u16, &'static ObjectEntry)> {
    objects::records(source)
        .iter()
        .enumerate()
        .filter(|(_, r)| r.object_type == t)
        .filter_map(|(i, r)| Some((u16::try_from(i).ok()?, r)))
        .collect()
}

/// The Drive form whose object is `record` (0: base Sora), if any.
pub fn form_of(game: &Game, record: &ObjectEntry) -> Option<u8> {
    let d = game.drive.as_ref()?;
    (0..7u8).find(|&f| u32::from(d.src.form_objects[usize::from(f)]) == record.object_id)
}

/// CAPTURE: Sora becomes `record`. A form's object changes into that form
/// with a full gauge; base Sora's leaves any form and outfit; any other is
/// worn in Sora's place.
pub fn capture(game: &mut Game, record: &ObjectEntry) -> Option<String> {
    let label = objects::label(record);
    let d = game.drive.as_ref()?;
    if d.change.is_some() {
        return Some("A form change is running".into());
    }
    match form_of(game, record) {
        Some(0) => {
            drive_room::set_outfit(game, None);
            Some("Back to Sora".into())
        }
        Some(form) => {
            if game.drive.as_ref().is_some_and(|d| d.active) {
                drive_room::start_change(game, 0);
                return Some("Leaving the form first: choose it again".into());
            }
            game.sora.player.drive.refill();
            drive_room::start_change(game, form);
            Some(format!("Changing into {label}"))
        }
        None => {
            drive_room::set_outfit(game, Some(record.object_id));
            Some(format!("Loading {label}"))
        }
    }
}

/// The party members in the room: character id and the body worn.
pub fn members(game: &Game) -> Vec<(u8, &'static str)> {
    game.party
        .iter()
        .map(|m| (m.kind.member.character, m.kind.name))
        .collect()
}

/// FRIEND: member `character` takes `record`'s body. The member keeps its
/// own stats, limits and AI.
pub fn befriend(game: &mut Game, character: u8, record: &ObjectEntry) -> String {
    let model = objects::model(record);
    party_room::wear(game, character, &model);
    format!("Loading {}", objects::label(record))
}

/// A party member's name by objentry character number: Donald, Goofy and
/// every world's guest (`party_roster::MEMBERS`).
pub(super) fn member_name(character: u8) -> &'static str {
    match character {
        2 => "Donald",
        3 => "Goofy",
        5 => "Auron",
        6 => "Mulan",
        7 => "Aladdin",
        8 => "Jack Sparrow",
        9 => "Beast",
        10 => "Jack Skellington",
        11 => "Simba",
        12 => "Tron",
        13 => "Riku",
        15 => "Ping",
        _ => "Party member",
    }
}

/// A body's plain name: OpenKH's object list's, else its model code.
pub(super) fn body_name(model: &str) -> String {
    // OpenKH marks player objects "(P) "; every body here is one.
    data::openkh_names::object_by_model(model).map_or_else(
        || model.replace('_', " "),
        |name| data::openkh_names::ascii(name.strip_prefix("(P) ").unwrap_or(name)),
    )
}

/// One outfit's row (a member's needs that member in the room).
fn outfit_row(game: &Game, outfit: &outfit::Outfit) -> Row {
    let Some(d) = game.drive.as_ref() else {
        return Row::new(&outfit.label, Action::Info, false);
    };
    let free = d.change.is_none();
    let owner = outfit.group.member().map(|character| {
        game.party
            .iter()
            .find(|m| m.kind.member.character == character)
    });
    let (worn, usable) = match owner {
        None => (d.outfit == Some(outfit.object_id), free),
        Some(None) => (false, false),
        Some(Some(m)) => (m.kind.name == outfit.model, m.reload.is_none()),
    };
    Row::new(
        &outfit.label,
        Action::Outfit(Some(outfit.object_id)),
        usable,
    )
    .value(if worn { "Worn" } else { "" })
    .detail(outfit.model.clone())
}

/// Change Body: base Sora, every outfit by its world, then the other
/// PLAYER objects (the original menu's CAPTURE) that are not outfits or
/// Drive forms (forms have their own page).
pub(super) fn sora_body_rows(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    let Some(d) = game.drive.as_ref() else {
        return vec![Row::new("Needs Sora's forms loaded", Action::Info, false)];
    };
    let free = d.change.is_none();
    let mut list = vec![
        Row::new("Default Sora", Action::Outfit(None), free).value(if d.outfit.is_none() {
            "Worn"
        } else {
            ""
        }),
    ];
    let mut heading = None;
    for outfit in d.src.outfits.iter().filter(|o| o.group.member().is_none()) {
        if heading != Some(outfit.group) {
            heading = Some(outfit.group);
            list.push(section(outfit.group.label()));
        }
        list.push(outfit_row(game, outfit));
    }
    let others: Vec<Row> = players(&gallery.source)
        .into_iter()
        .filter(|(_, r)| form_of(game, r).is_none())
        .filter(|(_, r)| !d.src.outfits.iter().any(|o| o.object_id == r.object_id))
        .map(|(index, record)| {
            let model = objects::model(record);
            let worn = d.outfit == Some(record.object_id);
            Row::new(&objects::label(record), Action::Capture(index), free)
                .value(if worn { "Worn" } else { "" })
                .detail(model)
        })
        .collect();
    if !others.is_empty() {
        list.push(section("Other player objects"));
        list.extend(others);
    }
    list
}

/// A party member's bodies: the member's outfits, then every party body
/// the game has (the original menu's FRIEND) that is not one of them.
pub(super) fn member_body_rows(
    character: u8,
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
) -> Vec<Row> {
    let worn = members(game)
        .into_iter()
        .find(|&(c, _)| c == character)
        .map(|(_, body)| body);
    let mut list = Vec::new();
    let outfits: Vec<&outfit::Outfit> = game
        .drive
        .as_ref()
        .map(|d| {
            d.src
                .outfits
                .iter()
                .filter(|o| o.group.member() == Some(character))
                .collect()
        })
        .unwrap_or_default();
    if !outfits.is_empty() {
        list.push(section("Outfits"));
        list.extend(outfits.iter().map(|o| outfit_row(game, o)));
    }
    list.push(section("Every party body"));
    list.extend(
        friends(&gallery.source)
            .into_iter()
            .filter(|(_, r)| {
                let model = objects::model(r);
                !outfits.iter().any(|o| o.model == model)
            })
            .map(|(index, record)| {
                let model = objects::model(record);
                let on = worn == Some(model.as_str());
                Row::new(
                    &objects::label(record),
                    Action::Friend(character, index),
                    worn.is_some(),
                )
                .value(if on { "Worn" } else { "" })
                .detail(model)
            }),
    );
    list
}
