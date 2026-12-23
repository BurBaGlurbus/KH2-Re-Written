//! Raw 00objentry records, following pinned OpenKH Objentry.cs
//! (7a3b945c538d32c6a285128c98aefba093f52ceb): a two-word header, then
//! 0x60-byte entries. Only fields used by the test room are exposed.
use serde::Serialize;
use std::io;

pub const ENTRY_SIZE: usize = 0x60;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ObjectEntry {
    pub object_id: u32,
    pub object_type: u8,
    pub sub_type: u8,
    pub draw_priority: u8,
    pub weapon_joint: u8,
    pub model_name: Vec<u8>,
    pub animation_name: Vec<u8>,
    pub neo_moveset: u16,
    /// +0x48: the flag word (bit 3 makes FUN_140411700 give the body
    /// collision class 2 instead of 1).
    pub flags: u16,
    /// +0x4a: how large a target it is (0 M, 1 S, 2 L; FUN_1403b5d20).
    pub target_type: u8,
    /// +0x4c: character id (FUN_1403b5b20; 1 Sora, 2 Donald, 3 Goofy).
    pub character: u16,
    /// +0x57: Drive form index (FUN_1403e0cc0's form record for weapon
    /// slot 1; 1..=6 Valor..Antiform).
    pub form: u8,
    /// +0x50: the weight (f32 bits; FUN_1403b5e00), which a vacuum's pull
    /// scales with and 0 of which makes the object immovable.
    pub weight_bits: u32,
    /// +0x54: what one living object of this entry counts toward a spawn
    /// point's limit before its next wave comes (FUN_1403feb50).
    pub spawn_limit: u8,
    /// +0x56: the shadow type (FUN_1403b3200 copies it to entity +0xb90;
    /// FUN_1403cd820): 0 none, 1..=3 drawn at 64/128/256 texels across,
    /// 4..=6 the same sizes kept but not drawn.
    pub shadow: u8,
}

impl ObjectEntry {
    pub fn weight(&self) -> f32 {
        f32::from_bits(self.weight_bits)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn name(bytes: &[u8]) -> Vec<u8> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end].to_vec()
}

pub fn read(bytes: &[u8]) -> io::Result<Vec<ObjectEntry>> {
    if bytes.len() < 8 || bytes.len() > 4 * 1024 * 1024 {
        return Err(invalid("object entry table outside inspection bounds"));
    }
    let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let body = bytes
        .get(
            8..8 + count
                .checked_mul(ENTRY_SIZE)
                .ok_or_else(|| invalid("count overflow"))?,
        )
        .ok_or_else(|| invalid("object entry table exceeds payload"))?;
    Ok(body
        .as_chunks::<ENTRY_SIZE>()
        .0
        .iter()
        .map(|e| ObjectEntry {
            object_id: u32::from_le_bytes(e[0..4].try_into().unwrap()),
            object_type: e[4],
            sub_type: e[5],
            draw_priority: e[6],
            weapon_joint: e[7],
            model_name: name(&e[8..40]),
            animation_name: name(&e[40..72]),
            neo_moveset: u16::from_le_bytes(e[78..80].try_into().unwrap()),
            flags: u16::from_le_bytes(e[0x48..0x4a].try_into().unwrap()),
            target_type: e[0x4a],
            character: u16::from_le_bytes(e[76..78].try_into().unwrap()),
            form: e[0x57],
            weight_bits: u32::from_le_bytes(e[0x50..0x54].try_into().unwrap()),
            spawn_limit: e[0x54],
            shadow: e[0x56],
        })
        .collect())
}
