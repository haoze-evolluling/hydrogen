use super::{DesktopConfig, invalid, is_artwork_id};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const SETTINGS: &str = "desktop.json";
const SETTINGS_LIMIT: u64 = 512 * 1024;
const ARTWORK_LIMIT: u64 = 12 * 1024 * 1024;
const ARTWORK_COUNT: usize = 1024;
const CONTENT_LIMIT: u64 = 128 * 1024 * 1024;
/// The stored contents and ZIP headers fit within this bound.
pub const ARCHIVE_LIMIT: u64 = CONTENT_LIMIT + 2 * 1024 * 1024;

fn copy_bounded(source: &mut impl Read, output: &mut impl Write, limit: u64) -> io::Result<u64> {
    let copied = io::copy(&mut source.take(limit + 1), output)?;
    if copied > limit {
        return Err(invalid("Backup entry exceeds size limit"));
    }
    Ok(copied)
}

fn copy_artwork(source: &mut impl Read, output: &mut impl Write, limit: u64) -> io::Result<u64> {
    let copied = copy_bounded(source, output, limit)?;
    if copied == 0 {
        return Err(invalid("Empty backup artwork"));
    }
    Ok(copied)
}

pub fn export(destination: &Path, artwork: &Path, config: &DesktopConfig) -> io::Result<()> {
    let settings = config.encode()?;
    let ids = config.artwork_ids();
    if settings.len() as u64 > SETTINGS_LIMIT || ids.len() > ARTWORK_COUNT {
        return Err(invalid("Backup settings exceed size limit"));
    }
    let mut zip = ZipWriter::new(BufWriter::new(File::create(destination)?));
    // Images are already JPEG-encoded. Store all entries without a native compression library.
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file(SETTINGS, options)?;
    zip.write_all(settings.as_bytes())?;
    let mut budget = CONTENT_LIMIT - settings.len() as u64;
    for id in ids {
        let name = format!("{id}.jpg");
        let file = File::open(artwork.join(&name))?;
        let limit = budget.min(ARTWORK_LIMIT);
        let meta = file.metadata()?;
        if !meta.is_file() || !(1..=limit).contains(&meta.len()) {
            return Err(invalid("Artwork unavailable or too large"));
        }
        zip.start_file(format!("art/{name}"), options)?;
        budget -= copy_artwork(&mut BufReader::new(file), &mut zip, limit)?;
    }
    zip.finish()?.flush()
}

/// Extract validated backup entries into the caller's private staging directory.
pub fn extract(archive: &Path, staging: &Path) -> io::Result<DesktopConfig> {
    let file = File::open(archive)?;
    if file.metadata()?.len() > ARCHIVE_LIMIT {
        return Err(invalid("Backup exceeds size limit"));
    }
    let mut zip = ZipArchive::new(BufReader::new(file))?;
    if zip.len() > ARTWORK_COUNT + 1 {
        return Err(invalid("Too many backup entries"));
    }
    zip.validate_header_consistency()?;
    let mut settings = None;
    let mut media = BTreeSet::new();
    let mut budget = CONTENT_LIMIT;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name()?;
        if name == SETTINGS && settings.is_none() {
            let mut bytes = Vec::new();
            budget -= copy_bounded(&mut entry, &mut bytes, budget.min(SETTINGS_LIMIT))?;
            let json = std::str::from_utf8(&bytes).map_err(|_| invalid("Invalid settings text"))?;
            settings = Some(DesktopConfig::decode(json)?);
            continue;
        }
        let id = name
            .strip_prefix("art/")
            .and_then(|name| name.strip_suffix(".jpg"))
            .filter(|id| is_artwork_id(id))
            .ok_or_else(|| invalid("Invalid backup entry"))?;
        if entry.is_dir() || media.len() >= ARTWORK_COUNT || !media.insert(id.to_owned()) {
            return Err(invalid("Invalid backup entry"));
        }
        let limit = budget.min(ARTWORK_LIMIT);
        let mut file = BufWriter::new(File::create_new(staging.join(format!("{id}.jpg")))?);
        let copied = copy_artwork(&mut entry, &mut file, limit)?;
        file.flush()?;
        budget -= copied;
    }
    let config = settings.ok_or_else(|| invalid("Missing desktop settings"))?;
    if media.iter().map(String::as_str).ne(config.artwork_ids()) {
        return Err(invalid("Incomplete backup"));
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};

    const ART_A: &str = "0123456789abcdef0123456789abcdef";
    const ART_B: &str = "fedcba9876543210fedcba9876543210";
    const ART_BYTES: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46];
    const OTHER_BYTES: &[u8] = &[0xff, 0xd8, 0xff, 0xe1, 0x11, 0x22];

    static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

    /// A uniquely named directory under the system temp dir, removed when the test ends.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "hydrogen-archive-{}-{label}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, AtomicOrdering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn join(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }

        /// A fresh staging directory, since extraction never overwrites existing files.
        fn staging(&self, name: &str) -> PathBuf {
            let staging = self.0.join(name);
            std::fs::create_dir_all(&staging).unwrap();
            staging
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    type Entry = (String, Vec<u8>);

    fn config_with_artwork() -> DesktopConfig {
        let mut config = DesktopConfig {
            wallpaper: ART_A.into(),
            ..Default::default()
        };
        config.covers.insert("tv.example".into(), ART_B.into());
        config
    }

    fn settings_entry(config: &DesktopConfig) -> Entry {
        (SETTINGS.to_owned(), config.encode().unwrap().into_bytes())
    }

    fn art_entry(id: &str, bytes: &[u8]) -> Entry {
        (format!("art/{id}.jpg"), bytes.to_vec())
    }

    fn entry(name: &str, bytes: &[u8]) -> Entry {
        (name.to_owned(), bytes.to_vec())
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    /// Writes a stored (uncompressed) ZIP by hand, so tests can express archives that a
    /// conforming writer refuses to produce, such as one with duplicate entry names.
    fn write_zip(destination: &Path, entries: &[Entry]) {
        let mut archive = Vec::new();
        let mut directory = Vec::new();
        for (name, bytes) in entries {
            let offset = archive.len() as u32;
            let crc = crc32(bytes);
            archive.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            archive.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0x21, 0, 0x00, 0x50]);
            archive.extend_from_slice(&crc.to_le_bytes());
            archive.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            archive.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            archive.extend_from_slice(&(name.len() as u16).to_le_bytes());
            archive.extend_from_slice(&0u16.to_le_bytes());
            archive.extend_from_slice(name.as_bytes());
            archive.extend_from_slice(bytes);

            directory.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            directory.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0x21, 0, 0x00, 0x50]);
            directory.extend_from_slice(&crc.to_le_bytes());
            directory.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            directory.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&0u32.to_le_bytes());
            directory.extend_from_slice(&offset.to_le_bytes());
            directory.extend_from_slice(name.as_bytes());
        }
        let directory_offset = archive.len() as u32;
        let directory_size = directory.len() as u32;
        archive.extend_from_slice(&directory);
        archive.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        archive.extend_from_slice(&[0, 0, 0, 0]);
        archive.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        archive.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        archive.extend_from_slice(&directory_size.to_le_bytes());
        archive.extend_from_slice(&directory_offset.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        std::fs::write(destination, archive).unwrap();
    }

    /// Exports a two-artwork configuration and returns the archive and its staging directory.
    fn exported_fixture(directory: &TempDir) -> (PathBuf, PathBuf) {
        let artwork = directory.join("desktop-art");
        std::fs::create_dir_all(&artwork).unwrap();
        std::fs::write(artwork.join(format!("{ART_A}.jpg")), ART_BYTES).unwrap();
        std::fs::write(artwork.join(format!("{ART_B}.jpg")), OTHER_BYTES).unwrap();
        let archive = directory.join("backup.zip");
        export(&archive, &artwork, &config_with_artwork()).unwrap();
        (archive, directory.staging("staging"))
    }

    fn error_message<T: std::fmt::Debug>(result: io::Result<T>) -> String {
        result.unwrap_err().to_string()
    }

    #[test]
    fn round_trips_settings_and_artwork() {
        let directory = TempDir::new("round-trip");
        let (archive, staging) = exported_fixture(&directory);
        let config = extract(&archive, &staging).unwrap();
        assert_eq!(config, config_with_artwork());
        assert_eq!(
            std::fs::read(staging.join(format!("{ART_A}.jpg"))).unwrap(),
            ART_BYTES
        );
        assert_eq!(
            std::fs::read(staging.join(format!("{ART_B}.jpg"))).unwrap(),
            OTHER_BYTES
        );
    }

    #[test]
    fn rejects_backups_without_settings_or_with_missing_artwork() {
        let directory = TempDir::new("incomplete");

        let only_art = directory.join("only-art.zip");
        write_zip(&only_art, &[art_entry(ART_A, ART_BYTES)]);
        assert_eq!(
            error_message(extract(&only_art, &directory.staging("no-settings"))),
            "Missing desktop settings"
        );

        let config = config_with_artwork();
        let missing_art = directory.join("missing-art.zip");
        let entries = [settings_entry(&config), art_entry(ART_A, ART_BYTES)];
        write_zip(&missing_art, &entries);
        let staging = directory.staging("missing-art");
        assert_eq!(
            error_message(extract(&missing_art, &staging)),
            "Incomplete backup"
        );
        assert!(!staging.join(format!("{ART_B}.jpg")).exists());
    }

    #[test]
    fn rejects_malformed_entries() {
        let directory = TempDir::new("entries");
        let config = config_with_artwork();

        let cases: [(&str, Vec<Entry>); 3] = [
            (
                "unknown-entry.zip",
                vec![
                    settings_entry(&config),
                    entry("notes.txt", ART_BYTES),
                    entry("art/../escape.jpg", ART_BYTES),
                ],
            ),
            (
                "malformed-art-name.zip",
                vec![
                    settings_entry(&config),
                    entry("art/NOT-AN-ID.jpg", ART_BYTES),
                    entry("art/0123456789abcdef0123456789abcde.jpg", ART_BYTES),
                ],
            ),
            (
                "empty-art.zip",
                vec![settings_entry(&config), art_entry(ART_A, b"")],
            ),
        ];
        for (index, (name, entries)) in cases.iter().enumerate() {
            let archive = directory.join(name);
            write_zip(&archive, entries);
            let staging = directory.staging(&format!("staging-{index}"));
            let expected = if *name == "empty-art.zip" {
                "Empty backup artwork"
            } else {
                "Invalid backup entry"
            };
            assert_eq!(
                error_message(extract(&archive, &staging)),
                expected,
                "{name} should be rejected"
            );
        }
    }

    #[test]
    fn rejects_duplicate_entries() {
        let directory = TempDir::new("duplicates");
        let config = config_with_artwork();

        let cases: [(&str, Vec<Entry>); 2] = [
            (
                "duplicate-art.zip",
                vec![
                    settings_entry(&config),
                    art_entry(ART_A, ART_BYTES),
                    art_entry(ART_A, ART_BYTES),
                ],
            ),
            (
                "duplicate-settings.zip",
                vec![
                    settings_entry(&config),
                    settings_entry(&config),
                    art_entry(ART_B, OTHER_BYTES),
                ],
            ),
        ];
        for (index, (name, entries)) in cases.iter().enumerate() {
            let archive = directory.join(name);
            write_zip(&archive, entries);
            let staging = directory.staging(&format!("staging-{index}"));
            assert!(
                extract(&archive, &staging).is_err(),
                "{name} should be rejected"
            );
        }
    }

    #[test]
    fn rejects_invalid_settings_text() {
        let directory = TempDir::new("settings");

        for (index, (name, settings)) in [
            ("bad-json.zip", "{not json"),
            ("bad-version.zip", r#"{"version":99}"#),
            (
                "bad-wallpaper.zip",
                r#"{"version":1,"wallpaper":"../x.jpg"}"#,
            ),
        ]
        .iter()
        .enumerate()
        {
            let archive = directory.join(name);
            write_zip(&archive, &[entry(SETTINGS, settings.as_bytes())]);
            let staging = directory.staging(&format!("staging-{index}"));
            assert!(extract(&archive, &staging).is_err(), "{name} should fail");
        }
    }

    #[test]
    fn rejects_settings_artwork_and_entry_count_past_their_limits() {
        let directory = TempDir::new("limits");
        let config = config_with_artwork();

        let huge_settings = vec![b'x'; SETTINGS_LIMIT as usize + 1];
        let archive = directory.join("huge-settings.zip");
        write_zip(&archive, &[entry(SETTINGS, &huge_settings)]);
        let staging = directory.staging("staging-settings");
        assert_eq!(
            error_message(extract(&archive, &staging)),
            "Backup entry exceeds size limit"
        );

        let huge_art = vec![0u8; ARTWORK_LIMIT as usize + 1];
        let archive = directory.join("huge-art.zip");
        let entries = [settings_entry(&config), art_entry(ART_A, &huge_art)];
        write_zip(&archive, &entries);
        let staging = directory.staging("staging-art");
        assert_eq!(
            error_message(extract(&archive, &staging)),
            "Backup entry exceeds size limit"
        );

        let mut entries = vec![settings_entry(&config)];
        entries.extend((0..=ARTWORK_COUNT).map(|i| entry(&format!("art/{i:032x}.jpg"), ART_BYTES)));
        let archive = directory.join("too-many.zip");
        write_zip(&archive, &entries);
        let staging = directory.staging("staging-count");
        assert_eq!(
            error_message(extract(&archive, &staging)),
            "Too many backup entries"
        );
    }

    #[test]
    fn rejects_archives_past_the_size_limit() {
        let directory = TempDir::new("archive-size");
        let staging = directory.staging("staging");
        let archive = directory.join("oversized.zip");
        let file = File::create(&archive).unwrap();
        file.set_len(ARCHIVE_LIMIT + 1).unwrap();
        drop(file);
        assert_eq!(
            error_message(extract(&archive, &staging)),
            "Backup exceeds size limit"
        );
    }

    #[test]
    fn export_rejects_missing_empty_and_oversized_artwork() {
        let directory = TempDir::new("export-art");
        let artwork = directory.join("desktop-art");
        std::fs::create_dir_all(&artwork).unwrap();
        let archive = directory.join("backup.zip");
        let config = config_with_artwork();
        let path_a = artwork.join(format!("{ART_A}.jpg"));
        let path_b = artwork.join(format!("{ART_B}.jpg"));

        assert!(export(&archive, &artwork, &config).is_err());

        std::fs::write(&path_a, b"").unwrap();
        std::fs::write(&path_b, OTHER_BYTES).unwrap();
        assert_eq!(
            error_message(export(&archive, &artwork, &config)),
            "Artwork unavailable or too large"
        );

        std::fs::write(&path_a, vec![0u8; ARTWORK_LIMIT as usize + 1]).unwrap();
        assert_eq!(
            error_message(export(&archive, &artwork, &config)),
            "Artwork unavailable or too large"
        );

        std::fs::write(&path_a, b"small").unwrap();
        std::fs::write(&path_b, vec![0u8; ARTWORK_LIMIT as usize + 1]).unwrap();
        assert_eq!(
            error_message(export(&archive, &artwork, &config)),
            "Artwork unavailable or too large"
        );
    }

    #[test]
    fn export_rejects_settings_past_the_size_limit() {
        let directory = TempDir::new("export-settings");
        let artwork = directory.join("desktop-art");
        std::fs::create_dir_all(&artwork).unwrap();
        let mut config = DesktopConfig::default();
        let package = format!("tv.{}", "a".repeat(200));
        for i in 0..4000 {
            config.hidden.insert(format!("{package}{i}"));
        }
        assert!(config.encode().unwrap().len() as u64 > SETTINGS_LIMIT);
        let archive = directory.join("backup.zip");
        assert_eq!(
            error_message(export(&archive, &artwork, &config)),
            "Backup settings exceed size limit"
        );
    }
}
