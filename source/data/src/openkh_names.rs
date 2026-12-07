//! OpenKH's KH2 name dictionaries, bundled for the debug menu and the logs:
//! objects (00objentry id and model file), enemies (00battle ENMP id),
//! commands (03system CMD id), GET BONUS events (00battle BONS id) and item
//! icons (03system ITEM +0x17). They are the tables of OpenKH's
//! `docs/kh2/dictionary/*.md` (Apache-2.0; the commit is in each file's
//! header, see NOTICE and CREDITS.md), reduced to `id<TAB>name` lines.
//! They are labels only: nothing in the game reads them, and an id with no
//! row has no name.
use std::collections::HashMap;
use std::sync::OnceLock;

const OBJECTS: &str = include_str!("openkh_objects.tsv");
const ENEMIES: &str = include_str!("openkh_enemies.tsv");
const COMMANDS: &str = include_str!("openkh_commands.tsv");
const BONUS_EVENTS: &str = include_str!("openkh_bonus_events.tsv");
const ICONS: &str = include_str!("openkh_icons.tsv");

/// The rows of a bundled table: its columns after the id, `#` lines left
/// out.
fn rows(table: &'static str) -> impl Iterator<Item = (u32, Vec<&'static str>)> {
    table
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|l| {
            let mut cells = l.split('\t');
            let id = cells.next()?.parse().ok()?;
            Some((id, cells.collect()))
        })
}

/// A two-column table by id.
fn by_id(table: &'static str) -> HashMap<u32, &'static str> {
    rows(table)
        .filter_map(|(id, cells)| Some((id, *cells.first()?)))
        .collect()
}

struct Objects {
    by_model: HashMap<&'static str, (u32, &'static str)>,
    by_id: HashMap<u32, (&'static str, &'static str)>,
}

fn objects() -> &'static Objects {
    static LIST: OnceLock<Objects> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut by_model = HashMap::new();
        let mut by_id = HashMap::new();
        for (id, cells) in rows(OBJECTS) {
            let [model, label] = cells[..] else { continue };
            by_model.entry(model).or_insert((id, label));
            by_id.entry(id).or_insert((model, label));
        }
        Objects { by_model, by_id }
    })
}

/// The object list's description of the objentry record `id` with model
/// `model`. The record's own row wins (so `_RTN`, `_BTL` and other variants
/// keep their own names); a row is only taken when its model matches the
/// record's, so a renumbered install falls back to the model's row.
pub fn object(id: u32, model: &str) -> Option<&'static str> {
    let list = objects();
    match list.by_id.get(&id) {
        Some(&(m, label)) if m == model => Some(label),
        _ => list.by_model.get(model).map(|&(_, label)| label),
    }
}

/// The object list's description of model `model` (no `obj/`, no `.mdlx`).
pub fn object_by_model(model: &str) -> Option<&'static str> {
    objects().by_model.get(model).map(|&(_, label)| label)
}

fn table(
    cell: &'static OnceLock<HashMap<u32, &'static str>>,
    text: &'static str,
    id: u32,
) -> Option<&'static str> {
    cell.get_or_init(|| by_id(text)).get(&id).copied()
}

/// The enemy of 00battle ENMP row `id`.
pub fn enemy(id: u16) -> Option<&'static str> {
    static LIST: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();
    table(&LIST, ENEMIES, u32::from(id))
}

/// The command of 03system CMD row `id`.
pub fn command(id: u16) -> Option<&'static str> {
    static LIST: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();
    table(&LIST, COMMANDS, u32::from(id))
}

/// The GET BONUS event of 00battle BONS id `id` (the bonus level's fight
/// or mission).
pub fn bonus_event(id: u8) -> Option<&'static str> {
    static LIST: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();
    table(&LIST, BONUS_EVENTS, u32::from(id))
}

/// What item icon `id` (03system ITEM +0x17) stands for.
pub fn icon(id: u8) -> Option<&'static str> {
    static LIST: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();
    table(&LIST, ICONS, u32::from(id))
}

/// Every icon id with a description, in order.
pub fn icons() -> Vec<(u8, &'static str)> {
    let mut all: Vec<_> = rows(ICONS)
        .filter_map(|(id, cells)| Some((u8::try_from(id).ok()?, *cells.first()?)))
        .collect();
    all.sort_unstable();
    all
}

/// `name` in plain ASCII for fonts with no accents: accented Latin letters
/// lose their accents, other marks are dropped.
pub fn ascii(name: &str) -> String {
    name.chars()
        .filter_map(|c| {
            if c.is_ascii() {
                return Some(c);
            }
            Some(match c {
                'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
                'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
                'è' | 'é' | 'ê' | 'ë' => 'e',
                'È' | 'É' | 'Ê' | 'Ë' => 'E',
                'ì' | 'í' | 'î' | 'ï' => 'i',
                'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
                'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
                'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' => 'O',
                'ù' | 'ú' | 'û' | 'ü' => 'u',
                'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
                'ñ' => 'n',
                'Ñ' => 'N',
                'ç' => 'c',
                'Ç' => 'C',
                '´' | '‘' | '’' => '\'',
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionaries_read() {
        // Every table has its rows; spot rows of each.
        assert_eq!(rows(OBJECTS).count(), 1898);
        assert_eq!(object(31, "N_BB050_BTL"), Some("(N) Cogsworth (BTL) (BB)"));
        assert_eq!(object(85, "P_EX100_BTLF"), Some("(P) Sora (Valor)"));
        assert_eq!(object(9999, "N_BB060_RTN"), Some("(N) Lumière (RTN) (BB)"));
        assert_eq!(object(31, "NOT_A_MODEL"), None);
        assert_eq!(enemy(9), Some("Neoshadow"));
        assert_eq!(command(1), Some("Attack"));
        assert_eq!(command(0), None);
        assert_eq!(bonus_event(9), Some("Defeat Shan-Yu"));
        assert_eq!(bonus_event(0), None);
        assert_eq!(icon(4), Some("Keyblade"));
        assert_eq!(icons().len(), 60);
        assert!(rows(ENEMIES).count() > 200 && rows(COMMANDS).count() > 700);
        assert_eq!(ascii("Lumière, Saïx´s"), "Lumiere, Saix's");
    }
}
