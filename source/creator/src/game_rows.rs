//! Row recipes: small files that change rows of more of the game's tables
//! by plain names (docs/modding/recipes.md). [rewrite design: the original
//! has no such tool]
//!
//! - `create/synthesis/<name>.json`: the Moogle's recipes, collection lists
//!   and levels (`menu/us/mixdata.bar`, read by `data::mixdata`);
//! - `create/puzzles/<name>.json`: where the Journal's puzzle pieces lie
//!   (`15jigsaw.bin`);
//! - `create/journal/<name>.json`: the Journal's tables
//!   (`menu/us/jiminy.bar`, read by `data::journal_table`);
//! - `create/gummi/<name>.json`: the Gummi blocks and their parts' numbers
//!   (`gumimenu/gumiblockdata.bin`, `gumibattle/decogumiparam.bin`).
//!
//! ```json
//! { "name": "Easier key", "table": "recipes",
//!   "rows": [ { "id": 900, "rank": 1, "materials": [[901, 2], [902, 1]] } ] }
//! ```
//!
//! A row names what finds it (an id, or `row`: its place in the table from
//! 0) and the numbers that change; the rest of the row stays as the game
//! has it. The recipe holds none of the game's own values: the change is
//! made to the installed table as the mod is applied
//! (`data::game_lists::patch`, kinds `recipe_given` and `jigsaw_given`, and
//! `data::table_rows`).
use crate::recipe::Problem;
use data::mod_files::{BarEdit, Change, Source};
use serde_json::Value;

pub const SYNTHESIS: &str = "create/synthesis";
pub const PUZZLES: &str = "create/puzzles";
pub const JOURNAL: &str = "create/journal";
pub const GUMMI: &str = "create/gummi";
/// The folders of row recipes.
pub const KINDS: [&str; 4] = [SYNTHESIS, PUZZLES, JOURNAL, GUMMI];

/// The most rows one recipe changes.
const MOST_ROWS: usize = 256;
/// The materials of a synthesis recipe (`data::mixdata::Recipe`).
const MATERIALS: usize = 6;

/// A number of a table merged by `data::game_lists`: its name in a recipe,
/// OpenKH's name for it, and the most it may be (the least is 0).
type Named = (&'static str, &'static str, i64);

/// A table a row recipe changes.
struct Table {
    folder: &'static str,
    /// The recipe's `table`.
    table: &'static str,
    /// The game file, and the entry of it (a BAR) the table is, by its
    /// place; none when the writer takes the whole file.
    file: &'static str,
    entry: Option<usize>,
    /// The writer's kind (`data::game_lists::patch`).
    list: &'static str,
    /// For a table `data::game_lists` merges: how many of `named` find the
    /// row (the first ones), and its numbers. Empty for a table changed in
    /// place, whose names are `data::table_rows::fields`.
    keys: usize,
    named: &'static [Named],
}

const fn in_place(
    folder: &'static str,
    table: &'static str,
    file: &'static str,
    entry: Option<usize>,
    list: &'static str,
) -> Table {
    Table {
        folder,
        table,
        file,
        entry,
        list,
        keys: 1,
        named: &[],
    }
}

const MIXDATA: &str = "menu/us/mixdata.bar";
const JIMINY: &str = "menu/us/jiminy.bar";

#[rustfmt::skip]
static TABLES: [Table; 15] = [
    Table {
        folder: SYNTHESIS, table: "recipes", file: MIXDATA, entry: Some(0),
        list: "recipe_given", keys: 1,
        named: &[
            ("id", "Id", 0xffff), ("unlock", "Unlock", 3), ("rank", "Rank", 3),
            ("item", "Item", 0xffff), ("upgraded", "UpgradedItem", 0xffff),
        ],
    },
    in_place(SYNTHESIS, "lists", MIXDATA, Some(1), "mixdata_cond"),
    in_place(SYNTHESIS, "levels", MIXDATA, Some(2), "mixdata_leve"),
    Table {
        folder: PUZZLES, table: "pieces", file: "15jigsaw.bin", entry: None,
        list: "jigsaw_given", keys: 2,
        named: &[
            ("puzzle", "Picture", 0xff), ("piece", "Part", 0xff), ("name", "Text", 0xffff),
            ("world", "World", 0xff), ("room", "Room", 0xff), ("set", "JigsawIdWorld", 0xff),
            ("flag", "Unk08", 0xffff),
        ],
    },
    in_place(JOURNAL, "worlds", JIMINY, None, "jiminy_worl"),
    in_place(JOURNAL, "story", JIMINY, None, "jiminy_stor"),
    in_place(JOURNAL, "limits", JIMINY, None, "jiminy_limi"),
    in_place(JOURNAL, "missions", JIMINY, None, "jiminy_ques"),
    in_place(JOURNAL, "minigames", JIMINY, None, "jiminy_mini"),
    in_place(JOURNAL, "characters", JIMINY, None, "jiminy_char"),
    in_place(JOURNAL, "album", JIMINY, None, "jiminy_albu"),
    in_place(JOURNAL, "reports", JIMINY, None, "jiminy_anse"),
    in_place(JOURNAL, "puzzles", JIMINY, None, "jiminy_puzz"),
    in_place(GUMMI, "blocks", "gumimenu/gumiblockdata.bin", None, "gummi_block"),
    in_place(GUMMI, "parts", "gumibattle/decogumiparam.bin", None, "gummi_deco"),
];

/// A number a row may name: its name in the recipe, its name for the
/// writer, and the least and most it may be (none for a decimal).
type Number = (&'static str, &'static str, Option<(i64, i64)>);

impl Table {
    /// How many of `numbers` find the row, and every number a row names.
    fn numbers(&self) -> (usize, Vec<Number>) {
        if self.named.is_empty() {
            let fields = data::table_rows::fields(self.list).unwrap_or_default();
            (
                self.keys,
                fields.into_iter().map(|(n, range)| (n, n, range)).collect(),
            )
        } else {
            let numbers = self
                .named
                .iter()
                .map(|(n, to, most)| (*n, *to, Some((0, *most))));
            (self.keys, numbers.collect())
        }
    }
}

/// What a row recipe changes, ready for the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowChange {
    /// The recipe's `name` (empty without one).
    pub name: String,
    /// The game file and, when the table is one entry of it, its place.
    pub file: String,
    pub entry: Option<usize>,
    /// The writer's kind and the rows as its YAML list.
    pub list: String,
    pub yaml: String,
}

/// The names a recipe may write in place of `table`, for a message.
fn tables_of(folder: &str) -> String {
    let names: Vec<&str> = TABLES
        .iter()
        .filter(|t| t.folder == folder)
        .map(|t| t.table)
        .collect();
    names.join(", ")
}

/// A row's `materials` as the six ingredient pairs: `[[item, count], ...]`,
/// the places after the last one written as none.
fn materials(value: &Value, at: &str, out: &mut String) -> Result<(), Problem> {
    let want = "up to six [item, count] pairs";
    let list = value
        .as_array()
        .filter(|l| l.len() <= MATERIALS)
        .ok_or_else(|| Problem::new(at, "is not a list of up to six materials", want))?;
    for k in 0..MATERIALS {
        let (item, count) = match list.get(k) {
            None => (0, 0),
            Some(pair) => {
                let number = |i: usize, least: i64, most: i64| {
                    pair.get(i)
                        .filter(|_| pair.as_array().is_some_and(|p| p.len() == 2))
                        .and_then(Value::as_i64)
                        .filter(|n| (least..=most).contains(n))
                        .ok_or_else(|| {
                            Problem::new(
                                &format!("{at}[{k}]"),
                                "is not an item and how many of it",
                                "[item, count], such as [901, 2]",
                            )
                        })
                };
                // (The game's list of materials ends at the first that is
                // not an item above 0, `data::mixdata::read`.)
                (number(0, 1, 0x7fff)?, number(1, 1, 0xffff)?)
            }
        };
        let n = k + 1;
        out.push_str(&format!(
            "  Ingredient{n}: {item}\n  Ingredient{n}Amount: {count}\n"
        ));
    }
    Ok(())
}

/// A row recipe of `folder` (one of `KINDS`) as written.
pub fn read(folder: &str, v: &Value) -> Result<RowChange, Problem> {
    let of_folder = || TABLES.iter().filter(|t| t.folder == folder);
    let table = match v.get("table") {
        // A kind of one table needs no name for it.
        None | Some(Value::Null) if of_folder().count() == 1 => of_folder().next(),
        given => given
            .and_then(Value::as_str)
            .and_then(|name| of_folder().find(|t| t.table == name)),
    }
    .ok_or_else(|| Problem::new("table", "is not a table of this kind", &tables_of(folder)))?;
    let (keys, numbers) = table.numbers();
    let names = || {
        let names: Vec<&str> = numbers.iter().map(|(n, ..)| *n).collect();
        names.join(", ")
    };
    let rows = v
        .get("rows")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty() && rows.len() <= MOST_ROWS)
        .ok_or_else(|| {
            Problem::new("rows", "is not a list of 1 to 256 rows", "[ { ... }, ... ]")
        })?;
    let with_materials = table.list == "recipe_given";
    let mut yaml = String::new();
    for (i, row) in rows.iter().enumerate() {
        let at = format!("rows[{i}]");
        let map = row
            .as_object()
            .ok_or_else(|| Problem::new(&at, "is not a block of named numbers", "{ ... }"))?;
        let mut lines = String::new();
        let mut changes = 0;
        // What finds the row first, then its numbers in the table's order.
        for (k, (name, to, range)) in numbers.iter().enumerate() {
            let field = format!("{at}.{name}");
            let Some(value) = map.get(*name) else {
                if k < keys {
                    return Err(Problem::new(&field, "is missing", "what finds the row"));
                }
                continue;
            };
            let text = match range {
                Some((least, most)) => value
                    .as_i64()
                    .filter(|n| (*least..=*most).contains(n))
                    .map(|n| n.to_string())
                    .ok_or_else(|| {
                        Problem::new(
                            &field,
                            "is not a whole number in range",
                            &format!("{least} to {most}"),
                        )
                    })?,
                None => value
                    .as_f64()
                    .filter(|n| n.is_finite() && n.abs() <= 1.0e6)
                    .map(|n| n.to_string())
                    .ok_or_else(|| Problem::new(&field, "is not a number", "such as 1.5"))?,
            };
            lines.push_str(&format!("  {to}: {text}\n"));
            changes += usize::from(k >= keys);
        }
        if let Some(value) = map.get("materials").filter(|_| with_materials) {
            materials(value, &format!("{at}.materials"), &mut lines)?;
            changes += 1;
        }
        if let Some(unknown) = map.keys().find(|key| {
            !numbers.iter().any(|(n, ..)| n == key) && !(with_materials && *key == "materials")
        }) {
            return Err(Problem::new(
                &format!("{at}.{unknown}"),
                "is not a number of this table",
                &if with_materials {
                    format!("{}, materials", names())
                } else {
                    names()
                },
            ));
        }
        if changes == 0 {
            return Err(Problem::new(&at, "changes nothing", "a number to change"));
        }
        // The first line's indent becomes the dash of a YAML list.
        yaml.push_str(&lines.replacen("  ", "- ", 1));
    }
    Ok(RowChange {
        name: v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        file: table.file.to_owned(),
        entry: table.entry,
        list: table.list.to_owned(),
        yaml,
    })
}

impl RowChange {
    /// The game file's path and the change the game makes to it. `what`
    /// names it in the game's messages.
    pub fn edit(&self, what: &str) -> (String, Change) {
        let rows = Change::Lists(vec![(
            Source::Made {
                name: what.to_owned(),
                bytes: std::sync::Arc::new(self.yaml.clone().into_bytes()),
            },
            self.list.clone(),
        )]);
        let change = match self.entry {
            None => rows,
            // The entry by its place, as the game's reader takes it (its
            // name and type are not looked at).
            Some(index) => Change::Bar(vec![BarEdit {
                name: String::new(),
                index,
                entry_type: 0,
                content: rows,
            }]),
        };
        (self.file.clone(), change)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::bar::{Bar, BarData, BarItem, write_bar};
    use serde_json::json;

    fn archive(items: Vec<(&[u8; 4], Vec<u8>)>) -> Vec<u8> {
        write_bar(&Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: items
                .into_iter()
                .map(|(name, bytes)| BarItem {
                    entry_type: 1,
                    index: 0,
                    name_bytes: *name,
                    data: BarData::Bytes(bytes),
                })
                .collect(),
            layout: None,
        })
    }

    /// A table of synthetic rows after a 16-byte header: a mark, a version,
    /// the count and a blank word.
    fn headed(mark: &[u8; 4], rows: &[Vec<u8>]) -> Vec<u8> {
        let mut out = mark.to_vec();
        out.extend(3u32.to_le_bytes());
        out.extend((rows.len() as u32).to_le_bytes());
        out.extend([0; 4]);
        out.extend(rows.concat());
        out
    }

    fn applied(folder: &str, recipe: Value, old: &[u8]) -> Vec<u8> {
        let (_, change) = read(folder, &recipe).unwrap().edit("test");
        data::mod_files::apply_change(old, &change, 1 << 20).unwrap()
    }

    /// A synthesis recipe on a synthetic `mixdata.bar`: a recipe row keeps
    /// what the mod does not name, a new one is added, and a level's EXP
    /// changes in place; the game's reader reads them back.
    #[test]
    fn synthesis_recipe_changes_the_lists_the_shop_reads() {
        let mut recipe = vec![0u8; 0x20];
        recipe[..8].copy_from_slice(&[100, 0, 0, 2, 50, 0, 51, 0]);
        recipe[8..12].copy_from_slice(&[7, 0, 3, 0]);
        let level = |exp: u32| [&[1u8, 0, 2, 0, 3, 0, 0, 0][..], &exp.to_le_bytes()[..]].concat();
        let old = archive(vec![
            (b"reci", headed(b"MIRE", &[recipe])),
            (b"cond", headed(b"MICO", &[vec![0; 12]])),
            (b"leve", headed(b"MILV", &[level(0), level(80)])),
            (b"exp\0", headed(b"MIEX", &[vec![0; 16]])),
        ]);
        let new = applied(
            SYNTHESIS,
            json!({ "table": "recipes", "rows": [
                { "id": 100, "materials": [[8, 1], [9, 4]] },
                { "id": 200, "unlock": 1, "rank": 3, "item": 60, "materials": [[8, 2]] } ] }),
            &old,
        );
        let new = applied(
            SYNTHESIS,
            json!({ "table": "levels", "rows": [ { "row": 1, "exp": 40 } ] }),
            &new,
        );
        let mix = data::mixdata::read(&new).unwrap();
        assert_eq!(mix.recipes.len(), 2);
        let first = &mix.recipes[0];
        assert_eq!((first.rank, first.item, first.upgraded), (2, 50, 51));
        assert_eq!(first.materials, [(8, 1), (9, 4)]);
        let added = &mix.recipes[1];
        assert_eq!((added.id, added.unlock, added.item), (200, 1, 60));
        assert_eq!(added.materials, [(8, 2)]);
        assert_eq!((mix.levels[0].exp, mix.levels[1].exp), (0, 40));
        assert_eq!((mix.levels[1].name, mix.levels[1].bit), (1, 3));
        // A row that names nothing to change, and a name the table lacks.
        let bad = |rows: Value| read(SYNTHESIS, &json!({ "table": "levels", "rows": rows }));
        assert!(bad(json!([{ "row": 1 }])).is_err());
        assert!(bad(json!([{ "row": 1, "price": 5 }])).is_err());
    }

    /// A puzzle recipe on a synthetic `15jigsaw.bin`: the piece's room
    /// changes and its other numbers stay; a piece the table lacks is
    /// refused when the change is made.
    #[test]
    fn puzzle_recipe_moves_a_piece_the_table_has() {
        let mut old = vec![2, 0, 0, 0, 2, 0, 0, 0];
        old.extend([1, 4, 0x10, 0x80, 2, 9, 3, 0x55, 0x21, 0]);
        old.extend([1, 5, 0x11, 0x80, 2, 9, 4, 0, 0, 0]);
        old.extend(b"end");
        let recipe = json!({ "rows": [ { "puzzle": 1, "piece": 5, "room": 12, "flag": 300 } ] });
        let new = applied(PUZZLES, recipe, &old);
        assert_eq!(new.len(), old.len());
        assert_eq!(new[..18], old[..18]);
        let pieces = data::journal_table::read_pieces(&new).unwrap();
        let moved = pieces[1];
        assert_eq!((moved.name, moved.world, moved.room), (0x8011, 2, 12));
        assert_eq!((moved.set, moved.flag), (4, 300));
        assert!(new.ends_with(b"end"));
        let absent = json!({ "rows": [ { "puzzle": 3, "piece": 0, "room": 1 } ] });
        let (_, absent) = read(PUZZLES, &absent).unwrap().edit("test");
        assert!(data::mod_files::apply_change(&old, &absent, 1 << 20).is_err());
    }

    /// A Journal recipe on a synthetic `jiminy.bar`: a report's title and a
    /// character's place and scale change where the Journal reads them,
    /// and every other byte of the file is as it was. A recipe of nothing
    /// that differs gives the file back byte for byte.
    #[test]
    fn journal_recipe_changes_rows_in_place() {
        let report = |item: u16| [item.to_le_bytes(), [5, 0], [6, 0], [0xaa, 0xbb]].concat();
        let mut person = vec![0x11u8; 36];
        person[0x1c..0x20].copy_from_slice(&1f32.to_le_bytes());
        let old = archive(vec![
            (b"anse", headed(b"JMAN", &[report(30), report(31)])),
            (b"char", headed(b"JMCH", &[person])),
        ]);
        let same = applied(
            JOURNAL,
            json!({ "table": "reports", "rows": [ { "row": 1, "item": 31 } ] }),
            &old,
        );
        assert_eq!(same, old);
        let new = applied(
            JOURNAL,
            json!({ "table": "reports", "rows": [ { "row": 1, "title": 700 } ] }),
            &old,
        );
        let new = applied(
            JOURNAL,
            json!({ "table": "characters", "rows": [
                { "row": 0, "small_x": -20, "small_scale": 1.5 } ] }),
            &new,
        );
        assert_eq!(new.len(), old.len());
        let differing = new.iter().zip(&old).filter(|(a, b)| a != b).count();
        // Two bytes of the title, two of the place, one of the scale's four.
        assert_eq!(differing, 5);
        let entry = |name: &[u8; 4]| {
            let bar = data::bar::parse_bar(&new).unwrap();
            let item = bar.items.into_iter().find(|i| &i.name_bytes == name);
            match item.map(|i| i.data) {
                Some(BarData::Bytes(bytes)) => bytes,
                _ => panic!("the table is gone"),
            }
        };
        let reports = data::journal_table::read_reports(&entry(b"anse")).unwrap();
        let changed = reports[1];
        assert_eq!((changed.item, changed.title, changed.text), (31, 700, 6));
        assert_eq!(reports[0].title, 5);
        let people = data::journal_table::read_chars(&entry(b"char")).unwrap();
        assert_eq!((people[0].small[0], people[0].small_scale), (-20, 1.5));
        assert_eq!(people[0].name, 0x1111);
        // A row the table does not have is refused when the change is made.
        let absent = json!({ "table": "reports", "rows": [ { "row": 2, "title": 1 } ] });
        let (_, absent) = read(JOURNAL, &absent).unwrap().edit("test");
        assert!(data::mod_files::apply_change(&old, &absent, 1 << 20).is_err());
    }

    /// A Gummi recipe on synthetic block and part tables: a block's cost by
    /// its id and a part's HP by its kind, the rest of each table as it
    /// was.
    #[test]
    fn gummi_recipe_changes_a_block_and_a_part() {
        let block = |id: u16| {
            let mut row = vec![0x22u8; 0x80];
            row[..2].copy_from_slice(&id.to_le_bytes());
            row
        };
        let blocks = [&2u32.to_le_bytes()[..], &block(7)[..], &block(9)[..]].concat();
        let new = applied(
            GUMMI,
            json!({ "table": "blocks", "rows": [ { "id": 9, "cost": 15 } ] }),
            &blocks,
        );
        assert_eq!(new.len(), blocks.len());
        assert_eq!(new[..4 + 0x80 + 0xc], blocks[..4 + 0x80 + 0xc]);
        assert_eq!(new[4 + 0x80 + 0xc..4 + 0x80 + 0xe], [15, 0]);
        assert_eq!(new[4 + 0x80 + 0xe..], blocks[4 + 0x80 + 0xe..]);
        // Parts: rows of the file's own size (here 0x14), found by kind.
        let part = |kind: i32| [&kind.to_le_bytes()[..], &[0x33u8; 0x10][..]].concat();
        let parts = [
            &[1u8, 0, 0, 0, 2, 0, 0, 0][..],
            &part(40)[..],
            &part(41)[..],
        ]
        .concat();
        let new = applied(
            GUMMI,
            json!({ "table": "parts", "rows": [
                { "kind": 41, "hp": 250, "flight_attack": -5 } ] }),
            &parts,
        );
        let at = 8 + 0x14;
        assert_eq!(new[..at + 4], parts[..at + 4]);
        assert_eq!(new[at + 4..at + 6], 250i16.to_le_bytes());
        assert_eq!(new[at + 6..at + 8], [0x33, 0x33]);
        assert_eq!(new[at + 8..at + 10], (-5i16).to_le_bytes());
        assert_eq!(new[at + 10..], parts[at + 10..]);
    }
}
