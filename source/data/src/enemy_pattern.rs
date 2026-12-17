//! An enemy's attack pattern (Mythril Studio's enemy recipes, `pattern`):
//! a list of steps the enemy takes in turn, and what it does when a hit
//! makes it flinch, written into a copy of the enemy's own script.
//! [rewrite design: the original has no such tool]
//!
//! ```json
//! "pattern": {
//!   "steps": [ { "attack": "atk_craw_l", "reach": 150 }, { "act": "battle_idle" },
//!              { "attack": "atk_craw_r" } ],
//!   "approach": "move_target",
//!   "when_hit": "move_shadow_round"
//! }
//! ```
//!
//! Each name is one of the script's own acts (its act table: the routines it
//! registers with `trap_act_table_add`). An `attack` step comes within
//! `reach` of its target first (starting the `approach` act while it is
//! farther, three times at most: an enemy whose approach stops farther off
//! than `reach` then attacks from where it stands), then starts its act; an
//! `act` step starts its act. When the act
//! ends the script's main loop starts `mode_battle` again, which is now the
//! pattern: the next step. `when_hit` takes the place of the damage trigger
//! (key 6): a hit with a reaction starts that act.
//!
//! The pattern is assembled (`bdscript_write`) at the end of the script's
//! code, the `mode_battle` entry of its act table pointed at it, the damage
//! trigger pointed at its hit routine, and the work area made 16 bytes
//! larger for the step counter and the count of approaches. It calls only these script services:
//! `trap_btlobj_target` (2:23), `trap_target_search` (1:121),
//! `trap_target_pos` (1:120), `trap_obj_pos` (1:147), `trap_vector_sub`
//! (0:5), `trap_vector_normalize` (0:7), `trap_obj_act_start` (1:8) and
//! `trap_damage_is_reaction` (2:8), each as the script's own routines call
//! them (the Shadow's distance routine is the model of the reach test).
use crate::bdscript::Program;
use serde_json::Value;
use std::io;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// The act the script's main loop starts whenever no act runs.
pub const BATTLE: &str = "mode_battle";
/// The damage trigger's key (`enemy::object::DAMAGE`).
const DAMAGE_TRIGGER: u32 = 6;
/// The most steps a pattern holds.
pub const MOST_STEPS: usize = 32;
/// How often in a row an attack step runs the approach act before it
/// attacks from where it stands.
const MOST_APPROACHES: u32 = 3;

/// One act of a script's act table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Act {
    pub name: String,
    /// The word its name starts at (what `push.bd` names it by).
    pub string: u32,
    /// Its routine's word.
    pub entry: u32,
    /// The `push` whose number is the routine's word.
    pub entry_at: u32,
    /// Its priority (an attack's is higher).
    pub priority: u16,
}

/// One step of a pattern.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Come within `reach` of the target, then start the act.
    Attack { act: String, reach: f32 },
    /// Start the act.
    Act { act: String },
}

/// A pattern as a recipe gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub steps: Vec<Step>,
    /// The act an `attack` step starts while its target is out of reach.
    pub approach: String,
    pub when_hit: Option<String>,
}

/// An attack step's reach when the recipe gives none (the Shadow's own
/// distance for its left claw).
pub const REACH: f32 = 150.;

/// The recipe's `pattern` block.
pub fn read(v: &Value) -> Result<Pattern, String> {
    let name = |v: Option<&Value>, at: &str| -> Result<String, String> {
        v.and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() < 32 && s.bytes().all(|b| b.is_ascii_graphic()))
            .map(str::to_owned)
            .ok_or_else(|| format!("{at} is not one of the enemy's acts"))
    };
    let list = v
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("pattern.steps is not a list of steps")?;
    if list.is_empty() || list.len() > MOST_STEPS {
        return Err(format!("pattern.steps holds 1 to {MOST_STEPS} steps"));
    }
    let mut steps = Vec::new();
    for (i, s) in list.iter().enumerate() {
        let at = format!("pattern.steps[{i}]");
        if let Some(act) = s.get("attack") {
            let reach = match s.get("reach") {
                None | Some(Value::Null) => REACH,
                Some(r) => r
                    .as_f64()
                    .filter(|r| (10. ..=5000.).contains(r))
                    .ok_or_else(|| format!("{at}.reach is not a distance from 10 to 5000"))?
                    as f32,
            };
            steps.push(Step::Attack {
                act: name(Some(act), &format!("{at}.attack"))?,
                reach,
            });
        } else if s.get("act").is_some() {
            steps.push(Step::Act {
                act: name(s.get("act"), &format!("{at}.act"))?,
            });
        } else {
            return Err(format!("{at} is neither an attack nor an act"));
        }
    }
    let approach = match v.get("approach") {
        None | Some(Value::Null) => "move_target".to_owned(),
        a => name(a, "pattern.approach")?,
    };
    let when_hit = match v.get("when_hit") {
        None | Some(Value::Null) => None,
        a => Some(name(a, "pattern.when_hit")?),
    };
    Ok(Pattern {
        steps,
        approach,
        when_hit,
    })
}

/// The script's act table: each `trap_act_table_add` (1:6) with the twelve
/// numbers pushed before it (the table, the name, the flags, the routine
/// and the callbacks).
pub fn acts(script: &[u8]) -> io::Result<Vec<Act>> {
    let program = Program::read(script)?;
    let end = (script.len().saturating_sub(16) / 2) as u32;
    let string_at = |word: u32| -> Option<String> {
        let rest = script.get(16 + 2 * word as usize..)?;
        let n = rest.iter().position(|&b| b == 0)?;
        let s = &rest[..n];
        (!s.is_empty() && s.len() < 64 && s.iter().all(u8::is_ascii_graphic))
            .then(|| String::from_utf8_lossy(s).into_owned())
    };
    let mut recent: Vec<crate::bdscript::Instruction> = Vec::new();
    let mut out = Vec::new();
    let mut address = program.code_start;
    while address < end {
        let Ok(i) = program.instruction(address) else {
            recent.clear();
            address += 1;
            continue;
        };
        address += i.words;
        if i.trap() == Some((1, 6)) && recent.len() >= 12 {
            let args = &recent[recent.len() - 12..];
            let push = |k: usize| -> Option<(u32, u32)> {
                let a = &args[k];
                (a.opcode & 0x3f == 0 && a.operands.len() == 2)
                    .then(|| (a.operands[0] | a.operands[1] << 16, a.address))
            };
            let name = &args[1];
            if name.opcode == 0x00e0
                && let (Some((flags, _)), Some((entry, entry_at))) = (push(2), push(3))
                && let Some(n) = string_at(name.operands[0])
            {
                out.push(Act {
                    name: n,
                    string: name.operands[0],
                    entry,
                    entry_at,
                    priority: flags as u16,
                });
            }
        }
        recent.push(i);
        if recent.len() > 16 {
            recent.remove(0);
        }
    }
    Ok(out)
}

/// The pattern's steps in words, one line each, for a person to read.
pub fn describe(pattern: &Pattern, words: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut out = Vec::new();
    let n = pattern.steps.len();
    for (k, s) in pattern.steps.iter().enumerate() {
        let line = match s {
            Step::Attack { act, reach } => format!(
                "{}. Comes within {reach} units of its target ({}), then {}.",
                k + 1,
                words(&pattern.approach),
                words(act)
            ),
            Step::Act { act } => format!("{}. {}.", k + 1, capital(&words(act))),
        };
        out.push(line);
    }
    out.push(if n == 1 {
        "Then the same again.".to_owned()
    } else {
        "Then back to step 1.".to_owned()
    });
    if let Some(hit) = &pattern.when_hit {
        out.push(format!("When a hit makes it flinch: {}.", words(hit)));
    }
    out
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The script with the pattern written into it.
pub fn patch_script(script: &[u8], pattern: &Pattern) -> io::Result<Vec<u8>> {
    let table = acts(script)?;
    let battle = table
        .iter()
        .find(|a| a.name == BATTLE)
        .ok_or_else(|| invalid(format!("this enemy's script has no {BATTLE} act")))?;
    let string_of = |name: &str| -> io::Result<u32> {
        table
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.string)
            .ok_or_else(|| {
                let known: Vec<&str> = table.iter().map(|a| a.name.as_str()).collect();
                invalid(format!(
                    "{name} is not one of this enemy's acts ({})",
                    known.join(", ")
                ))
            })
    };
    let program = Program::read(script)?;
    let damage = program
        .triggers
        .iter()
        .position(|t| t.id as u32 == DAMAGE_TRIGGER);
    if pattern.when_hit.is_some() && damage.is_none() {
        return Err(invalid("this enemy's script has no hit trigger"));
    }
    // Where the script keeps its object, for the hit routine.
    let object = match (&pattern.when_hit, damage) {
        (Some(_), Some(k)) => {
            object_at(&program, program.triggers[k].address).ok_or_else(|| {
                invalid("this enemy's hit trigger does not show where its object is kept")
            })?
        }
        _ => 8,
    };
    if pattern.steps.is_empty() || pattern.steps.len() > MOST_STEPS {
        return Err(invalid(format!("a pattern holds 1 to {MOST_STEPS} steps")));
    }
    let work = program.work_bytes.next_multiple_of(16);
    // (The step counter, then how often the approach act ran for this step.)
    let tries = work + 4;
    // (Only an attack step moves in: a pattern of plain acts needs none.)
    let approach = if pattern
        .steps
        .iter()
        .any(|s| matches!(s, Step::Attack { .. }))
    {
        string_of(&pattern.approach)?
    } else {
        0
    };
    // The pattern, after the script's own code.
    let mut s = String::new();
    let mut line = |t: &str| {
        s.push_str(t);
        s.push('\n');
    };
    line("mythril_pattern:");
    line("b mythril_main");
    line("mythril_hit:");
    line("b mythril_hit_main");
    line("mythril_main:");
    line("pop.sp 0");
    // The target, as the script's own target search finds it.
    line("push.d.sp 0");
    line("syscall 2, 23");
    line("push.d.sp 0");
    line("push 0");
    line("syscall 1, 121");
    line("mythril_next:");
    line(&format!("push.d.wp {work}"));
    line("pop.sp 4");
    let n = pattern.steps.len();
    let start = |line: &mut dyn FnMut(&str), string: u32| {
        line("push.d.sp 0");
        line(&format!("push.bd {string}"));
        line("syscall 1, 8");
    };
    for (k, step) in pattern.steps.iter().enumerate() {
        line(&format!("mythril_step{k}:"));
        line("push.d.sp 4");
        line(&format!("push {k}"));
        line("sub");
        line(&format!("bnez mythril_step{}", k + 1));
        let next = (k + 1) % n;
        match step {
            Step::Attack { act, reach } => {
                // How far the target is, along the floor.
                for t in [
                    "push.d.sp 0",
                    "syscall 2, 23",
                    "syscall 1, 120",
                    "memcpy.sp 16, 48",
                    "push.sp 48",
                    "push.d.sp 0",
                    "syscall 1, 147",
                    "memcpy.sp 16, 64",
                    "push.sp 64",
                    "syscall 0, 5",
                    "memcpy.sp 16, 80",
                    "push.sp 80",
                    "memcpy.sp 16, 16",
                    "push.sp 16",
                    "push 4",
                    "add",
                    "push.s 0",
                    "memcpy 0",
                    "push.sp 16",
                    "syscall 0, 7",
                ] {
                    line(t);
                }
                line(&format!("push.s {}", float(*reach)));
                line("sub.s");
                line("sltz.s");
                line(&format!("beqz mythril_far{k}"));
                line(&format!("mythril_go{k}:"));
                line("push 0");
                line(&format!("pop.wp {tries}"));
                start(&mut line, string_of(act)?);
                line(&format!("push {next}"));
                line(&format!("pop.wp {work}"));
                line("b mythril_end");
                // Still far: the approach act again, MOST_APPROACHES times
                // at most, then the attack from where it stands.
                line(&format!("mythril_far{k}:"));
                line(&format!("push.d.wp {tries}"));
                line(&format!("push {MOST_APPROACHES}"));
                line("sub");
                line("sltz");
                line(&format!("beqz mythril_go{k}"));
                line(&format!("push.d.wp {tries}"));
                line("push 1");
                line("add");
                line(&format!("pop.wp {tries}"));
                start(&mut line, approach);
                line("b mythril_end");
            }
            Step::Act { act } => {
                start(&mut line, string_of(act)?);
                line(&format!("push {next}"));
                line(&format!("pop.wp {work}"));
                line("b mythril_end");
            }
        }
    }
    // A count out of the list (never written): the first step.
    line(&format!("mythril_step{n}:"));
    line("push 0");
    line(&format!("pop.wp {work}"));
    line("b mythril_next");
    line("mythril_end:");
    line("ret");
    line("mythril_hit_main:");
    line("pop.sp 4");
    line(&format!("push.wp {object}"));
    line("pop.sp 0");
    if let Some(hit) = &pattern.when_hit {
        line("push.d.sp 4");
        line("syscall 2, 8");
        line("beqz mythril_hit_end");
        start(&mut line, string_of(hit)?);
    }
    line("mythril_hit_end:");
    line("ret");
    // Written after the script's own code (before a `.bss` section).
    let text = crate::bdscript_write::disassemble(script)?;
    let text = match text.find("\nsection .bss") {
        Some(at) => format!("{}\n{s}{}", &text[..at], &text[at..]),
        None => format!("{}\n{s}", text.trim_end()),
    };
    let mut out = crate::bdscript_write::assemble(&text)?;
    // The script's own bytes come first, unchanged.
    let own = script.len().next_multiple_of(2);
    if out.len() <= own || out[..script.len()] != *script {
        return Err(invalid("the script does not assemble back as it was"));
    }
    let base = ((own - 16) / 2) as u32;
    // `mode_battle`'s routine: the pattern.
    let at = 16 + 2 * (battle.entry_at as usize + 1);
    out[at..at + 2].copy_from_slice(&(base as u16).to_le_bytes());
    out[at + 2..at + 4].copy_from_slice(&((base >> 16) as u16).to_le_bytes());
    // The damage trigger: the hit routine.
    if let (Some(k), Some(_)) = (damage, &pattern.when_hit) {
        let at = 28 + 8 * k + 4;
        out[at..at + 4].copy_from_slice(&(base + 2).to_le_bytes());
    }
    // The step counter's room.
    out[16..20].copy_from_slice(&(work + 16).to_le_bytes());
    Ok(out)
}

/// Where a script keeps its object: the work address its own damage
/// trigger hands its hit routine first (`push.wp N`: 8 in the Shadow's
/// script, 0 in the Large Body's). `None` when the trigger does not start
/// that way.
fn object_at(program: &Program, trigger: u32) -> Option<u32> {
    const PUSH_WP: u16 = 0x0060;
    let mut at = trigger;
    for _ in 0..8 {
        let i = program.instruction(at).ok()?;
        if i.opcode == PUSH_WP {
            return i.operands.first().copied();
        }
        if i.target.is_some() {
            return None;
        }
        at += i.words;
    }
    None
}

/// Whether a pattern's `when_hit` can be written into this script: it has
/// a damage trigger, and the trigger shows where the script's object is.
pub fn takes_when_hit(script: &[u8]) -> bool {
    Program::read(script).is_ok_and(|program| {
        program
            .triggers
            .iter()
            .find(|t| t.id as u32 == DAMAGE_TRIGGER)
            .is_some_and(|t| object_at(&program, t.address).is_some())
    })
}

/// A float as the assembler reads one.
fn float(v: f32) -> String {
    if v.fract() == 0. {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// A made enemy's own object (an enemy recipe's `object` block): a copy of
/// one of the game's objects under an id of its own, so a room can hold it
/// beside the game's. It has the made enemy's stats row where its script
/// binds the row it is based on, and the recipe's pattern in its own copy of
/// the script; the game's objects of that model keep their row and script.
/// [rewrite design: the original binds a row and a script to a model]
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// Its own `00objentry` id.
    pub object: u32,
    /// The game's object it is a copy of.
    pub like: u32,
    /// The ENMP row the game's script binds, and the made enemy's own.
    pub base: u16,
    pub row: u16,
    pub pattern: Option<Pattern>,
}

/// The most a made object's id is (a spawn record names it in 16 bits).
pub const MOST_OBJECT: u32 = 0xffff;

/// A made enemy as the game's mod layer carries it:
/// `{ "object", "like", "base", "row", "pattern" }`.
pub fn read_made(v: &Value) -> Result<Made, String> {
    let number = |key: &str, most: u64| -> Result<u64, String> {
        v.get(key)
            .and_then(Value::as_u64)
            .filter(|n| *n <= most)
            .ok_or_else(|| format!("{key} is not a number up to {most}"))
    };
    let made = Made {
        object: number("object", u64::from(MOST_OBJECT))? as u32,
        like: number("like", u64::from(MOST_OBJECT))? as u32,
        base: number("base", 0xffff)? as u16,
        row: number("row", 0xffff)? as u16,
        pattern: match v.get("pattern") {
            None | Some(Value::Null) => None,
            Some(p) => Some(read(p)?),
        },
    };
    if made.object == made.like {
        return Err("object is the game's object it copies".to_owned());
    }
    Ok(made)
}

/// The made enemies of the enabled mods, by their own objects.
static MADE: std::sync::RwLock<Vec<Made>> = std::sync::RwLock::new(Vec::new());

/// The made enemies of the enabled mods (set once the mods are read; the
/// first of two with one object stays).
pub fn set_made(list: Vec<Made>) {
    let mut kept: Vec<Made> = Vec::new();
    for m in list {
        if !kept.iter().any(|k| k.object == m.object) {
            kept.push(m);
        }
    }
    *MADE.write().unwrap_or_else(|e| e.into_inner()) = kept;
}

/// The made enemy whose own object `object` is.
pub fn made(object: u32) -> Option<Made> {
    MADE.read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|m| m.object == object)
        .cloned()
}

/// The stats row a made enemy's object fights with where its script binds
/// `row`: its own for the row it is based on, else `row`.
pub fn made_row(object: u32, row: u16) -> u16 {
    made(object)
        .filter(|m| m.base == row)
        .map_or(row, |m| m.row)
}

/// The object table (`00objentry.bin`: a count at +4, records of 0x60
/// bytes in id order) with the made enemy's object: the record of the
/// object it copies, under its own id.
pub fn objects_with(table: &[u8], made: &Made) -> io::Result<Vec<u8>> {
    const RECORD: usize = 0x60;
    let count = table
        .get(4..8)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .ok_or_else(|| invalid("the object table is too short"))?;
    let end = count
        .checked_mul(RECORD)
        .and_then(|n| n.checked_add(8))
        .filter(|end| *end <= table.len())
        .ok_or_else(|| invalid("the object table is cut short"))?;
    let id_at =
        |k: usize| u32::from_le_bytes(table[8 + k * RECORD..12 + k * RECORD].try_into().unwrap());
    if (0..count).any(|k| id_at(k) == made.object) {
        return Err(invalid(format!(
            "object {} is in the game already; a made enemy's object needs an id of its own",
            made.object
        )));
    }
    let like = (0..count)
        .find(|&k| id_at(k) == made.like)
        .ok_or_else(|| invalid(format!("the game has no object {} to copy", made.like)))?;
    let mut record = table[8 + like * RECORD..8 + (like + 1) * RECORD].to_vec();
    record[..4].copy_from_slice(&made.object.to_le_bytes());
    let before = (0..count).take_while(|&k| id_at(k) < made.object).count();
    let at = 8 + before * RECORD;
    let mut out = Vec::with_capacity(table.len() + RECORD);
    out.extend_from_slice(&table[..at]);
    out.extend_from_slice(&record);
    out.extend_from_slice(&table[at..end]);
    out.extend_from_slice(&table[end..]);
    out[4..8].copy_from_slice(&(count as u32 + 1).to_le_bytes());
    Ok(out)
}

/// A model file (`obj/<name>.mdlx`, a BAR) with the pattern written into
/// its script (its first type-3 entry).
pub fn patch_model(model: &[u8], pattern: &Pattern) -> io::Result<Vec<u8>> {
    let mut archive = crate::bar::parse_bar(model)?;
    let item = archive
        .items
        .iter_mut()
        .find(|i| {
            i.entry_type == 3 && matches!(&i.data, crate::bar::BarData::Bytes(b) if !b.is_empty())
        })
        .ok_or_else(|| invalid("this model has no script"))?;
    let crate::bar::BarData::Bytes(script) = &item.data else {
        return Err(invalid("this model has no script"));
    };
    let patched = patch_script(script, pattern)?;
    item.data = crate::bar::BarData::Bytes(patched);
    Ok(crate::bar::write_bar(&archive))
}
