//! Mythril Studio's program file gets its icon (the owner's app logo,
//! `assets/mythril-studio.ico`): the icon is written as a Windows resource
//! file (`.res`) and linked into the `KH2RWCreatorKit` program only. Plain
//! Rust: the resource is the icon's own images laid out as `RT_ICON`s and
//! an `RT_GROUP_ICON` naming them, which the linker takes as it is.

use std::{env, fs, path::PathBuf};

const ICON: &str = "assets/mythril-studio.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=build.rs");
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc");
    if !windows || !msvc {
        return;
    }
    let Ok(ico) = fs::read(ICON) else {
        println!("cargo:warning=no {ICON}: Mythril Studio keeps the default icon");
        return;
    };
    let Some(res) = resource(&ico) else {
        println!("cargo:warning={ICON} is not an icon file: Mythril Studio keeps the default icon");
        return;
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("mythril-studio.res");
    fs::write(&out, res).expect("the icon resource");
    println!("cargo:rustc-link-arg-bin=KH2RWCreatorKit={}", out.display());
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// One resource: its header (type and name as numbers) and its data,
/// padded to four bytes.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    out.extend([0xff, 0xff]);
    out.extend(kind.to_le_bytes());
    out.extend([0xff, 0xff]);
    out.extend(name.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // data version
    out.extend(flags.to_le_bytes());
    out.extend(0x0409u16.to_le_bytes()); // language: English (US)
    out.extend(0u32.to_le_bytes()); // version
    out.extend(0u32.to_le_bytes()); // characteristics
    out.extend(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// The `.res` file for an `.ico`: an empty first resource (the format's
/// mark), each image as `RT_ICON` 1.., and `RT_GROUP_ICON` 1 listing them.
fn resource(ico: &[u8]) -> Option<Vec<u8>> {
    if u16_at(ico, 0)? != 0 || u16_at(ico, 2)? != 1 {
        return None;
    }
    let count = usize::from(u16_at(ico, 4)?);
    let mut out = Vec::new();
    entry(&mut out, 0, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend((count as u16).to_le_bytes());
    for i in 0..count {
        let at = 6 + i * 16;
        let head = ico.get(at..at + 12)?;
        let size = u32_at(ico, at + 8)? as usize;
        let offset = u32_at(ico, at + 12)? as usize;
        let data = ico.get(offset..offset + size)?;
        let id = (i + 1) as u16;
        entry(&mut out, 3, id, 0x1010, data);
        group.extend(head);
        group.extend(id.to_le_bytes());
    }
    entry(&mut out, 14, 1, 0x1030, &group);
    Some(out)
}
