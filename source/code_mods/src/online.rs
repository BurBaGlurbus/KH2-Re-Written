//! Host API 1.22 `online`: the player's Steam as the game has it, held here
//! by the part that starts it (`main`'s `steam`) for the mods that ask.
//! Nothing here knows Steam's own library. [rewrite design: the original has
//! no mods and no online play]

use std::sync::Mutex;

/// The player's Steam, as it was when the game started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Steam {
    /// This build of the game was made without it.
    #[default]
    NotBuilt,
    /// The game started without it: Steam was closed, or nobody is signed in.
    Off,
    /// It was on, and the player's name there.
    On { name: String },
}

static STEAM: Mutex<Steam> = Mutex::new(Steam::NotBuilt);

/// The game, once it has tried to start Steam.
pub fn set_steam(steam: Steam) {
    if let Ok(mut g) = STEAM.lock() {
        *g = steam;
    }
}

pub fn steam() -> Steam {
    STEAM.lock().map(|g| g.clone()).unwrap_or_default()
}
