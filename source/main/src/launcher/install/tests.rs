use super::*;
use std::sync::atomic::{AtomicU64 as Counter, Ordering};
static NEXT: Counter = Counter::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "kh2-launcher-synthetic-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn a_boss_room_keeps_the_sources_and_names_its_area() {
    let dir = Fixture::new();
    let arena = dir.0.join("arena.json");
    fs::write(
        &arena,
        br#"{"arena":{},"spawn":[1,2,3],"spawn_yaw":0.5,"npc":{},"enemy":{"a":1},"hud":{}}"#,
    )
    .unwrap();
    let out = boss_room_config(&arena, &BOSS_FIGHTS[3]).unwrap();
    let room: serde_json::Value = serde_json::from_slice(&fs::read(out).unwrap()).unwrap();
    for gone in ["arena", "spawn", "spawn_yaw", "npc"] {
        assert!(room.get(gone).is_none(), "{gone}");
    }
    assert!(room.get("enemy").is_some() && room.get("hud").is_some());
    assert_eq!(room["area"]["world"], "bb");
    assert_eq!(room["area"]["area"], 11);
    assert_eq!(room["area"]["programs"], serde_json::json!([129, 72, -1]));
}
fn populate(root: &Path) {
    for (file, _) in validation::required_files() {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"synthetic fixture only").unwrap();
    }
}

#[test]
fn start_rooms_are_saved_per_world() {
    let f = Fixture::new();
    assert_eq!(saved_start(&f.0, "eh"), None);
    save_start_in(&f.0, "eh", 4, 1).unwrap();
    save_start_in(&f.0, "tt", 10, 0).unwrap();
    save_start_in(&f.0, "eh", 5, 0).unwrap();
    assert_eq!(saved_start(&f.0, "eh"), Some((5, 0)));
    assert_eq!(saved_start(&f.0, "tt"), Some((10, 0)));
    // A field config starts in the saved room, else the world's default.
    let arena = f.0.join("arena.json");
    fs::write(&arena, br#"{"arena":{},"enemy":{}}"#).unwrap();
    let read = |p: PathBuf| -> serde_json::Value {
        serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
    };
    let eh = read(field_room_config(&arena, "eh", saved_start(&f.0, "eh")).unwrap());
    assert_eq!(eh["area"]["world"], "eh");
    assert_eq!(
        (eh["area"]["area"].as_u64(), eh["area"]["entrance"].as_u64()),
        (Some(5), Some(0))
    );
    assert!(eh.get("arena").is_none());
    let eh = read(field_room_config(&arena, "eh", None).unwrap());
    assert_eq!(eh["area"]["area"].as_u64(), Some(EH_START.0 as u64));
    assert!(field_room_config(&arena, "al", None).is_err());
}

#[test]
fn a_landing_config_names_the_target_and_story() {
    let f = Fixture::new();
    let arena = f.0.join("arena.json");
    fs::write(&arena, br#"{"arena":{},"enemy":{},"hud":"h"}"#).unwrap();
    let out = landing_room_config(&arena, "tt", 9, 0x63, None, &[[0x800, 0x895]]).unwrap();
    assert_eq!(out.file_name().unwrap(), "test-room-wm-landing.json");
    let v: serde_json::Value = serde_json::from_slice(&fs::read(out).unwrap()).unwrap();
    assert_eq!(
        v["area"],
        serde_json::json!({"world":"tt","area":9,"entrance":0x63,"story":[[0x800,0x895]],
                "arrival":1})
    );
    // The arena goes; the battle tables stay for the save it carries.
    assert!(v.get("arena").is_none() && v.get("enemy").is_some() && v["hud"] == "h");
    // A jump by program id carries it as the three programs.
    let out = landing_room_config(&arena, "hb", 9, 0, Some([0x33; 3]), &[]).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&fs::read(out).unwrap()).unwrap();
    assert_eq!(v["area"]["programs"], serde_json::json!([0x33, 0x33, 0x33]));
}

#[test]
fn scan_then_quick_check_then_change_needs_scan() {
    let f = Fixture::new();
    let (game, data) = (f.0.join("game"), f.0.join("data"));
    populate(&game);
    assert_eq!(quick_check(&data, &game, None), Err(CheckError::NeedsScan));
    let progress = AtomicU64::new(0);
    let scanned = full_scan(&data, &game, &progress).unwrap();
    assert!(scanned.manifest.ends_with("source-manifest-01.json"));
    assert_eq!(quick_check(&data, &game, None).unwrap(), scanned);
    // A hint that is not a manifest of this folder is skipped.
    let other = quick_check(&data, &game, Some(&data.join("missing.json"))).unwrap();
    assert_eq!(other, scanned);
    fs::write(game.join(KH2_EXECUTABLE), b"a different synthetic exe").unwrap();
    assert_eq!(quick_check(&data, &game, None), Err(CheckError::NeedsScan));
    let rescanned = full_scan(&data, &game, &progress).unwrap();
    assert!(rescanned.manifest.ends_with("source-manifest-02.json"));
    assert_ne!(rescanned.identity, scanned.identity);
}

#[test]
fn game_found_below_a_library_folder() {
    let f = Fixture::new();
    let game = f.0.join("steamapps").join("common").join("KH");
    fs::create_dir_all(&game).unwrap();
    fs::create_dir_all(f.0.join("steamapps").join("common").join("Other")).unwrap();
    assert_eq!(find_game_below(&f.0), None);
    fs::write(game.join(KH2_EXECUTABLE), b"synthetic").unwrap();
    assert_eq!(find_game_below(&f.0), Some(game.clone()));
    assert_eq!(find_game_below(&f.0.join("steamapps")), Some(game.clone()));
    // Two copies: the player has to choose.
    let second = f.0.join("steamapps").join("common").join("Other");
    fs::write(second.join(KH2_EXECUTABLE), b"synthetic").unwrap();
    assert_eq!(find_game_below(&f.0), None);
}

#[test]
fn made_configs_name_every_file() {
    let f = Fixture::new();
    // Synthetic lookup: every name is found, keyed by its own digest.
    let find = |name: &str| {
        Some((
            "Image/dt/kh2_first.hed".to_owned(),
            name.len(),
            data::path_lookup::md5(name.as_bytes()),
        ))
    };
    write_made_configs(&f.0, "synthetic-identity", &find).unwrap();
    for key in ["title", "room", "talk"] {
        let path = f.0.join(format!("auto-{key}.json"));
        assert_eq!(
            config_identity(&path).as_deref(),
            Some("synthetic-identity")
        );
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("$file"), "{key}");
        // Model selections the config names were written beside it.
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        for sel in [
            &v["actor_selection"],
            &v["weapon_selection"],
            &v["enemy"]["model_selection"],
            &v["npc"]["model_selection"],
        ] {
            if let Some(name) = sel.as_str() {
                assert!(f.0.join(name).is_file(), "{name}");
            }
        }
    }
    let title: serde_json::Value =
        serde_json::from_slice(&fs::read(f.0.join("auto-title.json")).unwrap()).unwrap();
    let hash: Vec<u8> = serde_json::from_value(title["music"]["name_hash"].clone()).unwrap();
    assert_eq!(hash, data::path_lookup::md5(b"vagstream/Title.win32.scd"));
    // A name the install lacks is reported by name.
    let err = write_made_configs(&f.0, "x", &|_: &str| None).unwrap_err();
    assert!(err.contains("is not in the installed game files"), "{err}");
    // The room and talk configs combine into the play config.
    let combined = combined_room_config(&f.0.join("auto-room.json"), &f.0.join("auto-talk.json"));
    assert!(combined.is_ok(), "{combined:?}");
}

#[test]
fn folder_without_executable_is_rejected() {
    let f = Fixture::new();
    assert!(matches!(
        quick_check(&f.0, &f.0, None),
        Err(CheckError::Rejected(_))
    ));
}

#[test]
fn settings_round_trip() {
    let f = Fixture::new();
    assert_eq!(load_settings(&f.0), Settings::default());
    let s = Settings {
        game_folder: Some(f.0.join("game")),
        manifest: Some(f.0.join("m.json")),
        skate3_iso: Some(f.0.join("skate.iso")),
        guide_seen: true,
        preload: Some(true),
        quick_start: QUICK_START,
        touch_controls: crate::touch_controls::TouchMode::Off,
    };
    save_settings(&f.0, &s).unwrap();
    assert_eq!(load_settings(&f.0), s);
    // Settings written before the Skate 3 field still load.
    fs::write(
        f.0.join(SETTINGS),
        r#"{"game_folder":null,"manifest":null}"#,
    )
    .unwrap();
    assert_eq!(load_settings(&f.0), Settings::default());
}

#[test]
fn viewers_come_from_model_and_image_selections() {
    let f = Fixture::new();
    let write = |name: &str, v: serde_json::Value| {
        fs::write(f.0.join(name), v.to_string()).unwrap();
    };
    write(
        "actor-selection-01.json",
        serde_json::json!({"inspect_model_geometry": true}),
    );
    write(
        "shadow-selection-01.json",
        serde_json::json!({"inspect_model_geometry": true}),
    );
    write(
        "tex-selection-01.json",
        serde_json::json!({"inspect_hd_images": true}),
    );
    // Not a selection field the image viewer reads.
    write(
        "old-selection-01.json",
        serde_json::json!({"inspect_images": true}),
    );
    write("other-selection-01.json", serde_json::json!({}));
    // A made selection; the developer's own Sora selection wins.
    write(
        "auto-actor-selection.json",
        serde_json::json!({"inspect_model_geometry": true}),
    );
    write(
        "auto-title-selection.json",
        serde_json::json!({"inspect_hd_images": true}),
    );
    write(
        "launch.json",
        serde_json::json!({"inspect_model_geometry": true}),
    );
    let list = viewers(&f.0);
    let labels: Vec<_> = list.iter().map(|v| (v.label.as_str(), v.program)).collect();
    assert_eq!(
        labels,
        vec![
            ("Image viewer: Tex", "image_inspector"),
            ("Image viewer: Title screen", "image_inspector"),
            ("Model viewer: Shadow", "model_inspector"),
            ("Model viewer: Sora", "model_inspector"),
        ]
    );
    assert!(list[3].selection.ends_with("actor-selection-01.json"));
}

#[test]
fn made_selections_are_viewers_the_viewers_accept() {
    let f = Fixture::new();
    let find = |name: &str| {
        Some((
            "Image/dt/kh2_first.hed".to_owned(),
            name.len(),
            data::path_lookup::md5(name.as_bytes()),
        ))
    };
    write_made_configs(&f.0, "synthetic-identity", &find).unwrap();
    let list = viewers(&f.0);
    let labels: Vec<_> = list.iter().map(|v| (v.label.as_str(), v.program)).collect();
    assert_eq!(
        labels,
        vec![
            ("Image viewer: Title screen", "image_inspector"),
            ("Model viewer: Axel", "model_inspector"),
            ("Model viewer: Kingdom Key", "model_inspector"),
            ("Model viewer: Shadow", "model_inspector"),
            ("Model viewer: Sora", "model_inspector"),
        ]
    );
    // The fields the image viewer's selection reader requires
    // (`data::inspection::read_selected_images`).
    let title: serde_json::Value =
        serde_json::from_slice(&fs::read(&list[0].selection).unwrap()).unwrap();
    assert_eq!(title["schema_version"], 1);
    assert_eq!(title["inspect_hd_images"], true);
    assert_eq!(title["source_content_identity"], "synthetic-identity");
    let item = &title["selections"][0];
    assert!(item["index"].as_str().unwrap().ends_with(".hed"));
    let hash: Vec<u8> = serde_json::from_value(item["name_hash"].clone()).unwrap();
    assert_eq!(hash, data::path_lookup::md5(b"menu/us/title.2ld"));
}

#[test]
fn proton_documents_are_in_the_collections_prefix() {
    assert_eq!(
        proton_documents(Path::new("/lib")),
        Path::new("/lib/steamapps/compatdata/2552430/pfx/drive_c/users/steamuser/Documents")
    );
}

#[test]
fn library_paths_unescape() {
    let text =
        "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
    assert_eq!(
        vdf_values(text, "path"),
        vec![r"D:\SteamLibrary".to_owned()]
    );
}

#[test]
fn combined_config_adds_the_npc_and_checks_identity() {
    let f = Fixture::new();
    let id = "a".repeat(64);
    let arena = f.0.join("arena.json");
    let talk = f.0.join("talk.json");
    fs::write(
        &arena,
        serde_json::json!({"source_content_identity": id, "enemy": {"offset": [0, 0, 250]}})
            .to_string(),
    )
    .unwrap();
    fs::write(
        &talk,
        serde_json::json!({"source_content_identity": id,
                "npc": {"model_selection": "npc.json", "offset": [0, 0, 180], "yaw": 3.0}})
        .to_string(),
    )
    .unwrap();
    let out = combined_room_config(&arena, &talk).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&fs::read(&out).unwrap()).unwrap();
    assert!(v.get("enemy").is_some());
    assert_eq!(v["npc"]["model_selection"], "npc.json");
    assert_eq!(v["npc"]["offset"], serde_json::json!(COMBINED_NPC_OFFSET));
    fs::write(
        &talk,
        serde_json::json!({"source_content_identity": "b", "npc": {}}).to_string(),
    )
    .unwrap();
    assert!(combined_room_config(&arena, &talk).is_err());
}

/// Starts every test of the list from an empty data folder against the
/// installed game (`KH2_TEST_FOLDER` = the Steam game folder): scans
/// it, makes the configs, then runs each program of the built
/// launcher (short unattended runs; the event player only loads):
/// `KH2RW Launcher.exe` from `tools/Build-Launcher.ps1 -Debug` (`KH2RW
/// Launcher` from `build.sh --debug`), else Cargo's `KH2RW` from
/// `cargo build -p main`. Build first; run with `-- --ignored`.
#[test]
#[ignore = "needs the installed game: set KH2_TEST_FOLDER"]
fn every_test_starts_from_an_empty_data_folder() {
    let Some(folder) = std::env::var_os("KH2_TEST_FOLDER") else {
        return;
    };
    let f = Fixture::new();
    let data = f.0.join("data");
    let bound = full_scan(&data, Path::new(&folder), &AtomicU64::new(0)).unwrap();
    let bin = std::env::current_exe()
        .unwrap()
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .to_path_buf();
    let names: &[&str] = if cfg!(windows) {
        &["KH2RW Launcher.exe", "KH2RW.exe"]
    } else {
        &["KH2RW Launcher", "KH2RW"]
    };
    let exe = names
        .iter()
        .map(|n| bin.join(n))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("build the launcher first in {}", bin.display()));
    let bosses = (0..BOSS_FIGHTS.len()).map(|i| format!("boss:{i}"));
    let programs = TESTS
        .iter()
        .map(|t| t.program.to_owned())
        .filter(|p| p != BOSSES)
        .chain(bosses);
    for program in programs {
        let mut args = test_args(&data, &program, &bound).unwrap();
        if matches!(program.as_str(), "event" | "wm" | "sephiroth") {
            args.push("--load-only".into());
        } else {
            args.extend(["--frames".into(), "240".into()]);
        }
        let status = std::process::Command::new(&exe)
            .args(&args)
            .status()
            .unwrap();
        assert!(status.success(), "{program} exited with {status}");
    }
}
