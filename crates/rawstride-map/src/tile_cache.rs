use crate::{TileId, TileSource};
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DAY: u64 = 86_400;

/// Response headers used for freshness and conditional requests.
#[derive(Debug, Default)]
pub struct CacheHeaders {
    pub cache_control: Option<String>,
    pub expires: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// The first Unix second at which the stored answer is stale.
pub fn fresh_until(headers: &CacheHeaders, now: u64) -> u64 {
    let mut max_age = None;
    for directive in headers
        .cache_control
        .as_deref()
        .unwrap_or_default()
        .split(',')
    {
        let directive = directive.trim();
        if directive.eq_ignore_ascii_case("no-cache") || directive.eq_ignore_ascii_case("no-store")
        {
            return now;
        }
        if let Some((name, value)) = directive.split_once('=')
            && name.eq_ignore_ascii_case("max-age")
        {
            max_age = max_age.or_else(|| decimal(value.as_bytes()));
        }
    }
    max_age
        .map(|age| now.saturating_add(age))
        .or_else(|| expires_at(headers.expires.as_deref()?))
        .unwrap_or_else(|| now.saturating_add(7 * DAY))
        .max(now)
}

fn decimal(bytes: &[u8]) -> Option<u64> {
    if bytes.iter().all(u8::is_ascii_digit) {
        str::from_utf8(bytes).ok()?.parse().ok()
    } else {
        None
    }
}

fn expires_at(date: &str) -> Option<u64> {
    let [
        weekday @ ..,
        b',',
        b' ',
        d1,
        d2,
        b' ',
        m1,
        m2,
        m3,
        b' ',
        y1,
        y2,
        y3,
        y4,
        b' ',
        h1,
        h2,
        b':',
        n1,
        n2,
        b':',
        s1,
        s2,
        b' ',
        b'G',
        b'M',
        b'T',
    ] = date.as_bytes()
    else {
        return None;
    };
    if !matches!(
        weekday,
        b"Mon" | b"Tue" | b"Wed" | b"Thu" | b"Fri" | b"Sat" | b"Sun"
    ) {
        return None;
    }
    let year = decimal(&[*y1, *y2, *y3, *y4])?;
    if year == 0 {
        return None;
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let months = [
        (*b"Jan", 31),
        (*b"Feb", 28 + u64::from(leap)),
        (*b"Mar", 31),
        (*b"Apr", 30),
        (*b"May", 31),
        (*b"Jun", 30),
        (*b"Jul", 31),
        (*b"Aug", 31),
        (*b"Sep", 30),
        (*b"Oct", 31),
        (*b"Nov", 30),
        (*b"Dec", 31),
    ];
    let mut days = 0;
    let mut month_length = None;
    for (name, length) in months {
        if name == [*m1, *m2, *m3] {
            month_length = Some(length);
            break;
        }
        days += length;
    }
    let day = decimal(&[*d1, *d2])?;
    let hour = decimal(&[*h1, *h2])?;
    let minute = decimal(&[*n1, *n2])?;
    let second = decimal(&[*s1, *s2])?;
    if !(1..=month_length?).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let before_year = year - 1;
    let days =
        before_year * 365 + before_year / 4 - before_year / 100 + before_year / 400 + days + day
            - 1;
    // There are 719,162 days before 1 January 1970 in the Gregorian calendar.
    Some((days * DAY + hour * 3600 + minute * 60 + second).saturating_sub(719_162 * DAY))
}

/// Tile bytes and the validators saved with them.
#[derive(Debug)]
pub struct KeptTile {
    pub bytes: Vec<u8>,
    pub fresh: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// A disk cache for one tile source.
#[derive(Debug)]
pub struct TileCache {
    folder: PathBuf,
    limit_bytes: u64,
    entries: BTreeMap<TileId, Entry>,
    total_bytes: u128,
}

#[derive(Debug)]
struct Entry {
    size: u64,
    used: Duration,
    got: bool,
}

#[derive(Default)]
struct TileMetadata {
    fresh_until: u64,
    etag: Option<String>,
    last_modified: Option<String>,
}

impl TileMetadata {
    fn read(path: &Path) -> io::Result<Self> {
        let contents = fs::read_to_string(path)?;
        let mut metadata = Self::default();
        let mut fresh_until = None;
        for line in contents.lines() {
            match line.split_once(" = ") {
                Some(("fresh_until", value)) => {
                    fresh_until = fresh_until.or_else(|| decimal(value.as_bytes()));
                }
                Some(("etag", value)) => metadata.etag = Some(value.into()),
                Some(("last_modified", value)) => metadata.last_modified = Some(value.into()),
                _ => {}
            }
        }
        metadata.fresh_until = fresh_until.ok_or(io::ErrorKind::InvalidData)?;
        Ok(metadata)
    }

    fn update(&mut self, headers: &CacheHeaders, now: u64) {
        self.fresh_until = fresh_until(headers, now);
        if let Some(etag) = &headers.etag {
            self.etag = Some(etag.clone());
        }
        if let Some(last_modified) = &headers.last_modified {
            self.last_modified = Some(last_modified.clone());
        }
    }

    fn write(&self, paths: &TilePaths, now: u64) -> io::Result<()> {
        let mut file = File::create(&paths.txt_tmp)?;
        writeln!(file, "fresh_until = {}", self.fresh_until)?;
        if let Some(etag) = &self.etag {
            writeln!(file, "etag = {etag}")?;
        }
        if let Some(last_modified) = &self.last_modified {
            writeln!(file, "last_modified = {last_modified}")?;
        }
        set_used(&file, now)?;
        drop(file);
        fs::rename(&paths.txt_tmp, &paths.txt)
    }
}

struct TilePaths {
    folder: PathBuf,
    png: PathBuf,
    txt: PathBuf,
    png_tmp: PathBuf,
    txt_tmp: PathBuf,
}

impl TilePaths {
    fn new(root: &Path, TileId { z, x, y }: TileId) -> Self {
        let folder = root.join(z.to_string()).join(x.to_string());
        let pid = std::process::id();
        Self {
            png: folder.join(format!("{y}.png")),
            txt: folder.join(format!("{y}.txt")),
            png_tmp: folder.join(format!("{y}.png.{pid}.tmp")),
            txt_tmp: folder.join(format!("{y}.txt.{pid}.tmp")),
            folder,
        }
    }

    fn remove(&self) -> io::Result<()> {
        let png = remove_file(&self.png);
        let txt = remove_file(&self.txt);
        png.and(txt)
    }
}

impl TileCache {
    pub fn open(folder: &Path, source: &TileSource, limit_bytes: u64) -> io::Result<Self> {
        let folder = folder.join(source.cache_key());
        fs::create_dir_all(&folder)?;
        let mut cache = Self {
            folder,
            limit_bytes,
            entries: BTreeMap::new(),
            total_bytes: 0,
        };
        let mut orphans = Vec::new();
        let mut stale_temps = Vec::new();
        let now = SystemTime::now();
        for (z, folder) in numbered_folders(&cache.folder, now, &mut stale_temps)? {
            for (x, folder) in numbered_folders(&folder, now, &mut stale_temps)? {
                let Some(files) = read_dir(&folder)? else {
                    continue;
                };
                let mut pngs = BTreeMap::new();
                let mut texts = BTreeMap::new();
                for file in files {
                    let file = file?;
                    if !file.file_type()?.is_file() {
                        continue;
                    }
                    let path = file.path();
                    let extension = path.extension().and_then(|ext| ext.to_str());
                    if extension == Some("tmp") {
                        remember_stale_temp(&file, now, &mut stale_temps)?;
                        continue;
                    }
                    let Some(y) = path.file_stem().and_then(numbered_name) else {
                        continue;
                    };
                    let Some(metadata) = missing_ok(file.metadata())? else {
                        continue;
                    };
                    match extension {
                        Some("png") => {
                            pngs.insert(y, metadata.len());
                        }
                        Some("txt") => {
                            texts.insert(y, used_time(&metadata)?);
                        }
                        _ => {}
                    }
                }
                for (y, size) in pngs {
                    let tile = TileId { z, x, y };
                    if let Some(used) = texts.remove(&y) {
                        cache.record(tile, size, used, false);
                    } else {
                        orphans.push(tile);
                    }
                }
                orphans.extend(texts.into_keys().map(|y| TileId { z, x, y }));
            }
        }
        // A scan can see a pair while another worker is replacing it. Recheck candidates under
        // the transaction lock before removing them. The normal scan only uses directory entries.
        if !orphans.is_empty() || !stale_temps.is_empty() {
            let _lock = cache.lock()?;
            for tile in orphans {
                let paths = TilePaths::new(&cache.folder, tile);
                if let Some((size, used)) = pair_info(&paths)? {
                    cache.record(tile, size, used, false);
                } else {
                    paths.remove()?;
                }
            }
            for path in stale_temps {
                if let Some(metadata) = missing_ok(fs::metadata(&path))?
                    && is_stale_temp(&metadata, now)?
                {
                    remove_file(&path)?;
                }
            }
        }
        Ok(cache)
    }

    pub fn get(&mut self, tile: TileId, now: u64) -> Option<KeptTile> {
        let _lock = self.lock().ok()?;
        let paths = TilePaths::new(&self.folder, tile);
        let (Ok(bytes), Ok(metadata)) = (fs::read(&paths.png), TileMetadata::read(&paths.txt))
        else {
            let _ = self.remove_locked(tile);
            return None;
        };
        if !self.entries.get(&tile).is_some_and(|entry| entry.got) {
            let _ = File::options()
                .write(true)
                .open(&paths.txt)
                .and_then(|file| set_used(&file, now));
        }
        self.record(tile, bytes.len() as u64, Duration::from_secs(now), true);
        Some(KeptTile {
            bytes,
            fresh: now < metadata.fresh_until,
            etag: metadata.etag,
            last_modified: metadata.last_modified,
        })
    }

    pub fn store(
        &mut self,
        tile: TileId,
        bytes: &[u8],
        headers: &CacheHeaders,
        now: u64,
    ) -> io::Result<()> {
        let _lock = self.lock()?;
        let paths = TilePaths::new(&self.folder, tile);
        let mut metadata = TileMetadata::default();
        metadata.update(headers, now);
        let write = || {
            fs::create_dir_all(&paths.folder)?;
            fs::write(&paths.png_tmp, bytes)?;
            fs::rename(&paths.png_tmp, &paths.png)?;
            metadata.write(&paths, now)
        };
        if let Err(error) = write() {
            let _ = remove_file(&paths.png_tmp);
            let _ = remove_file(&paths.txt_tmp);
            let _ = self.remove_locked(tile);
            return Err(error);
        }
        self.record_write(tile, bytes.len() as u64, now);
        if let Err(error) = self.trim(tile) {
            let _ = self.remove_locked(tile);
            return Err(error);
        }
        Ok(())
    }

    pub fn refresh(&mut self, tile: TileId, headers: &CacheHeaders, now: u64) -> io::Result<()> {
        let _lock = self.lock()?;
        let paths = TilePaths::new(&self.folder, tile);
        let refresh = || {
            let Some((size, _)) = pair_info(&paths)? else {
                return Ok(None);
            };
            let mut metadata = match TileMetadata::read(&paths.txt) {
                Ok(metadata) => metadata,
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                    ) =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            metadata.update(headers, now);
            metadata.write(&paths, now)?;
            Ok(Some(size))
        };
        match refresh() {
            Ok(Some(size)) => self.record_write(tile, size, now),
            Ok(None) => self.remove_locked(tile)?,
            Err(error) => {
                let _ = remove_file(&paths.txt_tmp);
                self.forget(tile);
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn remove(&mut self, tile: TileId) -> io::Result<()> {
        let _lock = self.lock()?;
        self.remove_locked(tile)
    }

    pub fn empty_all(folder: &Path) -> io::Result<()> {
        if let Some(entries) = read_dir(folder)? {
            for entry in entries {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    fs::remove_dir_all(entry.path())?;
                } else {
                    remove_file(&entry.path())?;
                }
            }
        }
        Ok(())
    }

    fn lock(&self) -> io::Result<File> {
        // The lock spans the two renames and readers of the pair. Closing the file releases it,
        // including when a worker exits unexpectedly. Each source has its own lock.
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.folder.join("tiles.lock"))?;
        file.lock()?;
        Ok(file)
    }

    fn record_write(&mut self, tile: TileId, size: u64, now: u64) {
        let got = self.entries.get(&tile).is_some_and(|entry| entry.got);
        self.record(tile, size, Duration::from_secs(now), got);
    }

    fn record(&mut self, tile: TileId, size: u64, used: Duration, got: bool) {
        self.forget(tile);
        self.entries.insert(tile, Entry { size, used, got });
        self.total_bytes += u128::from(size);
    }

    fn forget(&mut self, tile: TileId) {
        if let Some(entry) = self.entries.remove(&tile) {
            self.total_bytes -= u128::from(entry.size);
        }
    }

    fn remove_locked(&mut self, tile: TileId) -> io::Result<()> {
        self.forget(tile);
        TilePaths::new(&self.folder, tile).remove()
    }

    fn trim(&mut self, stored: TileId) -> io::Result<()> {
        let limit = u128::from(self.limit_bytes);
        if self.total_bytes <= limit {
            return Ok(());
        }
        let mut oldest: Vec<_> = self
            .entries
            .iter()
            .filter(|(tile, _)| **tile != stored)
            .map(|(tile, entry)| (entry.used, *tile))
            .collect();
        oldest.sort_unstable();
        for (_, tile) in oldest {
            self.remove_locked(tile)?;
            if self.total_bytes <= limit {
                break;
            }
        }
        Ok(())
    }
}

fn set_used(file: &File, now: u64) -> io::Result<()> {
    let time = UNIX_EPOCH
        .checked_add(Duration::from_secs(now))
        .ok_or(io::ErrorKind::InvalidInput)?;
    file.set_modified(time)
}

fn used_time(metadata: &Metadata) -> io::Result<Duration> {
    Ok(metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default())
}

fn pair_info(paths: &TilePaths) -> io::Result<Option<(u64, Duration)>> {
    let png = missing_ok(fs::metadata(&paths.png))?.filter(Metadata::is_file);
    let txt = missing_ok(fs::metadata(&paths.txt))?.filter(Metadata::is_file);
    match (png, txt) {
        (Some(png), Some(txt)) => Ok(Some((png.len(), used_time(&txt)?))),
        _ => Ok(None),
    }
}

fn numbered_name<T: FromStr + ToString>(name: &std::ffi::OsStr) -> Option<T> {
    let name = name.to_str()?;
    let number: T = name.parse().ok()?;
    (number.to_string() == name).then_some(number)
}

fn numbered_folders<T: FromStr + ToString>(
    folder: &Path,
    now: SystemTime,
    stale_temps: &mut Vec<PathBuf>,
) -> io::Result<Vec<(T, PathBuf)>> {
    let mut numbered = Vec::new();
    if let Some(files) = read_dir(folder)? {
        for entry in files {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if let Some(number) = numbered_name(&entry.file_name()) {
                    numbered.push((number, entry.path()));
                }
            } else if kind.is_file() && entry.path().extension().is_some_and(|ext| ext == "tmp") {
                remember_stale_temp(&entry, now, stale_temps)?;
            }
        }
    }
    Ok(numbered)
}

fn remember_stale_temp(
    entry: &fs::DirEntry,
    now: SystemTime,
    stale_temps: &mut Vec<PathBuf>,
) -> io::Result<()> {
    if let Some(metadata) = missing_ok(entry.metadata())?
        && is_stale_temp(&metadata, now)?
    {
        stale_temps.push(entry.path());
    }
    Ok(())
}

fn is_stale_temp(metadata: &Metadata, now: SystemTime) -> io::Result<bool> {
    Ok(now
        .duration_since(metadata.modified()?)
        .is_ok_and(|age| age > Duration::from_secs(3600)))
}

fn read_dir(folder: &Path) -> io::Result<Option<fs::ReadDir>> {
    missing_ok(fs::read_dir(folder))
}

fn remove_file(path: &Path) -> io::Result<()> {
    missing_ok(fs::remove_file(path)).map(|_| ())
}

fn missing_ok<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
