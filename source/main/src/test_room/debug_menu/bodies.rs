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

/// What CAPTURE does with `record`, for the value column.
pub fn capture_kind(game: &Game, record: &ObjectEntry) -> &'static str {
    match form_of(game, record) {
        Some(0) => "Sora",
        Some(_) => "Form",
        None => "Wear",
    }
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

/// The CAPTURE page: every PLAYER object, what choosing it does.
pub(super) fn capture_rows(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Vec<Row> {
    players(&gallery.source)
        .into_iter()
        .map(|(index, record)| Row {
            label: text(&objects::label(record)),
            value: text(&format!(
                "{} {}",
                objects::model(record),
                capture_kind(game, record)
            )),
            action: Action::Capture(index),
            enabled: game.drive.is_some(),
        })
        .collect()
}

/// The FRIEND page: the party members, each with the body worn.
pub(super) fn friend_rows(game: &Game) -> Vec<Row> {
    let list: Vec<Row> = members(game)
        .into_iter()
        .map(|(character, body)| {
            let label = data::openkh_names::object_by_model(body)
                .map_or_else(|| body.to_owned(), data::openkh_names::ascii);
            Row {
                label: text(&label),
                value: text(body),
                action: Action::Page(Page::FriendBodies(character)),
                enabled: true,
            }
        })
        .collect();
    if list.is_empty() {
        return vec![Row {
            label: text("No party member in this room"),
            value: Vec::new(),
            action: Action::Info,
            enabled: false,
        }];
    }
    list
}

/// The FRIEND objects member `character` can take the body of.
pub(super) fn friend_body_rows(
    character: u8,
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
) -> Vec<Row> {
    let worn = members(game)
        .into_iter()
        .find(|&(c, _)| c == character)
        .map(|(_, body)| body);
    friends(&gallery.source)
        .into_iter()
        .map(|(index, record)| {
            let model = objects::model(record);
            Row {
                label: text(&objects::label(record)),
                value: text(&if worn == Some(model.as_str()) {
                    format!("{model} worn")
                } else {
                    model
                }),
                action: Action::Friend(character, index),
                enabled: worn.is_some(),
            }
        })
        .collect()
}
