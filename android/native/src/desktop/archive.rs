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
            .ok_or_else(|| invalid("Invalid backup entry"))?
            .to_owned();
        if entry.is_dir() || media.len() >= ARTWORK_COUNT || !media.insert(id.clone()) {
            return Err(invalid("Invalid backup entry"));
        }
        let limit = budget.min(ARTWORK_LIMIT);
        let mut file = BufWriter::new(File::create_new(staging.join(format!("{id}.jpg")))?);
        let copied = copy_artwork(&mut entry, &mut file, limit)?;
        file.flush()?;
        budget -= copied;
    }
    let config = settings.ok_or_else(|| invalid("Missing desktop settings"))?;
    if media.iter().map(String::as_str).collect::<BTreeSet<_>>() != config.artwork_ids() {
        return Err(invalid("Incomplete backup"));
    }
    Ok(config)
}
