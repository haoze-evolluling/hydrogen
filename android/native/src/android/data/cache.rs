use super::{
    Result,
    canvas::{Canvas, Tile},
    string, text_method,
};
use crate::android::theme::effects::artwork::CACHE_REVISION;
use jni::JNIEnv;
use jni::objects::{GlobalRef, JObject, JString, JValue};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::thread;
use std::time::SystemTime;

// The cache is the only source of tile artwork once the catalogue is loaded,
// so it has to hold a typical living-room install without churning.
const MAX_DISK_ENTRIES: usize = 512;
const MAX_DISK_BYTES: u64 = 64 * 1024 * 1024;
const MAX_FOREGROUND_BYTES: usize = 8 * 1024 * 1024;
const MEMORY_ENTRIES: usize = 64;

struct Lru<K, V>(VecDeque<(K, V)>);

impl<K: Eq, V: Clone> Lru<K, V> {
    const fn new() -> Self {
        Self(VecDeque::new())
    }

    fn get(&mut self, key: &K) -> Option<V> {
        self.search(|entry| entry == key)
    }

    fn search(&mut self, matches: impl Fn(&K) -> bool) -> Option<V> {
        let index = self.0.iter().position(|(entry, _)| matches(entry))?;
        let (key, value) = self.0.remove(index)?;
        self.0.push_front((key, value.clone()));
        Some(value)
    }

    fn put(&mut self, key: K, value: V, capacity: usize) {
        self.0.retain(|(entry, _)| *entry != key);
        self.0.push_front((key, value));
        self.0.truncate(capacity);
    }
}

static MEMORY: Mutex<Lru<PathBuf, Arc<Tile>>> = Mutex::new(Lru::new());
static ASSETS: Mutex<Lru<String, GlobalRef>> = Mutex::new(Lru::new());

pub fn path(dir: &Path, package: &str, revision: &str, width: i32, resources: &str) -> PathBuf {
    let digest = Sha256::digest(
        format!("{CACHE_REVISION}#{package}#{revision}#{width}#{resources}").as_bytes(),
    );
    dir.join(format!("{digest:x}.tile"))
}

fn word(file: &mut impl Read) -> std::io::Result<[u8; 4]> {
    let mut buf = [0; 4];
    file.read_exact(&mut buf)?;
    Ok(buf)
}

fn read_bitmap<'local>(
    canvas: &mut Canvas<'_, 'local>,
    reader: &mut impl Read,
    len: usize,
) -> Result<Option<JObject<'local>>> {
    let mut bytes = vec![0; len];
    reader.read_exact(&mut bytes)?;
    let bitmap = canvas.decode(&bytes)?;
    Ok((!bitmap.is_null()).then_some(bitmap))
}

/// Parsed header of a cached `.tile` file: foreground length, placement and
/// the fixed header size. `None` means the file cannot hold a valid tile.
fn header(reader: &mut impl Read, len: u64) -> Result<Option<(usize, [f32; 4], usize)>> {
    if !(5..=MAX_DISK_BYTES).contains(&len) {
        return Ok(None);
    }
    let foreground_len = u32::from_be_bytes(word(reader)?) as usize;
    let header = if foreground_len > 0 { 20 } else { 4 };
    if foreground_len > MAX_FOREGROUND_BYTES || len as usize <= header + foreground_len {
        return Ok(None);
    }
    let mut placement = [0.0; 4];
    if foreground_len > 0 {
        for value in &mut placement {
            *value = f32::from_be_bytes(word(reader)?);
        }
        let [l, t, r, b] = placement;
        if !(l >= 0.0 && t >= 0.0 && r <= 1.0 && b <= 1.0 && r > l && b > t) {
            return Ok(None);
        }
    }
    Ok(Some((foreground_len, placement, header)))
}

/// True when a complete tile file is already on disk, without decoding it.
pub fn is_cached(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let Ok(len) = file.metadata().map(|meta| meta.len()) else {
        return false;
    };
    let mut reader = BufReader::new(file);
    matches!(header(&mut reader, len), Ok(Some(_)))
}

fn read(canvas: &mut Canvas<'_, '_>, path: &Path) -> Result<Option<Tile>> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    if !(5..=MAX_DISK_BYTES).contains(&len) {
        return Ok(None);
    }
    let mut reader = BufReader::new(file);
    let Some((foreground_len, placement, header)) = header(&mut reader, len)? else {
        return Ok(None);
    };
    let fore = if foreground_len > 0 {
        let Some(fore) = read_bitmap(canvas, &mut reader, foreground_len)? else {
            return Ok(None);
        };
        fore
    } else {
        JObject::null()
    };
    let background_len = len as usize - header - foreground_len;
    let Some(back) = read_bitmap(canvas, &mut reader, background_len)? else {
        return Ok(None);
    };
    let _ = reader.get_ref().set_modified(SystemTime::now());
    Ok(Some(canvas.tile(&back, &fore, placement)?))
}

pub fn lookup(canvas: &mut Canvas<'_, '_>, path: &Path) -> Option<Arc<Tile>> {
    if let Some(art) = MEMORY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .search(|entry| entry == path)
    {
        return Some(art);
    }
    match read(canvas, path) {
        Ok(Some(tile)) => {
            let tile = Arc::new(tile);
            remember(path.to_path_buf(), tile.clone());
            Some(tile)
        }
        Ok(None) => None,
        Err(_) => {
            canvas.clear_exception();
            None
        }
    }
}

/// Decode a cached tile outside the repository loader (the render thread
/// uploads visible tiles on demand). The returned bitmaps stay referenced by
/// the shared memory LRU until it evicts them.
pub fn load(env: &mut JNIEnv<'_>, path: &Path) -> Option<Arc<Tile>> {
    let class = match Canvas::binding(env) {
        Ok(class) => class,
        Err(_) => {
            let _ = env.exception_clear();
            return None;
        }
    };
    let result = env.with_local_frame(16, |env| {
        Ok::<_, jni::errors::Error>(lookup(&mut Canvas::new(env, &class), path))
    });
    match result {
        Ok(tile) => tile,
        Err(_) => {
            let _ = env.exception_clear();
            None
        }
    }
}

fn remember(path: PathBuf, tile: Arc<Tile>) {
    MEMORY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .put(path, tile, MEMORY_ENTRIES);
}

fn write(canvas: &mut Canvas<'_, '_>, path: &Path, tile: &Tile) -> Result<()> {
    let foreground = match &tile.fore {
        Some(fore) => {
            let encoded = canvas.encode(fore.as_obj())?;
            if encoded.is_empty() || encoded.len() > MAX_FOREGROUND_BYTES {
                return Ok(());
            }
            encoded
        }
        None => Vec::new(),
    };
    let background = canvas.encode(tile.back.as_obj())?;
    if background.is_empty() {
        return Ok(());
    }

    let temporary = path.with_extension("tmp");
    let result = (|| -> std::io::Result<()> {
        let mut file = BufWriter::new(File::create(&temporary)?);
        file.write_all(&(foreground.len() as u32).to_be_bytes())?;
        if !foreground.is_empty() {
            for value in tile.placement {
                file.write_all(&value.to_be_bytes())?;
            }
            file.write_all(&foreground)?;
        }
        file.write_all(&background)?;
        file.flush()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    Ok(result?)
}

fn prune(directory: &Path) -> std::io::Result<()> {
    let mut files = Vec::new();
    let mut bytes = 0;
    for entry in fs::read_dir(directory)?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "tile") {
            let _ = fs::remove_file(&path);
        } else if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            bytes += meta.len();
            files.push((
                meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                meta.len(),
                path,
            ));
        }
    }
    if files.len() <= MAX_DISK_ENTRIES && bytes <= MAX_DISK_BYTES {
        return Ok(());
    }
    files.sort_by_key(|entry| entry.0);
    let mut count = files.len();
    for (_, size, file) in files {
        if count <= MAX_DISK_ENTRIES && bytes <= MAX_DISK_BYTES {
            break;
        }
        if fs::remove_file(file).is_ok() {
            bytes -= size;
            count -= 1;
        }
    }
    Ok(())
}

type Writes = Vec<(PathBuf, Arc<Tile>)>;
type Batch = (PathBuf, Writes, mpsc::Sender<()>);

/// Write the freshly generated tiles and wait for the batch to finish: the
/// caller only returns cache paths, so they have to be readable right after.
pub fn persist(env: &mut JNIEnv<'_>, directory: PathBuf, writes: Writes) -> Result<()> {
    static WRITER: OnceLock<Option<mpsc::Sender<Batch>>> = OnceLock::new();
    if writes.is_empty() {
        return Ok(());
    }
    let vm = env.get_java_vm()?;
    let graphics = Canvas::binding(env)?;
    let sender = WRITER.get_or_init(|| {
        let (sender, jobs) = mpsc::channel::<Batch>();
        let graphics = graphics.clone();
        thread::Builder::new()
            .name("hydrogen-tile-cache".into())
            .spawn(move || {
                let Ok(mut attached) = vm.attach_current_thread() else {
                    return;
                };
                for (dir, writes, done) in jobs {
                    do_persist(&mut attached, &graphics, &dir, writes);
                    let _ = done.send(());
                }
            })
            .ok()
            .map(|_| sender)
    });
    let Some(sender) = sender else {
        do_persist(env, &graphics, &directory, writes);
        return Ok(());
    };
    let (done, finished) = mpsc::channel();
    if sender.send((directory, writes, done)).is_err() {
        return Ok(());
    }
    let _ = finished.recv();
    Ok(())
}

fn do_persist(env: &mut JNIEnv<'_>, graphics: &GlobalRef, directory: &Path, writes: Writes) {
    if fs::create_dir_all(directory).is_err() {
        return;
    }
    for (path, tile) in writes {
        let result = env.with_local_frame(32, |env| {
            write(&mut Canvas::new(env, graphics), &path, &tile)
        });
        if result.is_err() {
            let _ = env.exception_clear();
        }
    }
    let _ = prune(directory);
}

pub fn asset<'local>(
    env: &mut JNIEnv<'local>,
    android: &JObject<'_>,
    name: &JString<'_>,
) -> Result<JObject<'local>> {
    let path = format!("art/{}", string(env, name)?);
    let key = format!("{}/{}", text_method(env, android, "getPackageName")?, path);
    let mut cache = ASSETS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(bitmap) = cache.get(&key) {
        return Ok(env.new_local_ref(bitmap.as_obj())?);
    }
    let path = env.new_string(path)?;
    let bitmap = env
        .call_method(
            android,
            "decodeAsset",
            "(Ljava/lang/String;)Landroid/graphics/Bitmap;",
            &[JValue::Object(&path)],
        )?
        .l()?;
    if !bitmap.is_null() {
        cache.put(key, env.new_global_ref(&bitmap)?, 10);
    }
    Ok(bitmap)
}
