//! Little-endian reads at a byte offset, shared by every reader.
//!
//! One policy: a read that runs past the end gives `None` (or, through
//! [`or_invalid`], an `InvalidData` error). Nothing here panics, so a short
//! or malformed file, a mod's included, is refused instead of crashing the
//! game.

use std::io;

/// `N` bytes from `at`, when they are all there.
pub fn array<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}

/// `len` bytes from `at`, when they are all there.
pub fn slice(b: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    b.get(at..at.checked_add(len)?)
}

pub fn u8_at(b: &[u8], at: usize) -> Option<u8> {
    b.get(at).copied()
}

pub fn u16_le(b: &[u8], at: usize) -> Option<u16> {
    array(b, at).map(u16::from_le_bytes)
}

pub fn i16_le(b: &[u8], at: usize) -> Option<i16> {
    array(b, at).map(i16::from_le_bytes)
}

pub fn u32_le(b: &[u8], at: usize) -> Option<u32> {
    array(b, at).map(u32::from_le_bytes)
}

pub fn i32_le(b: &[u8], at: usize) -> Option<i32> {
    array(b, at).map(i32::from_le_bytes)
}

pub fn u64_le(b: &[u8], at: usize) -> Option<u64> {
    array(b, at).map(u64::from_le_bytes)
}

pub fn f32_le(b: &[u8], at: usize) -> Option<f32> {
    array(b, at).map(f32::from_le_bytes)
}

/// A missing read as an `InvalidData` error saying `what` was cut short.
pub fn or_invalid<T>(value: Option<T>, what: &'static str) -> io::Result<T> {
    value.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, what))
}
