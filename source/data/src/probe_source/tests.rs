use super::*;

#[test]
fn a_recording_reader_records_chunks_once_and_the_next_one_checks_them() {
    let dir = std::env::temp_dir().join(format!("kh2-record-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pkg");
    let len = validation::CHUNK_SIZE * 2 + 17;
    let bytes: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
    fs::write(&path, &bytes).unwrap();
    let none = vec![String::new(); 3];
    let mut r = SourceReader::recording(File::open(&path).unwrap(), len, &none).unwrap();
    // 20 bytes of chunk 1 and 10 of chunk 2 (17 long).
    let mut got = vec![0; 30];
    r.seek(SeekFrom::Start(validation::CHUNK_SIZE * 2 - 20))
        .unwrap();
    r.read_exact(&mut got).unwrap();
    assert_eq!(
        got,
        bytes[(validation::CHUNK_SIZE * 2 - 20) as usize..][..30]
    );
    let (record, recorded) = r.chunk_record();
    assert!(recorded);
    assert_eq!(record[0], "");
    assert_eq!(record[1].len(), 64);
    assert_eq!(record[2].len(), 64);
    // The next session checks what was recorded; an unrecorded chunk
    // is recorded then, a changed one fails.
    let mut r = SourceReader::recording(File::open(&path).unwrap(), len, &record).unwrap();
    r.seek(SeekFrom::Start(validation::CHUNK_SIZE * 2)).unwrap();
    r.read_exact(&mut got[..17]).unwrap();
    assert!(!r.chunk_record().1);
    let mut changed = bytes.clone();
    changed[(validation::CHUNK_SIZE * 2 + 3) as usize] ^= 1;
    fs::write(&path, &changed).unwrap();
    let mut r = SourceReader::recording(File::open(&path).unwrap(), len, &record).unwrap();
    r.seek(SeekFrom::Start(validation::CHUNK_SIZE * 2)).unwrap();
    assert!(r.read_exact(&mut got[..17]).is_err());
    // A strict reader never records.
    let mut r = SourceReader::new(File::open(&path).unwrap(), len, &[]).unwrap();
    r.read_exact(&mut got[..4]).unwrap();
    assert!(SourceReader::new(File::open(&path).unwrap(), len, &none).is_err());
    fs::remove_dir_all(&dir).unwrap();
}
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    base: PathBuf,
    root: PathBuf,
    manifest: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        Self::with_stamp(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        )
    }

    fn with_stamp(stamp: u128) -> Self {
        let base = std::env::temp_dir().join(format!(
            "kh2-probe-{}-{}-{}",
            std::process::id(),
            stamp,
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed),
        ));
        let root = base.join("source");
        fs::create_dir_all(root.join("Image/dt")).unwrap();
        for (relative, _) in validation::required_files() {
            let data = if relative.ends_with(".hed") {
                let mut record = vec![0; 24];
                record.extend(16i32.to_le_bytes());
                record.extend(0i32.to_le_bytes());
                record
            } else {
                vec![0; 16]
            };
            fs::write(root.join(relative), data).unwrap();
        }
        let manifest = base.join("manifest.json");
        fs::write(
            &manifest,
            serde_json::to_vec(&validation::scan(&root).unwrap()).unwrap(),
        )
        .unwrap();
        Self {
            base,
            root,
            manifest,
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.base).unwrap();
    }
}

#[test]
fn fixtures_remain_isolated_when_clock_values_repeat() {
    let first = Fixture::with_stamp(42);
    let second = Fixture::with_stamp(42);
    assert_ne!(first.base, second.base);
    drop(first);
    ProbeSource::bind(&second.root, &second.manifest)
        .unwrap()
        .verify_full_source()
        .unwrap();
}

#[test]
fn binding_rejects_changed_indexes_packages_and_unlisted_inputs() {
    let fixture = Fixture::new();
    let source = ProbeSource::bind(&fixture.root, &fixture.manifest).unwrap();
    let checked = source.open_index("Image/dt/kh2_first.hed").unwrap();
    assert_eq!(checked.inventory.record_count, 1);
    checked.verify_unchanged().unwrap();
    assert!(source.open_index("../outside.hed").is_err());
    fs::write(fixture.root.join("Image/dt/kh2_first.pkg"), [0; 17]).unwrap();
    assert!(checked.verify_unchanged().is_err());
    assert!(source.open_index("Image/dt/kh2_first.hed").is_err());
    let hed = fixture.root.join("Image/dt/kh2_second.hed");
    let mut bytes = fs::read(&hed).unwrap();
    bytes[0] = 1;
    fs::write(hed, bytes).unwrap();
    assert!(source.open_index("Image/dt/kh2_second.hed").is_err());
    File::create(fixture.root.join("Image/dt/kh2_third.hed"))
        .unwrap()
        .set_len(MAX_INDEX_BYTES as u64 + 1)
        .unwrap();
    assert!(
        source
            .open_index("Image/dt/kh2_third.hed")
            .err()
            .unwrap()
            .to_string()
            .contains("before hashing")
    );
}

#[test]
fn binding_rejects_incomplete_recomputed_manifest_and_wrong_root() {
    let fixture = Fixture::new();
    assert!(ProbeSource::bind(&fixture.base, &fixture.manifest).is_err());
    let mut manifest: SourceManifest =
        serde_json::from_slice(&fs::read(&fixture.manifest).unwrap()).unwrap();
    manifest.files.pop();
    manifest.content_identity = validation::content_identity(&manifest.files);
    fs::write(&fixture.manifest, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(ProbeSource::bind(&fixture.root, &fixture.manifest).is_err());
}

#[test]
fn sessions_verify_each_package_byte_read_against_its_chunk() {
    let fixture = Fixture::new();
    let source = ProbeSource::bind_session(&fixture.root, &fixture.manifest).unwrap();
    // Nothing opens before the session check.
    assert!(source.open_index("Image/dt/kh2_first.hed").is_err());
    source.verify_session().unwrap();
    let mut checked = source.open_index("Image/dt/kh2_first.hed").unwrap();
    let mut bytes = Vec::new();
    checked.reader.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, vec![0; 16]);
    // Same size and time, different bytes: the read fails.
    let pkg = fixture.root.join("Image/dt/kh2_first.pkg");
    let time = fs::metadata(&pkg).unwrap().modified().unwrap();
    fs::write(&pkg, [7; 16]).unwrap();
    File::options()
        .write(true)
        .open(&pkg)
        .unwrap()
        .set_modified(time)
        .unwrap();
    let mut checked = source.open_index("Image/dt/kh2_first.hed").unwrap();
    checked.reader.seek(SeekFrom::Start(4)).unwrap();
    let mut one = [0; 1];
    assert!(checked.reader.read(&mut one).is_err());
    // A changed executable fails a fresh session.
    let source = ProbeSource::bind_session(&fixture.root, &fixture.manifest).unwrap();
    fs::write(fixture.root.join(validation::KH2_EXECUTABLE), [1; 16]).unwrap();
    assert!(source.verify_session().is_err());
}

#[test]
fn full_validation_checks_the_executable_as_bytes_without_loading_it() {
    let fixture = Fixture::new();
    let source = ProbeSource::bind(&fixture.root, &fixture.manifest).unwrap();
    source.verify_full_source().unwrap();
    fs::write(fixture.root.join(validation::KH2_EXECUTABLE), [1; 16]).unwrap();
    assert!(source.verify_full_source().is_err());
}

#[test]
fn model_inspection_rejects_stale_unselected_executable_before_decoding() {
    let fixture = Fixture::new();
    let mut plain_empty_header = [0u8; 16];
    plain_empty_header[8..12].copy_from_slice(&(-2i32).to_le_bytes());
    fs::write(
        fixture.root.join("Image/dt/kh2_first.pkg"),
        plain_empty_header,
    )
    .unwrap();
    fs::write(
        &fixture.manifest,
        serde_json::to_vec(&validation::scan(&fixture.root).unwrap()).unwrap(),
    )
    .unwrap();
    let source = ProbeSource::bind(&fixture.root, &fixture.manifest).unwrap();
    let path = fixture.base.join("selection.json");
    let mut selection = serde_json::json!({"schema_version":1,
            "source_content_identity":source.content_identity(),"inspect_model_geometry":true,
            "model_pose_profiles":["openkh_legacy_bind_fma_v1"],
            "selections":[{"index":"Image/dt/kh2_first.hed","ordinal":0,"name_hash":vec![0u8;16]}]});
    fs::write(&path, serde_json::to_vec(&selection).unwrap()).unwrap();
    let decoding_error = crate::model_inspection::read_selected_models(&source, &path)
        .err()
        .unwrap()
        .to_string();
    assert!(decoding_error.contains("invalid BAR"), "{decoding_error}");
    fs::write(fixture.root.join(validation::KH2_EXECUTABLE), [1; 16]).unwrap();
    assert!(
        crate::model_inspection::read_selected_models(&source, &path)
            .err()
            .unwrap()
            .to_string()
            .contains("full scan rejected")
    );
    selection["model_pose_profiles"] = serde_json::json!([]);
    fs::write(&path, serde_json::to_vec(&selection).unwrap()).unwrap();
    assert!(
        crate::model_inspection::read_selected_models(&source, &path)
            .err()
            .unwrap()
            .to_string()
            .contains("explicit profiles invalid")
    );
}

/// Writes `bytes` to `path` and gives it back its old modification time.
fn write_keeping_time(path: &Path, bytes: &[u8]) {
    let time = fs::metadata(path).unwrap().modified().unwrap();
    fs::write(path, bytes).unwrap();
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

#[test]
fn an_index_opened_again_reuses_its_records_only_while_its_bytes_match() {
    let fixture = Fixture::new();
    let source = ProbeSource::bind_session(&fixture.root, &fixture.manifest).unwrap();
    source.verify_session().unwrap();
    let first = source.open_index("Image/dt/kh2_first.hed").unwrap();
    let again = source.open_index("Image/dt/kh2_first.hed").unwrap();
    assert!(Arc::ptr_eq(&first.inventory, &again.inventory));
    // Same size and time, different bytes: the open fails, as it did
    // when every open hashed the index.
    let hed = fixture.root.join("Image/dt/kh2_first.hed");
    let original = fs::read(&hed).unwrap();
    let mut changed = original.clone();
    changed[0] ^= 1;
    write_keeping_time(&hed, &changed);
    assert!(source.open_index("Image/dt/kh2_first.hed").is_err());
    // The original bytes open again, with the same records.
    write_keeping_time(&hed, &original);
    let back = source.open_index("Image/dt/kh2_first.hed").unwrap();
    assert!(Arc::ptr_eq(&first.inventory, &back.inventory));
    assert_eq!(back.inventory.record_count, 1);
}

#[test]
fn readers_share_a_checked_chunk_and_still_check_what_they_read() {
    let dir = std::env::temp_dir().join(format!("kh2-shared-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pkg");
    // Bytes no other test writes, so the digest is this test's own.
    let len = validation::CHUNK_SIZE + 5;
    let bytes: Vec<u8> = (0..len).map(|i| (i * 13 % 241) as u8 ^ 0x5a).collect();
    fs::write(&path, &bytes).unwrap();
    let digests: Vec<String> = bytes
        .chunks(validation::CHUNK_SIZE as usize)
        .map(|c| format!("{:x}", Sha256::digest(c)))
        .collect();
    let mut a = SourceReader::new(File::open(&path).unwrap(), len, &digests).unwrap();
    let mut got = vec![0; 8];
    a.read_exact(&mut got).unwrap();
    let mut b = SourceReader::new(File::open(&path).unwrap(), len, &digests).unwrap();
    b.read_exact(&mut got).unwrap();
    assert_eq!(got, bytes[..8]);
    // The second reader read its chunk and found it equal to the one
    // the first had hashed: both hold the same bytes.
    assert!(Arc::ptr_eq(&a.cache[0].1, &b.cache[0].1));
    // A changed file (same size and time) fails a new reader.
    let mut changed = bytes.clone();
    changed[100] ^= 1;
    write_keeping_time(&path, &changed);
    let mut c = SourceReader::new(File::open(&path).unwrap(), len, &digests).unwrap();
    assert!(c.read_exact(&mut got).is_err());
    fs::remove_dir_all(&dir).unwrap();
}
