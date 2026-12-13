//! CONFIG: the original debug menu's EDIT settings, kept in
//! `player::debug_config` so every crate's damage and EXP paths read them.
use player::debug_config as dc;
use std::sync::atomic::{AtomicBool, AtomicU32};

/// The percent steps Left and Right move through.
const PERCENTS: [u32; 12] = [0, 10, 25, 50, 75, 100, 125, 150, 200, 300, 500, 1000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    MoveSpeed,
    PlayerDamage,
    AllyDamage,
    EnemyDamage,
    ExpRate,
    DriveAnyTime,
    InfiniteItems,
    Turbo,
    FreeAbility,
    OneHit,
    Noclip,
    FlySpeed,
    EnemiesIgnore,
}

enum Store {
    Percent(&'static AtomicU32),
    Switch(&'static AtomicBool),
}

impl Setting {
    pub const ALL: [Self; 13] = [
        Self::MoveSpeed,
        Self::PlayerDamage,
        Self::AllyDamage,
        Self::EnemyDamage,
        Self::ExpRate,
        Self::DriveAnyTime,
        Self::InfiniteItems,
        Self::Turbo,
        Self::FreeAbility,
        Self::OneHit,
        Self::Noclip,
        Self::FlySpeed,
        Self::EnemiesIgnore,
    ];

    fn store(self) -> Store {
        match self {
            Self::MoveSpeed => Store::Percent(&dc::MOVE_SPEED),
            Self::PlayerDamage => Store::Percent(&dc::PLAYER_DAMAGE),
            Self::AllyDamage => Store::Percent(&dc::ALLY_DAMAGE),
            Self::EnemyDamage => Store::Percent(&dc::ENEMY_DAMAGE),
            Self::ExpRate => Store::Percent(&dc::EXP_RATE),
            Self::DriveAnyTime => Store::Switch(&dc::DRIVE_ANY_TIME),
            Self::InfiniteItems => Store::Switch(&dc::INFINITE_ITEMS),
            Self::Turbo => Store::Switch(&dc::TURBO),
            Self::FreeAbility => Store::Switch(&dc::FREE_ABILITY),
            Self::OneHit => Store::Switch(&dc::ONE_HIT_KILLS),
            Self::Noclip => Store::Switch(&dc::NOCLIP),
            Self::FlySpeed => Store::Percent(&dc::FLY_SPEED),
            Self::EnemiesIgnore => Store::Switch(&dc::ENEMIES_IGNORE),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::MoveSpeed => "Move speed",
            Self::PlayerDamage => "Sora's damage",
            Self::AllyDamage => "Party damage",
            Self::EnemyDamage => "Enemy damage",
            Self::ExpRate => "EXP rate",
            Self::DriveAnyTime => "Infinite Drive",
            Self::InfiniteItems => "Infinite items",
            Self::Turbo => "Button turbo",
            Self::FreeAbility => "Free growth abilities",
            Self::OneHit => "One-hit kills",
            Self::Noclip => "Noclip (fly)",
            Self::FlySpeed => "Fly speed",
            Self::EnemiesIgnore => "Enemies ignore Sora",
        }
    }

    pub fn adjustable(self) -> bool {
        matches!(self.store(), Store::Percent(_))
    }

    /// The original E3 menu's place for the setting, where it had one
    /// (OpenKH's KH2FM+ debug menu notes; shown small in the footer).
    pub fn e3(self) -> &'static str {
        match self {
            Self::MoveSpeed => "E3 menu: CONFIG > EDIT, movement speed",
            Self::PlayerDamage | Self::AllyDamage | Self::EnemyDamage => {
                "E3 menu: CONFIG > EDIT, attack damage"
            }
            Self::ExpRate => "E3 menu: CONFIG > EDIT, EXP rate",
            Self::DriveAnyTime => "E3 menu: CONFIG > EDIT, Drive any time",
            Self::InfiniteItems => "E3 menu: CONFIG > EDIT, infinite items",
            Self::Turbo => "E3 menu: CONFIG > EDIT > ONIOSHI",
            Self::FreeAbility => "E3 menu: CONFIG > EDIT > FREE ABILITY",
            Self::OneHit | Self::Noclip | Self::FlySpeed | Self::EnemiesIgnore => "",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Self::MoveSpeed => "Left/Right change Sora's walk and run speed.",
            Self::PlayerDamage => "Left/Right scale the damage Sora deals.",
            Self::AllyDamage => "Left/Right scale the damage Donald, Goofy and guests deal.",
            Self::EnemyDamage => "Left/Right scale the damage enemies deal to the party.",
            Self::ExpRate => "Left/Right scale the EXP a defeat gives.",
            Self::DriveAnyTime => {
                "The Drive gauge stays full, forms never run out, no party member needed."
            }
            Self::InfiniteItems => "A used item stays in its slot.",
            Self::Turbo => "Holding the attack button keeps attacking.",
            Self::FreeAbility => {
                "High Jump, Quick Run, Aerial Dodge and Glide at top level in every form, 0 AP."
            }
            Self::OneHit => {
                "Sora's hits defeat any enemy at once (a scripted fight may still hold)."
            }
            Self::Noclip => {
                "Fly through walls and floors: move to steer, hold Jump to rise, Guard to sink."
            }
            Self::FlySpeed => "Left/Right: how fast noclip flies, against Sora's run speed.",
            Self::EnemiesIgnore => "Enemies stop chasing and attacking Sora; their hits miss him.",
        }
    }

    pub fn value(self) -> String {
        match self.store() {
            Store::Percent(p) => format!("{}%", dc::percent(p)),
            Store::Switch(b) => if dc::on(b) { "On" } else { "Off" }.into(),
        }
    }

    /// Steps a percent along `PERCENTS`, or flips a switch.
    pub fn change(self, step: i32) {
        match self.store() {
            Store::Percent(p) => {
                let now = dc::percent(p);
                let at = PERCENTS.iter().position(|&v| v >= now).unwrap_or(5) as i32;
                let next = (at + step.signum()).clamp(0, PERCENTS.len() as i32 - 1);
                dc::set_percent(p, PERCENTS[next as usize]);
            }
            Store::Switch(b) => dc::set(b, !dc::on(b)),
        }
    }
}
