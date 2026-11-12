use super::*;

fn format(channels: u16, align: u16) -> Vec<u8> {
    let mut f = Vec::new();
    f.extend(2u16.to_le_bytes());
    f.extend(channels.to_le_bytes());
    f.extend(48000u32.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(align.to_le_bytes());
    f.extend(4u16.to_le_bytes());
    f.extend(32u16.to_le_bytes());
    f.extend(32u16.to_le_bytes());
    f.extend(7u16.to_le_bytes());
    for (a, b) in [
        (256i16, 0i16),
        (512, -256),
        (0, 0),
        (192, 64),
        (240, 0),
        (460, -208),
        (392, -232),
    ] {
        f.extend(a.to_le_bytes());
        f.extend(b.to_le_bytes());
    }
    f
}

fn mono_block(pred: u8, delta: i16, s1: i16, s2: i16, nibble_byte: u8) -> Vec<u8> {
    let mut b = vec![pred];
    b.extend(delta.to_le_bytes());
    b.extend(s1.to_le_bytes());
    b.extend(s2.to_le_bytes());
    b.extend([nibble_byte; 15]);
    b
}

#[test]
fn decodes_mono_blocks_by_the_standard_rules() {
    // Predictor 0 (256, 0): v = s1 + n·delta; nibble 1 keeps delta 230/256·d.
    let data = mono_block(0, 16, 100, 50, 0x11);
    let pcm = decode_ms_adpcm(&format(1, 22), 1, &data).unwrap();
    assert_eq!(pcm.len(), 32);
    assert_eq!(&pcm[..4], &[50, 100, 116, 132]);
    // Negative nibble 0xF = −1, clamped at the i16 range.
    let data = mono_block(0, 16, -32768, 0, 0xff);
    let pcm = decode_ms_adpcm(&format(1, 22), 1, &data).unwrap();
    assert_eq!(pcm[2], -32768);
    // Unknown predictor and bad block sizes are rejected.
    assert!(decode_ms_adpcm(&format(1, 22), 1, &mono_block(9, 16, 0, 0, 0)).is_err());
    assert!(decode_ms_adpcm(&format(1, 6), 1, &data).is_err());
}

#[test]
fn interleaves_stereo_nibbles_by_channel() {
    let mut block = vec![0u8, 0];
    block.extend(16i16.to_le_bytes());
    block.extend(32i16.to_le_bytes());
    block.extend(10i16.to_le_bytes());
    block.extend(20i16.to_le_bytes());
    block.extend(1i16.to_le_bytes());
    block.extend(2i16.to_le_bytes());
    block.extend([0x1f; 30]);
    let pcm = decode_ms_adpcm(&format(2, 44), 2, &block).unwrap();
    assert_eq!(pcm.len(), 64);
    // Frames: (s2), (s1), then left +1·16, right −1·32.
    assert_eq!(&pcm[..6], &[1, 2, 10, 20, 26, -12]);
}

fn bank(version: u32) -> Vec<u8> {
    bank_with(version, 12, format(1, 22), mono_block(0, 16, 0, 0, 0))
}

fn bank_with(version: u32, codec: u32, f: Vec<u8>, data: Vec<u8>) -> Vec<u8> {
    let mut b = vec![0u8; 0x30];
    b[..8].copy_from_slice(MAGIC);
    b[8..12].copy_from_slice(&version.to_le_bytes());
    b[0x0e..0x10].copy_from_slice(&0x30u16.to_le_bytes());
    // Table header: 2 sounds, 0 tracks, 1 audio, bank 201.
    let mut t = vec![0u8; 0x28];
    t[0..2].copy_from_slice(&2u16.to_le_bytes());
    t[4..6].copy_from_slice(&1u16.to_le_bytes());
    t[6..8].copy_from_slice(&201u16.to_le_bytes());
    b.extend(t);
    let entry = if version >= 4 { 0x40 } else { 0x10 };
    let sound0 = b.len();
    let sound1 = sound0 + entry + 4;
    let audio_table = sound1 + entry;
    let audio0 = audio_table + 4;
    b[0x30 + 0x0c..0x30 + 0x10].copy_from_slice(&(audio_table as u32).to_le_bytes());
    b[0x30 + 0x20..0x30 + 0x24].copy_from_slice(&(sound0 as u32).to_le_bytes());
    b[0x30 + 0x24..0x30 + 0x28].copy_from_slice(&(sound1 as u32).to_le_bytes());
    let mut s = vec![0u8; entry];
    s[0] = 1;
    s[3] = 1;
    s[4..6].copy_from_slice(&0x81u16.to_le_bytes());
    s[8..12].copy_from_slice(&0.8f32.to_le_bytes());
    b.extend(s);
    b.extend([0, 0, 0, 0]);
    let mut empty = vec![0u8; entry];
    empty[3] = 16;
    empty[8..12].copy_from_slice(&1f32.to_le_bytes());
    b.extend(empty);
    b.extend((audio0 as u32).to_le_bytes());
    for w in [
        data.len() as u32,
        1,
        48000,
        codec,
        3,
        20,
        f.len() as u32,
        0x0100_0000,
    ] {
        b.extend(w.to_le_bytes());
    }
    b.extend(f);
    b.extend(data);
    b
}

#[test]
fn reads_synthetic_banks_of_both_versions() {
    for version in [3, 4] {
        let bytes = bank(version);
        let bank = read(&bytes).unwrap();
        assert_eq!((bank.number, bank.sound_count()), (201, 2));
        let sound = bank.sound(0).unwrap().unwrap();
        assert_eq!(sound.audio, vec![0]);
        assert!(sound.looped);
        assert_eq!(sound.volume, 0.8);
        assert!(bank.sound(1).unwrap().unwrap().audio.is_empty());
        assert!(bank.sound(2).unwrap().is_none());
        let pcm = bank.decode(0).unwrap().unwrap();
        assert_eq!((pcm.channels, pcm.rate, pcm.frames()), (1, 48000, 32));
        assert_eq!((pcm.loop_start, pcm.loop_end), (3, 20));
    }
    let mut bytes = bank(3);
    bytes[0] = b'X';
    assert!(read(&bytes).is_err());
}

fn items(rows: &[(u16, u16, u16, u16)]) -> Vec<Item> {
    rows.iter()
        .map(|&(track, audio, weight, group)| Item {
            track,
            audio: Some(audio),
            weight,
            group,
        })
        .collect()
}

#[test]
fn a_random_sound_takes_the_first_reached_group_without_repeating() {
    // Seven groups of one, cumulative 20..100.
    let list = items(&[
        (10, 46, 20, 0),
        (11, 47, 40, 1),
        (12, 48, 60, 2),
        (13, 42, 70, 3),
        (14, 51, 80, 4),
        (15, 50, 90, 5),
        (16, 49, 100, 6),
    ]);
    assert_eq!(pick_random(&list, 0, None), vec![0]);
    assert_eq!(pick_random(&list, 20, None), vec![0]);
    assert_eq!(pick_random(&list, 21, None), vec![1]);
    assert_eq!(pick_random(&list, 99, None), vec![6]);
    // A repeat takes the widest other span: track 11 (20), the first.
    assert_eq!(pick_random(&list, 5, Some(10)), vec![1]);
    // Two-track groups play together.
    let pairs = items(&[(1, 5, 50, 0), (2, 17, 50, 0), (3, 6, 100, 1)]);
    assert_eq!(pick_random(&pairs, 30, None), vec![0, 1]);
    assert_eq!(pick_random(&pairs, 80, None), vec![2]);
}

#[test]
fn an_order_sound_steps_its_groups_and_keeps_its_layers() {
    let list = items(&[(0, 1, 0, 0), (1, 2, 0, 1), (2, 3, 5, 2), (3, 4, 0, 3)]);
    assert_eq!(pick_order(&list, None), (vec![0, 2], 0));
    assert_eq!(pick_order(&list, Some(0)), (vec![1, 2], 1));
    assert_eq!(pick_order(&list, Some(1)), (vec![3, 2], 3));
    assert_eq!(pick_order(&list, Some(3)), (vec![0, 2], 0));
}

#[test]
fn the_header_names_bus_kind_and_items() {
    let mut bytes = bank(4);
    // Sound 1 becomes a random sound on bus 2 with one 8-byte item
    // (its header's first item bytes).
    let sound1 = 0x30 + 0x28 + 0x40 + 4;
    bytes[sound1] = 1;
    bytes[sound1 + 1] = 2;
    bytes[sound1 + 3] = 12;
    bytes[sound1 + 4] = 0x20;
    let bank = read(&bytes).unwrap();
    let s = bank.sound(1).unwrap().unwrap();
    assert_eq!((s.bus, s.kind, s.music()), (2, Kind::Random, true));
    assert_eq!(s.items.len(), 1);
    assert_eq!(bank.sound(0).unwrap().unwrap().kind, Kind::Normal);
}

#[test]
fn plain_pcm_streams_decode_as_they_are_stored() {
    let data: Vec<u8> = [1i16, -2, 300, -32768]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    let bytes = bank_with(4, 1, Vec::new(), data);
    let pcm = read(&bytes).unwrap().decode(0).unwrap().unwrap();
    assert_eq!(pcm.samples, [1, -2, 300, -32768]);
    assert_eq!((pcm.channels, pcm.frames()), (1, 4));
}
