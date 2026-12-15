//! The rewrite's own save files, one per Load Game slot: `KH2RW_NN`, where
//! NN is the slot's number as the menu shows it (01..99), holding the slot's
//! 0x10fc0-byte save image as it is ([`crate::data`]). [rewrite design: the
//! original keeps all slots in one container per Steam account]
//!
//! [`read_container`] takes the slots out of a save container the original
//! wrote (`KHIIFM.png`, `KHIIFM_WW.png`): the menu finds slot NN by the file
//! named `BISLPM-66675FM-%02d` with NN - 1 (FUN_140100e50), so a file of
//! that name is that slot. Files under another name ("New save") are save
//! images the original's menu never shows; they are kept too, numbered
//! after the named ones.

use crate::{
    SYSTEM_NAME,
    container::{self, Container},
    data::{Problem, SaveData},
    slots::SLOT_COUNT,
};

/// The file name's start.
pub const PREFIX: &str = "KH2RW_";

/// The file name of `slot` (0-based): `KH2RW_01` for the menu's first.
pub fn file_name(slot: usize) -> String {
    format!("{PREFIX}{:02}", slot + 1)
}

/// The slot (0-based) a `KH2RW_NN` file name stands for. Only the exact
/// name counts (`KH2RW_05.bak` is not slot 05's file).
pub fn slot_of(name: &str) -> Option<usize> {
    let digits = name.strip_prefix(PREFIX)?;
    if digits.len() != 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: usize = digits.parse().ok()?;
    (1..=SLOT_COUNT).contains(&n).then(|| n - 1)
}

/// How a slot came out of a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The container's file for that slot (`BISLPM-66675FM-NN`).
    Named,
    /// A save image under another name, given the first number no named
    /// file of the container uses.
    Unnamed,
}

/// One slot taken out of a container.
#[derive(Clone, Debug)]
pub struct ContainerSlot {
    /// 0-based, as [`file_name`] takes it.
    pub slot: usize,
    pub data: SaveData,
    /// When its file was last written (`time_t`).
    pub modified: i64,
    pub origin: Origin,
    /// The stored checksum was wrong and has been sealed again.
    pub resealed: bool,
}

/// What a container holds besides its slots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    /// Files that are no save image (by name), and why.
    pub files: Vec<(String, String)>,
    /// Unnamed save images with no free number left.
    pub no_room: usize,
}

/// The `BISLPM-66675FM-NN` file name's slot (0-based).
fn container_slot(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("BISLPM-66675FM-")?;
    if rest.len() != 2 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok().filter(|&n| n < SLOT_COUNT)
}

/// The save slots of a container file the original wrote, any account's.
pub fn read_container(png: &[u8]) -> Result<(Vec<ContainerSlot>, Skipped), container::Error> {
    let container = Container::open_any(png)?;
    let mut named = Vec::new();
    let mut unnamed = Vec::new();
    let mut skipped = Skipped::default();
    for (entry, bytes) in container.files() {
        if entry.name == SYSTEM_NAME {
            continue;
        }
        let (data, resealed) = match SaveData::from_bytes_lenient(bytes) {
            Ok(d) => d,
            Err(e) => {
                skipped.files.push((entry.name.clone(), e.to_string()));
                continue;
            }
        };
        match container_slot(&entry.name) {
            Some(slot) => named.push(ContainerSlot {
                slot,
                data,
                modified: entry.modified,
                origin: Origin::Named,
                resealed,
            }),
            None => unnamed.push((entry.modified, data, resealed)),
        }
    }
    // (The original looks a slot up by the first file whose name holds its
    // name: the first of two files under one name is the slot's.)
    let mut used = [false; SLOT_COUNT];
    named.retain(|s| !std::mem::replace(&mut used[s.slot], true));
    let mut free = (0..SLOT_COUNT).filter(|&s| !used[s]);
    for (modified, data, resealed) in unnamed {
        match free.next() {
            Some(slot) => named.push(ContainerSlot {
                slot,
                data,
                modified,
                origin: Origin::Unnamed,
                resealed,
            }),
            None => skipped.no_room += 1,
        }
    }
    named.sort_by_key(|s| s.slot);
    Ok((named, skipped))
}

/// A `KH2RW_NN` file's image (a wrong checksum sealed again).
pub fn read_file(bytes: &[u8]) -> Result<(SaveData, bool), Problem> {
    SaveData::from_bytes_lenient(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cipher::key_from_steam_id, slot_name, slots::field};

    fn image(world: u8, munny: u32) -> SaveData {
        let mut d = SaveData::blank();
        d.set_u8(field::WORLD, world);
        d.set_u32(field::MUNNY, munny);
        d.seal();
        d
    }

    /// A container as the original writes one (the masked header made
    /// with a key that is not given back): the named files are their own
    /// slots, the system file is left out, an unnamed save takes the first
    /// free number, a wrong checksum is sealed again and a file that is no
    /// save is listed as skipped. The names round-trip `KH2RW_NN`.
    #[test]
    fn steam_container_slots() {
        let mut c = Container::empty(&key_from_steam_id(7));
        // (Any permutation stands in for the executable's table.)
        let sbox = crate::cipher::Sbox::from_table(std::array::from_fn(|i| {
            (i as u8).wrapping_mul(7).wrapping_add(3)
        }))
        .unwrap();
        c.write(SYSTEM_NAME, &[1; 0x400], 10).unwrap();
        c.write(&slot_name(0), image(12, 100).bytes(), 11).unwrap();
        c.write("New save", image(4, 200).bytes(), 12).unwrap();
        c.write(&slot_name(4), image(2, 300).bytes(), 13).unwrap();
        let mut broken = image(5, 400);
        broken.set_u32(field::MUNNY, 401);
        c.write(&slot_name(2), broken.bytes(), 14).unwrap();
        c.write("junk", &[9; 16], 15).unwrap();
        let png = c.to_png(&key_from_steam_id(7), &sbox);

        let (slots, skipped) = read_container(&png).unwrap();
        let got: Vec<_> = slots
            .iter()
            .map(|s| {
                (
                    file_name(s.slot),
                    s.data.u8_at(field::WORLD),
                    s.data.u32_at(field::MUNNY),
                    s.origin,
                    s.resealed,
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("KH2RW_01".into(), 12, 100, Origin::Named, false),
                ("KH2RW_02".into(), 4, 200, Origin::Unnamed, false),
                ("KH2RW_03".into(), 5, 401, Origin::Named, true),
                ("KH2RW_05".into(), 2, 300, Origin::Named, false),
            ]
        );
        assert!(
            slots
                .iter()
                .all(|s| SaveData::from_bytes(s.data.bytes()).is_ok())
        );
        assert_eq!(skipped.files.len(), 1);
        assert_eq!(skipped.files[0].0, "junk");

        assert_eq!(slot_of("KH2RW_05"), Some(4));
        assert_eq!(slot_of("KH2RW_99"), Some(98));
        for bad in [
            "KH2RW_00",
            "KH2RW_5",
            "KH2RW_05.bak",
            "KH2RW_100",
            "kh2rw_05",
        ] {
            assert_eq!(slot_of(bad), None, "{bad}");
        }
        assert!(matches!(
            read_container(b"not a png"),
            Err(container::Error::NotPng)
        ));
    }
}
