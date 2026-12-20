//! Checks that mods still load, with no game install and no play
//! (docs/modding/compatibility.md): each mod is read as the mods folder
//! reads it (`kh2rw::mods::read_path`), a folder mod also packed as a
//! `.kh2mod` and as a Mythril Studio `.mspproj` and read again, and a code
//! mod's module compiled and linked as the game does
//! (`code_mods::check`), without running it. Prints one line a mod: OK,
//! WARN (it loads, with notes) or FAIL, and why.
//!
//! cargo run -p main --example mod_compat_check --locked -- [folder or mod ...]
//!
//! With no argument it checks `modding/samples`. A folder of mods is
//! checked mod by mod; under a folder named `refuse` each mod is expected
//! to be refused, and is OK when it is, with the reason shown. The exit
//! code is 1 when anything turned out other than expected.
use kh2rw::mods::{self, Entry};
use std::path::{Path, PathBuf};

#[derive(PartialEq)]
enum Verdict {
    Ok,
    Warn,
    Fail,
}

/// One read of a mod: the verdict and the lines that explain it.
fn judge(entry: &Entry) -> (Verdict, Vec<String>) {
    let m = match entry {
        Entry::Broken { why, .. } => return (Verdict::Fail, vec![why.clone()]),
        Entry::Mod(m) => m,
    };
    let kind = if m.openkh {
        "OpenKH mod".to_owned()
    } else if m.code.is_some() {
        format!("code mod, mod format {}", m.format)
    } else {
        format!("mod format {}", m.format)
    };
    let mut lines = vec![format!(
        "\"{}\" ({kind}): {} file{}, {} change{}, {} attack recipe{}",
        m.name,
        m.files.len(),
        if m.files.len() == 1 { "" } else { "s" },
        m.edits.len(),
        if m.edits.len() == 1 { "" } else { "s" },
        m.creations.len(),
        if m.creations.len() == 1 { "" } else { "s" },
    )];
    let mut verdict = if m.warnings.is_empty() {
        Verdict::Ok
    } else {
        Verdict::Warn
    };
    lines.extend(m.warnings.iter().map(|w| format!("note: {w}")));
    if let Some((counted, notes)) = mods::assets_report(m) {
        lines.push(counted);
        if !notes.is_empty() {
            verdict = Verdict::Warn;
        }
        lines.extend(notes.into_iter().map(|n| format!("note: {n}")));
    }
    if let Some(code) = &m.code {
        lines.push(format!("host API asked: {}", code.spec.api));
        if let Some(problem) = code.spec.problems.first() {
            verdict = Verdict::Fail;
            lines.push(problem.clone());
        } else {
            let wasm = code
                .module
                .as_ref()
                .map(|s| s.read(code_mods::MODULE_LIMIT));
            match wasm {
                Some(Ok(bytes)) => match code_mods::check(&bytes, &code.spec) {
                    Ok(found) => {
                        lines.push(format!(
                            "code links: {} import{}, built for host API {}",
                            found.imports,
                            if found.imports == 1 { "" } else { "s" },
                            found
                                .built_for
                                .map_or_else(|| "(not said)".to_owned(), |v| v.to_string())
                        ));
                        for (name, since) in &found.newer_than_asked {
                            verdict = Verdict::Warn;
                            lines.push(format!(
                                "note: it uses \"{name}\" (host API {since}) but asks for {}; write \"api\": \"{since}\"",
                                code.spec.api
                            ));
                        }
                    }
                    Err(why) => {
                        verdict = Verdict::Fail;
                        lines.push(why);
                    }
                },
                Some(Err(e)) => {
                    verdict = Verdict::Fail;
                    lines.push(format!("its code could not be read: {e}"));
                }
                None => {
                    verdict = Verdict::Fail;
                    lines.push("its code is not in the mod".to_owned());
                }
            }
        }
    }
    (verdict, lines)
}

/// The mods at `path`: the one mod it is, else each mod in it (folders
/// down to where a `mod.json` or `mod.yml` is).
fn mods_in(path: &Path, out: &mut Vec<PathBuf>) {
    let is_mod = path.join(data::mod_format::MANIFEST).is_file()
        || path.join(mods::openkh::MANIFEST).is_file()
        || path.is_file();
    if is_mod {
        out.push(path.to_path_buf());
        return;
    }
    let mut inner: Vec<PathBuf> = std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() || mods::read_path(p).is_some())
        .collect();
    inner.sort();
    for p in inner {
        mods_in(&p, out);
    }
}

/// A folder mod packed as the given extension in `dir` (the Mods screen's
/// export, the same ZIP a Studio project is).
fn packed(folder: &Path, dir: &Path, ext: &str) -> Result<PathBuf, String> {
    let stem = folder
        .file_name()
        .map_or_else(|| "mod".into(), |n| n.to_string_lossy().into_owned());
    let file = mods::export(folder, &stem, dir)?;
    if ext == mods::EXTENSION {
        return Ok(file);
    }
    let renamed = file.with_extension(ext);
    std::fs::rename(&file, &renamed).map_err(|e| e.to_string())?;
    Ok(renamed)
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let roots = if args.is_empty() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modding/samples");
        vec![here]
    } else {
        args
    };
    println!(
        "{}: reads mod {}; code mod host API {}",
        data::mod_format::GAME,
        data::mod_format::supported(),
        code_mods::HOST_API,
    );
    let scratch = std::env::temp_dir().join(format!("kh2rw-mod-compat-{}", std::process::id()));
    let mut unexpected = 0;
    let mut checked = 0;
    for root in &roots {
        let mut found = Vec::new();
        mods_in(root, &mut found);
        if found.is_empty() {
            println!("FAIL {}: no mods there", root.display());
            unexpected += 1;
        }
        for path in found {
            let refuse = path
                .ancestors()
                .any(|a| a.file_name().is_some_and(|n| n == "refuse"));
            let shown = path
                .strip_prefix(root)
                .ok()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(&path)
                .display()
                .to_string()
                .replace('\\', "/");
            // The mod as it is, then (a folder mod of this game's own
            // format) as a .kh2mod and a .mspproj.
            let mut reads = vec![(String::new(), mods::read_path(&path))];
            let own_format = path.join(data::mod_format::MANIFEST).is_file();
            if path.is_dir() && own_format {
                for ext in [mods::EXTENSION, mods::PROJECT_EXTENSION] {
                    let read = packed(&path, &scratch.join(ext), ext).map(|f| mods::read_path(&f));
                    match read {
                        Ok(entry) => reads.push((format!(" as .{ext}"), entry)),
                        Err(why) => reads.push((
                            format!(" as .{ext}"),
                            Some(Entry::Broken {
                                id: shown.clone(),
                                why: format!("could not be packed: {why}"),
                            }),
                        )),
                    }
                }
            }
            for (how, entry) in reads {
                checked += 1;
                let Some(entry) = entry else {
                    println!("FAIL {shown}{how}: not a kind of mod");
                    unexpected += 1;
                    continue;
                };
                let (verdict, lines) = judge(&entry);
                let label = match (&verdict, refuse) {
                    (Verdict::Fail, true) => "OK (refused, as expected)",
                    (_, true) => "FAIL (loaded, but should be refused)",
                    (Verdict::Ok, false) => "OK",
                    (Verdict::Warn, false) => "WARN (loads, with notes)",
                    (Verdict::Fail, false) => "FAIL",
                };
                if label.starts_with("FAIL") {
                    unexpected += 1;
                }
                println!("{label} {shown}{how}");
                for line in lines {
                    println!("    {line}");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    println!(
        "{checked} read{} checked, {unexpected} not as expected.",
        if checked == 1 { "" } else { "s" }
    );
    if unexpected > 0 {
        std::process::exit(1);
    }
}
