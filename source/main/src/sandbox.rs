//! The 1.0 sandbox the launcher starts: the title with one row, Continue,
//! then the world map with every world open and every field area's enemies
//! placed as the game places them. No story flag is set anywhere: the map's
//! symbols and each area's programs come from the state the installed story
//! tables end with (`Progress::open_sandbox`), and story events stay off.
//! [rewrite design, not a mode of the original]
//!
//! The launcher marks its children with `KH2RW_SANDBOX`; a program started
//! by hand takes `--sandbox` instead.

/// Set on every program of the sandbox chain started by this one.
pub const ENV: &str = "KH2RW_SANDBOX";

static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this process belongs to the sandbox.
pub fn on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed) || visual::env::is_set(ENV)
}

/// Turns the sandbox on for this process; the programs it starts get `ENV`
/// (`save_files::start_next`, `launcher::spawn`).
pub fn enable() {
    ON.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// `ENV` for a child process, when this one is in the sandbox.
pub fn mark(command: &mut std::process::Command) {
    if on() {
        command.env(ENV, "1");
    }
}

/// Removes `--sandbox` from a program's arguments; true when it was there.
pub fn take_flag(args: &mut Vec<std::path::PathBuf>) -> bool {
    let before = args.len();
    args.retain(|a| a != "--sandbox");
    args.len() != before
}

/// A boss fight the debug menu warps to: its area, entered by the battle
/// program that places the boss (and its map program), as the game's jump by
/// program id sets them. The programs are the installed ARDs' (each one's
/// mission names the fight). [rewrite design: the game reaches these through
/// its story and the Garden of Assemblage, not a list]
#[derive(Clone, Copy, Debug)]
pub struct Boss {
    pub name: &'static str,
    pub world: &'static str,
    pub area: u8,
    /// `[map, btl, evt]`; -1 keeps the area's own.
    pub programs: [i16; 3],
}

const fn boss(name: &'static str, world: &'static str, area: u8, map: i16, btl: i16) -> Boss {
    Boss {
        name,
        world,
        area,
        programs: [map, btl, -1],
    }
}

/// The boss fights page: groups and their fights.
pub const BOSSES: [(&str, &[Boss]); 4] = [
    (
        "Organization XIII",
        &[
            boss("Axel", "tt", 20, 213, 137),
            boss("Demyx", "hb", 4, 0, 55),
            boss("Xaldin", "bb", 15, 97, 82),
            boss("Xigbar", "eh", 10, 229, 57),
            boss("Luxord", "eh", 14, 101, 58),
            boss("Saix", "eh", 15, 240, 56),
            boss("Roxas", "eh", 21, 0, 65),
            boss("Xemnas", "eh", 19, 208, 59),
            boss("Final Xemnas", "eh", 20, 0, 74),
        ],
    ),
    (
        "Organization XIII data",
        &[
            boss("Axel (Data)", "tt", 20, 213, 213),
            boss("Demyx (Data)", "hb", 4, 0, 114),
            boss("Xaldin (Data)", "bb", 15, 97, 97),
            boss("Xigbar (Data)", "eh", 10, 229, 100),
            boss("Luxord (Data)", "eh", 14, 101, 101),
            boss("Saix (Data)", "eh", 15, 240, 102),
            boss("Roxas (Data)", "eh", 21, 0, 99),
            boss("Xemnas (Data)", "eh", 19, 208, 97),
            boss("Final Xemnas (Data)", "eh", 20, 0, 98),
        ],
    ),
    (
        "Absent Silhouettes",
        &[
            boss("Vexen", "hb", 32, 0, 115),
            boss("Lexaeus", "hb", 33, 148, 142),
            boss("Larxene", "hb", 33, 148, 143),
            boss("Zexion", "hb", 34, 0, 151),
            boss("Marluxia", "hb", 38, 150, 145),
        ],
    ),
    (
        "Others",
        &[
            boss("Lingering Will", "dc", 7, 0, 67),
            // His fight's event program too (T206).
            Boss {
                name: "Sephiroth",
                world: "hb",
                area: 1,
                programs: [75, 75, 75],
            },
        ],
    ),
];

/// Every fight of [`BOSSES`] in page order.
pub fn bosses() -> impl Iterator<Item = &'static Boss> {
    BOSSES.iter().flat_map(|(_, fights)| fights.iter())
}

/// The worlds with a guest who joins the party (memt's member type 3 there:
/// Beast, Auron, Aladdin, Mulan, Simba, Jack Skellington, Jack Sparrow,
/// Tron, Riku), by `progress::WORLDS` code. The other worlds' type 3 is
/// the table's default row (Riku's object), whom only The World That Never
/// Was offers. [read from the installed memt and ARD op 0x0f presets]
pub const GUEST_WORLDS: [&str; 9] = ["bb", "he", "al", "mu", "lk", "nm", "ca", "tr", "eh"];

/// A party row's "no one" byte (FUN_1403c32e0).
const NO_MEMBER: u8 = 0x12;
/// The world guest's member type.
const GUEST: u8 = 3;

/// The sandbox's party in a guest world: with no story to bring the guest
/// in, an area's ARD op 0x0f can leave the world's row without them (the
/// presets of the story's end hold Donald and Goofy alone in many areas).
/// Here the guest waits in the reserve slot whenever the row has none and
/// a member stands with Sora, so the camp's Party page and the field's
/// Party list can swap them in anywhere in their world. A row that holds
/// the guest already (also locked, bit 7) is left as it is. [rewrite
/// design for the sandbox, not the original's rule]
pub fn offer_guest(world: u8, row: [u8; 4]) -> [u8; 4] {
    let guest_world = ::area::progress::WORLDS
        .get(world as usize)
        .is_some_and(|code| GUEST_WORLDS.contains(code));
    let member = |b: u8| b & 0x1f;
    if !guest_world
        || row.iter().any(|&b| member(b) == GUEST)
        || member(row[3]) != NO_MEMBER
        || row[1..3].iter().all(|&b| member(b) == NO_MEMBER)
    {
        return row;
    }
    let mut out = row;
    out[3] = GUEST;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_world_keeps_its_guest_in_reserve() {
        let world = |code| ::area::progress::world_index(code).unwrap();
        // Olympus after a Donald-and-Goofy preset: Auron waits in reserve.
        assert_eq!(offer_guest(world("he"), [0, 1, 2, 0x12]), [0, 1, 2, 3]);
        // Already in the party (or locked in it): left alone.
        assert_eq!(offer_guest(world("mu"), [0, 0x83, 2, 1]), [0, 0x83, 2, 1]);
        assert_eq!(offer_guest(world("bb"), [0, 3, 2, 1]), [0, 3, 2, 1]);
        // Sora alone, or a world with no guest: no one is added.
        assert_eq!(
            offer_guest(world("tr"), [0, 0x12, 0x12, 0x12]),
            [0, 0x12, 0x12, 0x12]
        );
        assert_eq!(offer_guest(world("hb"), [0, 1, 2, 0x12]), [0, 1, 2, 0x12]);
    }
}
