//! The player's Steam, for a party over the internet: started with the game,
//! its callbacks run every frame, and handed to the mods (host API 1.22,
//! `code_mods::online`). Only in a build with the `steam` feature
//! (`build.bat -Steam`): it runs as Valve's test app (App ID 480,
//! "Spacewar"), which is for private tests. Without Steam the game plays as
//! ever. [rewrite design: KH2 has no online play]
use bevy::prelude::*;
use code_mods::online;
use steamworks::Client;

/// Valve's test app, which every Steam account may run.
const APP_ID: u32 = 480;

/// Steam, for as long as the app lasts: dropping it signs the game off.
#[derive(Resource)]
pub struct Steam(Client);

/// Starts Steam when it is open, before the graphics device is made: Steam's
/// own window over the game (the overlay) hooks into it as it is made.
///
/// Unattended runs leave it alone, or the player's friends see him playing;
/// `KH2RW_STEAM=1` starts it there too, `KH2RW_STEAM=0` never does (for the
/// runs that count as the player's own: the launcher's captures,
/// `--load-only`).
pub fn start(unattended: bool) -> Option<Steam> {
    let steam = if wanted(unattended, visual::env::var("KH2RW_STEAM")) {
        Client::init_app(APP_ID).map_err(|e| e.to_string())
    } else {
        Err("not asked for in this run".to_owned())
    };
    // (Neither line has the player's name: logs are passed around. Steam's
    // own library writes the account's number to stderr as it starts.)
    let client = match steam {
        Ok(client) => client,
        Err(why) => {
            eprintln!("Steam: off ({why})");
            crash_report::set_detail("Steam", "off");
            online::set_steam(online::Steam::Off);
            return None;
        }
    };
    eprintln!("Steam: on (App ID {APP_ID})");
    crash_report::set_detail("Steam", "on");
    let name = client.friends().name();
    online::set_steam(online::Steam::On { name });
    Some(Steam(client))
}

/// Keeps it in the app, with its callbacks run every frame.
pub fn keep(app: &mut App, steam: Option<Steam>) {
    if let Some(steam) = steam {
        app.insert_resource(steam)
            .add_systems(First, |steam: Res<Steam>| steam.0.run_callbacks());
    }
}

fn wanted(unattended: bool, switch: Option<&str>) -> bool {
    match switch {
        Some(s) => s != "0",
        None => !unattended,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unattended_runs_leave_steam_alone_unless_told() {
        assert!(wanted(false, None) && !wanted(true, None));
        assert!(wanted(true, Some("1")) && !wanted(false, Some("0")));
    }
}
