//! A catalog tab with 250,000 hits (ADR 0030 K5k, T479): the time of `Reader::hit_list`
//! and `Reader::hit_details`, `catalog_files` and `Tabs::open_catalog`, the memory the tab
//! holds, and the time of value counts over the catalog and over one disk. And an All Photos
//! tab with every one of 500,000 hits (ADR 0030 K-Q126, T608): the query to the open tab, the
//! memory of the tab and of marking every image, and one details read of 200 keys. And a follow
//! merge into a tab of 500,000 (ADR 0030 K-Q152, T609): its time on the window thread and its peak
//! memory.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::Instant,
};

use rawstride::library::{Drive, DriveKind};
use rawstride::meta_filter::{Condition, Field, Filter as MetaFilter, Row};
use rawstride::{
    CatalogEntry, CatalogFiles, CatalogKind, FileList, Filter, QueryRequest, SortKey, SortOrder,
    Tab, Tabs, ViewMode, catalog_files, catalog_files_at_for_test, catalog_hit_keys,
    run_query_with, sort_by,
};
use rawstride_catalog::{Change, HitKey, ImageRecord, Query, Reader, Scope, SortBy, Writer};

// From here to `write_made_up_catalog` the made-up images are a copy of
// `crates/rawstride-catalog/tests/measure.rs`, the original: an integration test of another
// crate cannot share it. Keep the two the same.

const IMAGE_COUNT: u64 = 250_000;
const FOLDER_COUNT: i64 = 2500;
const IMAGES_PER_FOLDER: i64 = 100;
const FOLDERS_PER_BATCH: i64 = 10;

struct Generator(u64);

impl Generator {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32 % limit
    }

    fn words(&mut self, vocabulary: &[String], count: u32) -> Vec<String> {
        (0..count)
            .map(|_| vocabulary[self.below(1000) as usize].clone())
            .collect()
    }
}

fn vocabulary(random: &mut Generator) -> Vec<String> {
    let syllables = [
        "ka", "lo", "mi", "sa", "ve", "ru", "to", "ni", "ha", "bo", "de", "fi", "gu", "je", "pa",
        "ro", "si", "tu", "å", "ä", "ö", "ång", "sjö", "bär",
    ];
    let mut seen = HashSet::new();
    let mut words = Vec::new();
    while words.len() < 1000 {
        let word: String = (0..2 + random.below(4))
            .map(|_| syllables[random.below(24) as usize])
            .collect();
        if (4..=14).contains(&word.chars().count()) && seen.insert(word.clone()) {
            words.push(word);
        }
    }
    words
}

// Converts a nonnegative day offset from 2005-01-01 to a Gregorian date.
fn civil_date(mut days: i64) -> (i64, usize, i64) {
    for year in 2005.. {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let months = [
            31,
            28 + i64::from(leap),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        for (index, length) in months.into_iter().enumerate() {
            if days < length {
                return (year, index + 1, days + 1);
            }
            days -= length;
        }
    }
    unreachable!()
}

fn image(
    random: &mut Generator,
    turns: &mut Generator,
    vocabulary: &[String],
    k: i64,
    j: i64,
    folder: &str,
    day_seconds: i64,
) -> ImageRecord {
    let volume_key = if k % 2 == 0 { "volume-1" } else { "volume-2" };
    let number = (k * IMAGES_PER_FOLDER + j) % 100_000 + 1;
    let extension = ["ARW", "DNG", "JPG"][(j % 3) as usize];
    let capture_time = day_seconds + 21_600 + j * 300;

    // Keep the draws in this order, including draws inside optional fields.
    let size = 20_000_000 + i64::from(random.below(40_000_001));
    let stars = random.below(6) as i8;
    let label = ["Red", "Yellow", "Green", "Blue", "Purple"]
        .get(random.below(10) as usize)
        .map(|label| (*label).to_owned());
    let camera = format!("Camera {}", random.below(6) + 1);
    let lens = format!("Lens {}", random.below(12) + 1);
    let focal_length = f64::from(14 + random.below(587));
    let aperture = [1.4, 2.0, 2.8, 4.0, 5.6, 8.0, 11.0][random.below(7) as usize];
    let exposure_time = 1.0 / f64::from(1_u32 << random.below(13));
    let iso = f64::from(100_u32 << random.below(7));

    let keyword_count = 3 + random.below(8);
    let mut keywords = Vec::new();
    for word in random.words(vocabulary, keyword_count) {
        if !keywords.contains(&word) {
            keywords.push(word);
        }
    }
    let title = (random.below(10) == 0).then(|| random.words(vocabulary, 3).join(" "));
    let headline = (random.below(20) == 0).then(|| random.words(vocabulary, 2).join(" "));
    let description = (random.below(10) == 0).then(|| random.words(vocabulary, 12).join(" "));
    let (city, country, location) = if random.below(10) < 3 {
        (
            Some(vocabulary[random.below(200) as usize].clone()),
            Some(vocabulary[200 + random.below(20) as usize].clone()),
            Some(vocabulary[220 + random.below(400) as usize].clone()),
        )
    } else {
        (None, None, None)
    };
    let person_shown = if random.below(20) == 0 {
        (0..1 + random.below(3))
            .map(|_| format!("Person {}", random.below(300) + 1))
            .collect()
    } else {
        Vec::new()
    };
    let creators = vec![format!("Creator {}", random.below(3) + 1)];
    let (latitude, longitude) = if random.below(100) < 15 {
        (
            Some(55.0 + f64::from(random.below(14_000)) / 1000.0),
            Some(11.0 + f64::from(random.below(13_000)) / 1000.0),
        )
    } else {
        (None, None)
    };
    // Drawn from its own generator so that `random` makes the same draws as before T479.
    let orientation = (turns.below(50) == 0).then_some(6);

    ImageRecord {
        volume_key: volume_key.to_owned(),
        folder: folder.to_owned(),
        file_name: format!("DSC{number:05}.{extension}"),
        size,
        mtime_ns: (capture_time + 10) * 1_000_000_000,
        sidecar_size: None,
        sidecar_mtime_ns: None,
        unreadable: false,
        file_type: Some(extension.to_owned()),
        stars: (stars != 0).then_some(stars),
        label,
        capture_time: Some(capture_time),
        xmp_capture_time: None,
        orientation,
        camera: Some(camera),
        lens: Some(lens),
        focal_length: Some(focal_length),
        aperture: Some(aperture),
        exposure_time: Some(exposure_time),
        iso: Some(iso),
        title,
        headline,
        description,
        copyright_notice: None,
        city,
        country,
        location,
        latitude,
        longitude,
        keywords,
        person_shown,
        creators,
        other_languages: Vec::new(),
    }
}

fn write_catalog(
    path: &Path,
    random: &mut Generator,
    turns: &mut Generator,
    vocabulary: &[String],
    folder_count: i64,
) {
    const EPOCH_TO_2005: i64 = 12_784;
    let start = Instant::now();
    let writer = Writer::start(path).expect("start the catalog writer");
    for batch in 0..folder_count / FOLDERS_PER_BATCH {
        let mut changes = Vec::with_capacity((FOLDERS_PER_BATCH * IMAGES_PER_FOLDER) as usize);
        let first_folder = batch * FOLDERS_PER_BATCH;
        for k in first_folder..first_folder + FOLDERS_PER_BATCH {
            let days = 3 * k;
            let (year, month, day) = civil_date(days);
            let folder = format!(r"{year:04}\{year:04}-{month:02}-{day:02}");
            let day_seconds = (EPOCH_TO_2005 + days) * 86_400;
            for j in 0..IMAGES_PER_FOLDER {
                changes.push(Change::Upsert(image(
                    random,
                    turns,
                    vocabulary,
                    k,
                    j,
                    &folder,
                    day_seconds,
                )));
            }
        }
        writer
            .write(changes)
            .expect("queue a batch")
            .recv()
            .expect("receive the batch result")
            .expect("commit the batch");
    }
    writer.close().expect("close the catalog writer");
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "Catalog write: {seconds:.3} s, {:.3} images/s",
        (folder_count * IMAGES_PER_FOLDER) as f64 / seconds
    );
}

/// Removes `<CARGO_TARGET_TMPDIR>/<name>` if present and creates it again, empty.
fn fresh_folder(name: &str) -> PathBuf {
    let temporary = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let folder = temporary.join(name);
    match fs::symlink_metadata(&folder) {
        Ok(_) => {
            assert_eq!(
                folder
                    .canonicalize()
                    .expect("resolve the measurement folder"),
                temporary
                    .canonicalize()
                    .expect("resolve Cargo's temporary directory")
                    .join(name),
                "remove only the measurement folder",
            );
            fs::remove_dir_all(&folder).expect("remove the old measurement folder");
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => panic!("inspect the measurement folder: {error}"),
    }
    fs::create_dir_all(&folder).expect("create the measurement folder");
    folder
}

/// Writes T454's made-up images, 100 in each of `folder_count` folders (2,500 for 250,000
/// images), with T472's orientation from a second generator, and returns the vocabulary.
fn write_made_up_catalog(path: &Path, folder_count: i64) -> Vec<String> {
    let mut random = Generator(0x5253_5443);
    let vocabulary = vocabulary(&mut random);
    let accented = vocabulary
        .iter()
        .filter(|word| word.contains(['å', 'ä', 'ö']))
        .count();
    println!("Vocabulary: {accented} of 1000 words contain å, ä or ö");

    let mut turns = Generator(0x5253_5444);
    write_catalog(path, &mut random, &mut turns, &vocabulary, folder_count);
    vocabulary
}

// End of the copy of `crates/rawstride-catalog/tests/measure.rs`.

const MEMORY_LIMIT: i64 = 300 * 1024 * 1024;

/// The process's working set and its peak, in bytes.
#[cfg(windows)]
fn working_set() -> Option<(u64, u64)> {
    use std::ffi::c_void;

    // PROCESS_MEMORY_COUNTERS of psapi.h.
    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            size: u32,
        ) -> i32;
    }

    let mut counters = ProcessMemoryCounters {
        cb: size_of::<ProcessMemoryCounters>() as u32,
        ..ProcessMemoryCounters::default()
    };
    // SAFETY: GetCurrentProcess takes no arguments and returns a pseudo handle that is always
    // valid in this process and is not closed.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: process is the current process's pseudo handle, and counters is a writable
    // PROCESS_MEMORY_COUNTERS whose size is in both its cb and the size argument.
    let success = unsafe { K32GetProcessMemoryInfo(process, &raw mut counters, counters.cb) };
    assert_ne!(
        success,
        0,
        "K32GetProcessMemoryInfo: {}",
        std::io::Error::last_os_error()
    );
    Some((
        counters.working_set_size as u64,
        counters.peak_working_set_size as u64,
    ))
}

#[cfg(not(windows))]
fn working_set() -> Option<(u64, u64)> {
    None
}

fn limit_status(over: bool) -> &'static str {
    if over {
        "over the limit"
    } else {
        "within the limit"
    }
}

fn megabytes(bytes: i64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// The median (`sorted[2]`) and the longest of five times.
fn median_and_longest(mut times: [f64; 5]) -> (f64, f64) {
    times.sort_by(f64::total_cmp);
    (times[2], times[4])
}

struct Run {
    query: f64,
    files: f64,
    tab: f64,
    hits: usize,
    total: u64,
    tabs: Tabs,
}

fn run(
    reader: &Reader,
    query: &Query<'_>,
    letters: &HashMap<String, char>,
    meta_filter: &MetaFilter,
) -> Run {
    let start = Instant::now();
    let hits = reader.hit_list(query).expect("query the catalog");
    let keys = catalog_hit_keys(&hits).expect("keys for the listed hits");
    let _details = reader.hit_details(&keys).expect("read the listed values");
    let query_seconds = start.elapsed().as_secs_f64();
    assert_eq!(
        hits.not_connected, 0,
        "no hit may be on a disk not connected"
    );
    assert_eq!(hits.missing, 0, "no hit may be missing");
    let counts = (hits.not_connected, hits.missing);
    let total = hits.total;

    let start = Instant::now();
    let files = catalog_files(hits, letters).expect("build catalog files");
    let files_seconds = start.elapsed().as_secs_f64();
    assert!(
        files.files.offline_paths().next().is_none(),
        "every volume has a letter"
    );
    let hit_count = files.files.len();

    let start = Instant::now();
    let mut tabs = Tabs::default();
    tabs.open_catalog(
        CatalogKind::Search,
        Filter::default(),
        meta_filter.clone(),
        SortOrder {
            key: SortKey::Capture,
            descending: true,
        },
        files,
        counts,
    )
    .unwrap();
    let tab_seconds = start.elapsed().as_secs_f64();
    assert_eq!(
        tabs.active().map(|tab| tab.files.len()),
        Some(hit_count),
        "the catalog tab holds all listed hits"
    );

    Run {
        query: query_seconds,
        files: files_seconds,
        tab: tab_seconds,
        hits: hit_count,
        total,
        tabs,
    }
}

fn measure_value_counts(reader: &Reader, field: Field, name: &str, scope: Scope<'_>) -> f64 {
    reader
        .value_counts_in(field, scope, None)
        .expect("warm up the value counts");
    let mut times = [0.0; 5];
    let mut entries = 0;
    for (index, seconds) in times.iter_mut().enumerate() {
        let start = Instant::now();
        let counts = reader
            .value_counts_in(field, scope, None)
            .expect("count the values");
        *seconds = start.elapsed().as_secs_f64();
        entries = counts.len();
        println!(
            "Value counts {name}, run {}: {seconds:.3} s, {entries} entries",
            index + 1
        );
    }
    assert!(entries > 0, "{name} must have values");
    let (median, longest) = median_and_longest(times);
    println!(
        "Value counts {name}: {entries} entries, median {median:.3} s, longest {longest:.3} s"
    );
    median
}

#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn catalog_tab_with_250000_hits() {
    let path = fresh_folder("catalog-tab-measure").join("catalog.sqlite");
    write_made_up_catalog(&path, FOLDER_COUNT);

    // Both volumes are connected; no disk is touched, the paths are only built.
    let letters = HashMap::from([("volume-1".to_owned(), 'X'), ("volume-2".to_owned(), 'Y')]);
    let connected: Vec<String> = letters.keys().cloned().collect();
    let mut meta_filter = MetaFilter::default();
    // Seconds since 1970-01-01: every made-up image has a capture time from 2005 on.
    meta_filter
        .push(Row::new(Field::CaptureDate, Condition::AtLeast(0.0)).expect("a capture date row"));
    let rating = Filter::default();
    let query = Query {
        scope: rawstride_catalog::Scope::Search,
        filter: &meta_filter,
        rating: &rating,
        sort: SortBy::Capture,
        descending: true,
        connected: &connected,
        // A catalog tab lists every hit (ADR 0030 K-Q126).
        limit: None,
    };

    let reader = Reader::open(&path).expect("open the catalog for the query");
    drop(run(&reader, &query, &letters, &meta_filter));
    let before = working_set();

    let mut query_times = [0.0; 5];
    let mut files_times = [0.0; 5];
    let mut tab_times = [0.0; 5];
    let mut sums = [0.0; 5];
    let mut held = None;
    for index in 0..5 {
        drop(held.take());
        let measured = run(&reader, &query, &letters, &meta_filter);
        assert_eq!(measured.hits as u64, IMAGE_COUNT, "every hit is listed");
        assert_eq!(measured.total, IMAGE_COUNT, "every image is a hit");
        let sum = measured.query + measured.files + measured.tab;
        println!(
            "Run {}: query {:.3} s, catalog_files {:.3} s, open_catalog {:.3} s, sum {sum:.3} s, \
             {} hits listed, {} total",
            index + 1,
            measured.query,
            measured.files,
            measured.tab,
            measured.hits,
            measured.total
        );
        query_times[index] = measured.query;
        files_times[index] = measured.files;
        tab_times[index] = measured.tab;
        sums[index] = sum;
        held = Some(measured.tabs);
    }
    let (query_median, query_longest) = median_and_longest(query_times);
    let (files_median, files_longest) = median_and_longest(files_times);
    let (tab_median, tab_longest) = median_and_longest(tab_times);
    let (sum_median, sum_longest) = median_and_longest(sums);
    println!(
        "Median: query {query_median:.3} s, catalog_files {files_median:.3} s, open_catalog \
         {tab_median:.3} s, sum {sum_median:.3} s"
    );
    println!(
        "Longest: query {query_longest:.3} s, catalog_files {files_longest:.3} s, open_catalog \
         {tab_longest:.3} s, sum {sum_longest:.3} s"
    );

    // Keep the last run's tab alive to measure the memory it holds.
    assert!(held.is_some(), "the last run's tabs are held");
    let after = working_set();
    let difference = match (before, after) {
        (Some((before, _)), Some((after, peak))) => {
            let difference = after as i64 - before as i64;
            println!("Working set before the runs: {before} bytes");
            println!("Working set with the last tab held: {after} bytes");
            println!(
                "Memory of the tab: {difference} bytes, {:.1} MB",
                megabytes(difference)
            );
            println!(
                "Peak working set (for information; it includes the catalog write and the runs): \
                 {peak} bytes, {:.1} MB above the baseline",
                megabytes(peak as i64 - before as i64)
            );
            Some(difference)
        }
        _ => {
            println!("memory: not measured on this platform");
            None
        }
    };
    drop(held);

    let keywords_median = measure_value_counts(&reader, Field::Keywords, "Keywords", Scope::Search);
    let camera_median = measure_value_counts(&reader, Field::Camera, "Camera", Scope::Search);
    let disk_keywords_median = measure_value_counts(
        &reader,
        Field::Keywords,
        "Keywords on one disk",
        Scope::Folder {
            volume_key: "volume-1",
            folder: "",
        },
    );

    println!(
        "Catalog tab median sum limit (1.000 s): {}",
        limit_status(sum_median > 1.0)
    );
    match difference {
        Some(difference) => println!(
            "Catalog tab memory limit ({MEMORY_LIMIT} bytes): {}",
            limit_status(difference > MEMORY_LIMIT)
        ),
        None => println!("Catalog tab memory limit ({MEMORY_LIMIT} bytes): not measured"),
    }
    println!(
        "Value counts Keywords median: {keywords_median:.3} s (limit 1.000 s): {}",
        limit_status(keywords_median > 1.000)
    );
    println!(
        "Value counts Camera median: {camera_median:.3} s (limit 1.000 s): {}",
        limit_status(camera_median > 1.000)
    );
    println!(
        "Value counts Keywords on one disk median: {disk_keywords_median:.3} s (limit 1.000 s): {}",
        limit_status(disk_keywords_median > 1.000)
    );
}

const HALF_MILLION_FOLDERS: i64 = 5000;
const HALF_MILLION: usize = 500_000;
/// ADR 0030 K-Q126: a tab with every hit opens in at most 2 s and holds under 100 MB.
const OPEN_LIMIT: f64 = 2.0;
const TAB_MEMORY_LIMIT: i64 = 100 * 1024 * 1024;
const DETAIL_KEYS: usize = 200;

/// Made-up drives for the made-up volumes, so that `run_query_with` builds their paths on a
/// letter of its own; no disk is touched.
fn made_up_drives() -> Vec<Drive> {
    [('X', "volume-1"), ('Y', "volume-2")]
        .into_iter()
        .map(|(letter, key)| Drive {
            volume_key: Some(key.to_owned()),
            ..Drive::new(letter, DriveKind::Fixed, None)
        })
        .collect()
}

/// The working set above `baseline`, printed with its name and the limit's status.
fn print_memory(name: &str, baseline: Option<u64>, now: Option<u64>) -> Option<i64> {
    match (baseline, now) {
        (Some(baseline), Some(now)) => {
            let difference = now as i64 - baseline as i64;
            println!(
                "{name}: {difference} bytes, {:.1} MB (limit {:.0} MB): {}",
                megabytes(difference),
                megabytes(TAB_MEMORY_LIMIT),
                limit_status(difference > TAB_MEMORY_LIMIT)
            );
            Some(difference)
        }
        _ => {
            println!("{name}: not measured on this platform");
            None
        }
    }
}

/// The median and the largest of five memory figures, printed with the limit's status.
fn print_memory_summary(name: &str, figures: &[Option<i64>]) {
    let Some(figures) = figures.iter().copied().collect::<Option<Vec<i64>>>() else {
        println!("{name}: not measured on this platform");
        return;
    };
    let mut times: [f64; 5] = [0.0; 5];
    for (slot, figure) in times.iter_mut().zip(&figures) {
        *slot = *figure as f64;
    }
    let (median, largest) = median_and_longest(times);
    println!(
        "{name}: median {:.1} MB, largest {:.1} MB (limit {:.0} MB): {}",
        median / (1024.0 * 1024.0),
        largest / (1024.0 * 1024.0),
        megabytes(TAB_MEMORY_LIMIT),
        limit_status(median > TAB_MEMORY_LIMIT as f64)
    );
}

/// Leaves the made-up catalog as `<folder>\RawStride\catalog.sqlite` when
/// `RAWSTRIDE_K9_CATALOG` names a folder outside the repository, for `latency.ps1`: the program
/// started with `LOCALAPPDATA` set to that folder opens it (`rawstride_catalog::default_path`).
fn leave_catalog_for_latency(path: &Path) {
    let Some(folder) = std::env::var_os("RAWSTRIDE_K9_CATALOG").filter(|value| !value.is_empty())
    else {
        println!("RAWSTRIDE_K9_CATALOG is not set: the made-up catalog is not left anywhere");
        return;
    };
    let folder = PathBuf::from(folder);
    fs::create_dir_all(&folder).expect("create the RAWSTRIDE_K9_CATALOG folder");
    let folder = folder
        .canonicalize()
        .expect("resolve the RAWSTRIDE_K9_CATALOG folder");
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("resolve the repository");
    assert!(
        !folder.starts_with(&repository),
        "RAWSTRIDE_K9_CATALOG must name a folder outside the repository: {}",
        folder.display()
    );
    let own = std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .and_then(|value| PathBuf::from(value).canonicalize().ok());
    assert!(
        own.as_deref() != Some(folder.as_path()),
        "RAWSTRIDE_K9_CATALOG must not be this user's own LOCALAPPDATA, whose catalog it would \
         replace"
    );
    let target = folder.join("RawStride");
    fs::create_dir_all(&target).expect("create the RawStride folder");
    for name in ["catalog.sqlite-wal", "catalog.sqlite-shm"] {
        match fs::remove_file(target.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => panic!("remove the old {name}: {error}"),
        }
    }
    fs::copy(path, target.join("catalog.sqlite")).expect("copy the made-up catalog");
    let wal = path.with_file_name("catalog.sqlite-wal");
    if wal.exists() {
        fs::copy(&wal, target.join("catalog.sqlite-wal")).expect("copy the catalog's WAL");
    }
    println!(
        "Made-up catalog left as {}",
        target.join("catalog.sqlite").display()
    );
}

#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn catalog_tab_with_500000_hits() {
    let path = fresh_folder("catalog-tab-measure-500000").join("catalog.sqlite");
    write_made_up_catalog(&path, HALF_MILLION_FOLDERS);
    let drives = made_up_drives();
    let order = SortOrder {
        key: SortKey::Capture,
        descending: true,
    };
    let request = QueryRequest {
        kind: CatalogKind::AllPhotos,
        path: path.clone(),
        tab: 1,
        number: 1,
        meta_filter: MetaFilter::default(),
        filter: Filter::default(),
        sort: sort_by(order.key),
        descending: order.descending,
        follow: None,
    };
    // The working set before the catalog was opened: after the write, with no reader open.
    let baseline = working_set();
    if let Some((bytes, _)) = baseline {
        println!("Working set before the catalog was opened: {bytes} bytes");
    }

    let mut open_times = [0.0; 5];
    let mut detail_times = [0.0; 5];
    let mut tab_memory = Vec::new();
    let mut marked_memory = Vec::new();
    let mut built_memory = Vec::new();
    let mut held: Option<Tabs> = None;
    for index in 0..5 {
        drop(held.take());
        let run = index + 1;

        // The query to the open tab, as the catalog worker and the window do it.
        let start = Instant::now();
        let reader = Reader::open(&path).expect("open the catalog for the query");
        // The program lists offline images too (`LIST_OFFLINE_IMAGES`).
        let (files, not_connected, missing) =
            run_query_with(&reader, &request, &drives, true).expect("query the catalog");
        drop(reader);
        let mut tabs = Tabs::default();
        tabs.open_catalog(
            request.kind.clone(),
            request.filter,
            request.meta_filter.clone(),
            order,
            files,
            (not_connected, missing),
        )
        .expect("open the catalog tab");
        open_times[index] = start.elapsed().as_secs_f64();
        let tab = tabs.active_mut().expect("the catalog tab");
        assert_eq!(tab.files.len(), HALF_MILLION, "every hit is listed");
        assert_eq!(tab.visible.len(), HALF_MILLION, "every hit is shown");
        assert_eq!(tab.files.offline_count(), 0, "every volume has a drive");
        println!(
            "Run {run}: query to the open tab {:.3} s, {} hits",
            open_times[index],
            tab.files.len()
        );
        let with_tab = working_set().map(|(bytes, _)| bytes);
        tab_memory.push(print_memory(
            &format!("Run {run}: memory of the tab"),
            baseline.map(|(bytes, _)| bytes),
            with_tab,
        ));

        // Ctrl+A marks every shown image.
        let Tab {
            selection, visible, ..
        } = &mut *tab;
        selection.all(visible);
        assert_eq!(tab.selection.count(), HALF_MILLION, "every image is marked");
        let marked = working_set().map(|(bytes, _)| bytes);
        marked_memory.push(print_memory(
            &format!("Run {run}: memory of the tab with every image marked"),
            baseline.map(|(bytes, _)| bytes),
            marked,
        ));

        // A command over the marked images builds their paths, as a rating key's targets.
        tab.current = tab.visible.first().copied().expect("a shown image");
        let targets = tab
            .selection
            .targets(&tab.visible, tab.current, ViewMode::Grid);
        let paths: Vec<PathBuf> = targets
            .iter()
            .filter_map(|&index| tab.files.path(index))
            .collect();
        assert_eq!(paths.len(), HALF_MILLION, "a path for every marked image");
        let built = working_set();
        built_memory.push(print_memory(
            &format!("Run {run}: memory with the marked images' paths built"),
            baseline.map(|(bytes, _)| bytes),
            built.map(|(bytes, _)| bytes),
        ));
        if let Some((_, peak)) = built {
            println!(
                "Run {run}: process peak working set (for information; it includes the catalog \
                 write): {peak} bytes"
            );
        }
        drop(paths);
        drop(targets);

        // One details read for 200 keys, as the shown cells ask for them.
        let keys: Vec<HitKey> = (0..DETAIL_KEYS)
            .filter_map(|index| tab.files.catalog_identity(index))
            .map(|identity| HitKey {
                volume_key: identity.volume_key.to_owned(),
                folder: identity.folder.to_owned(),
                file_name: identity.file_name.to_owned(),
            })
            .collect();
        assert_eq!(
            keys.len(),
            DETAIL_KEYS,
            "a key for each of the first images"
        );
        let reader = Reader::open(&path).expect("open the catalog for the details");
        let start = Instant::now();
        let details = reader.hit_details(&keys).expect("read the details");
        detail_times[index] = start.elapsed().as_secs_f64();
        assert!(
            details.iter().all(Option::is_some),
            "every key has its details"
        );
        println!(
            "Run {run}: hit_details for {DETAIL_KEYS} keys {:.3} s",
            detail_times[index]
        );
        drop(reader);
        held = Some(tabs);
    }
    drop(held);

    let (open_median, open_slowest) = median_and_longest(open_times);
    let (details_median, details_slowest) = median_and_longest(detail_times);
    println!(
        "Query to the open tab: median {open_median:.3} s, slowest {open_slowest:.3} s \
         (limit {OPEN_LIMIT:.3} s): {}",
        limit_status(open_median > OPEN_LIMIT)
    );
    println!(
        "hit_details for {DETAIL_KEYS} keys: median {details_median:.3} s, slowest \
         {details_slowest:.3} s"
    );
    print_memory_summary("Memory of the tab", &tab_memory);
    print_memory_summary("Memory of the tab with every image marked", &marked_memory);
    print_memory_summary("Memory with the marked images' paths built", &built_memory);
    leave_catalog_for_latency(&path);
}

/// ADR 0030 K-Q152 (T609): a follow merge runs on the window thread in at most 200 ms.
const FOLLOW_MERGE_LIMIT: f64 = 0.200;
const FOLLOW_CHANGED: usize = 1000;
const FOLLOW_MARKED: usize = 5000;

/// Made-up catalog hits of `images` (indexes into a list of 100 images per folder on
/// `volume-1`, connected as X:), in the given order.
fn follow_hits(images: impl Iterator<Item = usize>) -> CatalogFiles {
    let names: Vec<(PathBuf, String)> = images
        .map(|image| {
            let folder = format!("folder-{:05}", image / 100);
            (
                PathBuf::from(format!(r"X:\{folder}\image-{image:06}.jpg")),
                folder,
            )
        })
        .collect();
    CatalogFiles {
        files: catalog_files_at_for_test(names.iter().map(|(path, folder)| {
            (
                path.clone(),
                "volume-1",
                folder.as_str(),
                true,
                CatalogEntry::default(),
            )
        })),
        ..CatalogFiles::default()
    }
}

#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn follow_merge_into_a_tab_of_500000() {
    let order = SortOrder {
        key: SortKey::Capture,
        descending: true,
    };
    let mut times = [0.0; 5];
    let mut peaks = Vec::new();
    for (index, time) in times.iter_mut().enumerate() {
        let run = index + 1;
        // The tab lists images 0..500,000; the answer has lost the first 1,000 and has 1,000 new
        // ones, in another order (a new image's place is after its nearest kept predecessor).
        let mut tabs = Tabs::default();
        tabs.open_catalog(
            CatalogKind::AllPhotos,
            Filter::default(),
            MetaFilter::default(),
            order,
            follow_hits(0..HALF_MILLION),
            (0, 0),
        )
        .expect("open the catalog tab");
        let tab = tabs.active_mut().expect("the catalog tab");
        let marked: Vec<usize> = (0..FOLLOW_MARKED).map(|image| image * 97 + 1500).collect();
        tab.selection.all(&marked);
        tab.current = HALF_MILLION / 2;
        let current = tab.files.path(tab.current);
        let answer = follow_hits((FOLLOW_CHANGED..HALF_MILLION + FOLLOW_CHANGED).rev());

        let before = working_set();
        let start = Instant::now();
        let merged = tabs
            .follow_catalog_files(0, answer, (0, 0), &[], true, &|_| None)
            .expect("merge the follow answer")
            .expect("a catalog tab");
        *time = start.elapsed().as_secs_f64();
        let after = working_set();

        let tab = tabs.active().expect("the catalog tab");
        assert!(merged.changed);
        assert_eq!(tab.files.len(), HALF_MILLION, "1,000 left and 1,000 came");
        assert_eq!(
            tab.selection.count(),
            FOLLOW_MARKED,
            "every marked image stays marked"
        );
        assert_eq!(
            tab.files.path(tab.current),
            current,
            "the current image is kept"
        );
        let peak = match (before, after) {
            (Some((bytes, peak_before)), Some((_, peak_after))) => {
                let rise = peak_after as i64 - bytes as i64;
                println!(
                    "Run {run}: follow merge {:.3} s; working set before {bytes} bytes, process \
                     peak before {peak_before} and after {peak_after} bytes, peak above the \
                     working set before {:.1} MB{}",
                    *time,
                    megabytes(rise),
                    if peak_after > peak_before {
                        ""
                    } else {
                        " (an earlier peak was higher: the merge's own is at most this)"
                    }
                );
                Some(rise)
            }
            _ => {
                println!(
                    "Run {run}: follow merge {:.3} s; memory not measured on this platform",
                    *time
                );
                None
            }
        };
        peaks.push(peak);
    }
    let (median, slowest) = median_and_longest(times);
    let largest = peaks.iter().flatten().max().copied();
    let peak_text = largest.map_or_else(
        || "not measured".to_owned(),
        |bytes| format!("{:.1} MB", megabytes(bytes)),
    );
    println!(
        "Follow merge of {FOLLOW_CHANGED} new and {FOLLOW_CHANGED} removed images into \
         {HALF_MILLION}, {FOLLOW_MARKED} marked: median {median:.3} s, slowest {slowest:.3} s \
         (limit {FOLLOW_MERGE_LIMIT:.3} s): {}; largest peak above the working set before: \
         {peak_text}",
        limit_status(median > FOLLOW_MERGE_LIMIT)
    );
    assert!(
        median <= FOLLOW_MERGE_LIMIT,
        "the follow merge took {median:.3} s (median of five, limit {FOLLOW_MERGE_LIMIT:.3} s); \
         largest peak above the working set before: {peak_text}"
    );
}

mod smart {
    use super::*;
    use rawstride::{
        ExternalProgram, catalog_hidden_exports, dxo_photolab_profile, month_capture_row,
        smart_collection_number, smart_group_number,
    };
    use rawstride_catalog::EditorLink;
    use rawstride_core::{
        rating_filter::{LabelChoice, LabelFilter, StarCondition, StarFilter},
        smart_collection::{Match, Rule, RuleSet},
    };

    fn editor() -> ExternalProgram {
        ExternalProgram {
            name: "Editor".into(),
            path: "editor.exe".into(),
            profile: dxo_photolab_profile(),
        }
    }

    fn link(original: &HitKey, export: &str, program: &str) -> Change {
        Change::SetLinks {
            volume_key: original.volume_key.clone(),
            folder: original.folder.clone(),
            file_name: original.file_name.clone(),
            links: vec![EditorLink {
                position: 0,
                program: program.into(),
                edit_file: None,
                edit_mtime_ns: None,
                export_file: Some(export.into()),
                export_mtime_ns: Some(1),
            }],
        }
    }

    fn preserved(export: &HitKey, name: &str) -> Change {
        Change::SetPreservedName {
            volume_key: export.volume_key.clone(),
            folder: export.folder.clone(),
            file_name: export.file_name.clone(),
            name: name.into(),
        }
    }

    #[test]
    fn smart_numbers_match_the_tab_for_all_any_and_none() {
        let path = fresh_folder("smart-number-cases").join("catalog.sqlite");
        let mut random = Generator(42);
        let words = vocabulary(&mut random);
        let mut turns = Generator(1);
        let mut changes = Vec::new();
        let mut add = |disk, folder: &str, name: &str, selected: bool| {
            let mut record = image(&mut random, &mut turns, &words, disk, 0, folder, 0);
            record.file_name = name.into();
            record.stars = Some(if selected { 5 } else { 1 });
            let key = HitKey {
                volume_key: record.volume_key.clone(),
                folder: folder.into(),
                file_name: name.into(),
            };
            changes.push(Change::Upsert(record));
            key
        };
        let original = add(0, "photos", "a.arw", true);
        let export = add(0, "photos", "a.jpg", true);
        let next = add(0, "photos", "next.jpg", true);
        let source = add(0, "photos", "sub.arw", true);
        let nested = add(0, r"photos\out", "sub.jpg", true);
        let parent = add(0, "photos", "b.arw", true);
        let child = add(0, r"photos\out", "b.arw", true);
        let shared = add(0, r"photos\out", "b.jpg", true);
        let offline = add(1, "photos", "a.arw", true);
        let offline_export = add(1, "photos", "a.jpg", true);
        let skipped = add(0, "photos", "skip.arw", false);
        let alone = add(0, "photos", "alone.jpg", true);
        let single = add(0, "photos", "single.arw", true);
        let excluded = add(0, "photos", "skip.jpg", false);
        let unconfirmed = add(0, "photos", "unknown.arw", true);
        add(0, "photos", "unknown.jpg", true);
        let inactive = add(0, "photos", "inactive.arw", true);
        let inactive_export = add(0, "photos", "inactive.jpg", true);
        let missing = add(0, "photos", "gone.arw", true);
        let orphan = add(0, "photos", "orphan.jpg", true);
        let present = add(0, "photos", "present.arw", true);
        let gone = add(0, "photos", "gone.jpg", true);
        changes.extend([
            link(&original, "a.jpg", "Editor"),
            preserved(&export, " A.ARW "),
            link(&export, "next.jpg", "Editor"),
            preserved(&next, "a.jpg"),
            link(&source, r"out\sub.jpg", "Editor"),
            preserved(&nested, "sub.arw"),
            link(&parent, r"out\b.jpg", "Editor"),
            link(&child, "b.jpg", "Editor"),
            preserved(&shared, "b.arw"),
            link(&offline, "a.jpg", "Editor"),
            preserved(&offline_export, "a.arw"),
            link(&skipped, "alone.jpg", "Editor"),
            preserved(&alone, "skip.arw"),
            link(&single, "skip.jpg", "Editor"),
            preserved(&excluded, "single.arw"),
            link(&unconfirmed, "unknown.jpg", "Editor"),
            link(&inactive, "inactive.jpg", "Inactive"),
            preserved(&inactive_export, "inactive.arw"),
            link(&missing, "orphan.jpg", "Editor"),
            preserved(&orphan, "gone.arw"),
            link(&present, "gone.jpg", "Editor"),
            preserved(&gone, "present.arw"),
        ]);
        for key in [missing, gone] {
            changes.push(Change::SetMissing {
                volume_key: key.volume_key,
                folder: key.folder,
                file_name: key.file_name,
                missing: true,
            });
        }
        let writer = Writer::start(&path).unwrap();
        writer.write(changes).unwrap().recv().unwrap().unwrap();
        writer.close().unwrap();
        let reader = Reader::open(&path).unwrap();
        let inactive = ExternalProgram {
            name: "Inactive".into(),
            profile: Default::default(),
            ..editor()
        };
        let programs = [editor(), inactive];
        let rating = |n| Rule::Rating(StarFilter::Stars(n), StarCondition::Exactly);
        for (mode, rules) in [
            (
                Match::All,
                vec![
                    rating(5),
                    Rule::Rating(StarFilter::Stars(3), StarCondition::AtLeast),
                ],
            ),
            (Match::Any, vec![rating(5), rating(4)]),
            (Match::None, vec![rating(1), rating(2)]),
        ] {
            let set = RuleSet::new(mode, rules).unwrap();
            let (found, hidden) =
                tab_counts(&reader, Scope::Smart(&set), &["volume-1".into()], &programs);
            assert_eq!((found, hidden), (18, 4), "{mode:?}");
            assert_eq!(
                smart_collection_number(&reader, &set, &programs, false).unwrap(),
                found - hidden
            );
            assert_eq!(
                smart_collection_number(&reader, &set, &programs, true).unwrap(),
                found
            );
            assert_eq!(
                smart_collection_number(&reader, &set, &programs[1..], false).unwrap(),
                found
            );
        }
        let empty = RuleSet::new(Match::All, vec![rating(3)]).unwrap();
        assert_eq!(
            smart_collection_number(&reader, &empty, &programs, false).unwrap(),
            0
        );
    }

    /// The first set finds five stars, the second red images and the third those with neither
    /// stars nor a label.
    #[test]
    fn a_groups_number_matches_its_tab_with_exports_in_other_sets() {
        let path = fresh_folder("smart-group-number").join("catalog.sqlite");
        let mut random = Generator(42);
        let words = vocabulary(&mut random);
        let mut turns = Generator(1);
        let mut changes = Vec::new();
        let mut add = |disk, name: &str, stars: Option<i8>, label: Option<&str>| {
            let mut record = image(&mut random, &mut turns, &words, disk, 0, "photos", 0);
            record.file_name = name.into();
            record.stars = stars;
            record.label = label.map(str::to_owned);
            let key = HitKey {
                volume_key: record.volume_key.clone(),
                folder: "photos".into(),
                file_name: name.into(),
            };
            changes.push(Change::Upsert(record));
            key
        };
        let (five, red) = ((Some(5), None), (None, Some("Red")));
        let both = (Some(5), Some("Red"));
        let mut exports = Vec::new();
        for (disk, original, (stars, label), names, (export_stars, export_label)) in [
            (0, "a.arw", five, vec!["a.jpg"], red),
            // An export of an export: only the first is hidden.
            (0, "b.arw", five, vec!["b.tif"], red),
            (0, "b.tif", red, vec!["b.jpg"], five),
            // No set finds the original.
            (0, "c.arw", (Some(1), None), vec!["c.jpg"], red),
            (0, "d.arw", both, vec!["d.jpg"], both),
            (1, "a.arw", five, vec!["a.jpg"], red),
            (
                0,
                "x.arw",
                red,
                vec!["1.jpg", "2.jpg", "3.jpg", "4.jpg"],
                five,
            ),
        ] {
            let original = add(disk, original, stars, label);
            for name in names {
                let export = add(disk, name, export_stars, export_label);
                exports.push((original.clone(), export));
            }
        }
        add(0, "plain.jpg", None, None);
        let mut links: Vec<(HitKey, Vec<HitKey>)> = Vec::new();
        for (original, export) in exports {
            changes.push(preserved(&export, &original.file_name));
            match links.last_mut() {
                Some((last, exports)) if *last == original => exports.push(export),
                _ => links.push((original, vec![export])),
            }
        }
        for (original, exports) in links {
            let Change::SetLinks { links: first, .. } = link(&original, "", "Editor") else {
                unreachable!()
            };
            let links = (0..).zip(exports).map(|(position, export)| EditorLink {
                position,
                export_file: Some(export.file_name),
                ..first[0].clone()
            });
            changes.push(Change::SetLinks {
                links: links.collect(),
                volume_key: original.volume_key,
                folder: original.folder,
                file_name: original.file_name,
            });
        }
        let writer = Writer::start(&path).unwrap();
        writer.write(changes).unwrap().recv().unwrap().unwrap();
        writer.close().unwrap();

        let reader = Reader::open(&path).unwrap();
        let programs = [editor()];
        let stars = |n, condition| Rule::Rating(StarFilter::Stars(n), condition);
        let label = |name| Rule::Label(LabelFilter::only(LabelChoice::Label(name)));
        let set = |mode, rules| RuleSet::new(mode, rules).unwrap();
        let sets = [
            set(Match::All, vec![stars(5, StarCondition::Exactly)]),
            set(Match::Any, vec![label("Red"), label("Blue")]),
            set(
                Match::None,
                vec![stars(1, StarCondition::AtLeast), label("Red")],
            ),
        ];
        let many: Vec<_> = sets.iter().cycle().take(200).cloned().collect();
        for (group, expected) in [
            (&sets[..1], (10, 1)),
            (&sets[1..2], (7, 1)),
            (&sets[2..], (1, 0)),
            (&sets[..2], (15, 8)),
            (&sets[..], (16, 8)),
            (&many[..], (16, 8)),
            (&[], (0, 0)),
        ] {
            let scope = Scope::SmartGroup(group);
            let (found, hidden) = tab_counts(&reader, scope, &["volume-1".into()], &programs);
            assert_eq!((found, hidden), expected, "{} sets", group.len());
            let number = |programs: &[ExternalProgram], show_exports| {
                smart_group_number(&reader, group, programs, show_exports).unwrap()
            };
            assert_eq!(number(&programs, false), found - hidden);
            assert_eq!(number(&programs, true), found);
            assert_eq!(number(&[], false), found);
            if let [rules] = group {
                assert_eq!(
                    smart_collection_number(&reader, rules, &programs, false).unwrap(),
                    found - hidden
                );
            }
        }
    }

    fn add_exports(path: &Path) {
        let list = Reader::open(path)
            .unwrap()
            .hit_list_with_offline(&Query {
                scope: Scope::Search,
                filter: &MetaFilter::default(),
                rating: &Filter::default(),
                sort: SortBy::Capture,
                descending: false,
                connected: &["volume-1".into(), "volume-2".into()],
                limit: None,
            })
            .unwrap();
        let keys = catalog_hit_keys(&list).unwrap();
        assert_eq!(keys.len(), HALF_MILLION);
        let writer = Writer::start(path).unwrap();
        for batch in keys.chunks(5000) {
            let mut changes = Vec::new();
            let (groups, remainder) = batch.as_chunks::<10>();
            assert!(remainder.is_empty());
            for [original, export, ..] in groups {
                assert_eq!(original.folder, export.folder);
                assert_eq!(original.volume_key, export.volume_key);
                changes.push(link(original, &export.file_name, "Editor"));
                changes.push(preserved(export, &original.file_name));
            }
            writer.write(changes).unwrap().recv().unwrap().unwrap();
        }
        writer.close().unwrap();
    }

    fn tab_counts(
        reader: &Reader,
        scope: Scope<'_>,
        connected: &[String],
        programs: &[ExternalProgram],
    ) -> (u64, u64) {
        let list = reader
            .hit_list_with_offline(&Query {
                scope,
                filter: &MetaFilter::default(),
                rating: &Filter::default(),
                sort: SortBy::Capture,
                descending: true,
                connected,
                limit: None,
            })
            .unwrap();
        let letters = connected.iter().cloned().zip(['X', 'Y']).collect();
        let files = catalog_files(list, &letters).unwrap();
        let hidden = catalog_hidden_exports(&files.files, &files.links, &HashSet::new(), programs);
        (files.files.len() as u64, hidden.len() as u64)
    }

    fn collections(words: &[String]) -> Vec<(&'static str, RuleSet)> {
        use Match::{All, Any, None};
        let row = |field, condition| Rule::Row(Row::new(field, condition).unwrap());
        let month = Rule::Row(month_capture_row(2020, 5).unwrap());
        let red = Rule::Label(LabelFilter::only(LabelChoice::Label("Red")));
        let five = Rule::Rating(StarFilter::Stars(5), StarCondition::Exactly);
        let keyword = row(Field::Keywords, Condition::Is(words[0].clone()));
        let empty = row(Field::Title, Condition::HasNo);
        let folder = Rule::Folder {
            volume_key: "volume-1".into(),
            folder: "2005".into(),
        };
        let text = |s: &str| Rule::AnyText(s.into());
        [
            ("All images", All, vec![text("DSC")]),
            ("One word", All, vec![text(&words[1])]),
            (
                "Several words",
                All,
                vec![text(&format!("{} {}", words[2], words[3]))],
            ),
            ("Short word", All, vec![text("ka")]),
            ("Keyword", All, vec![keyword.clone()]),
            ("May 2020", All, vec![month.clone()]),
            ("Empty title", All, vec![empty.clone()]),
            ("Five stars", All, vec![five.clone()]),
            ("Red", All, vec![red.clone()]),
            ("2005 folder", All, vec![folder.clone()]),
            ("Red five stars", All, vec![red.clone(), five.clone()]),
            (
                "Rated in May",
                All,
                vec![
                    month.clone(),
                    Rule::Rating(StarFilter::Stars(3), StarCondition::AtLeast),
                ],
            ),
            ("Keyword or red", Any, vec![keyword.clone(), red.clone()]),
            ("Month or folder", Any, vec![month.clone(), folder.clone()]),
            ("Empty or five", Any, vec![empty.clone(), five.clone()]),
            (
                "Word or keyword",
                Any,
                vec![text(&words[4]), keyword.clone()],
            ),
            ("Neither red nor five", None, vec![red, five]),
            ("Outside month and folder", None, vec![month, folder]),
            ("Title without keyword", None, vec![empty, keyword]),
            ("Neither word", None, vec![text(&words[5]), text(&words[6])]),
        ]
        .into_iter()
        .map(|(name, mode, rules)| (name, RuleSet::new(mode, rules).unwrap()))
        .collect()
    }

    fn five_times(mut run: impl FnMut()) -> (f64, f64) {
        median_and_longest(std::array::from_fn(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64()
        }))
    }

    fn report(name: &str, plain: (f64, f64), number: (f64, f64), limit: f64) {
        println!(
            "{name}: count {:.4}/{:.4} s, number {:.4}/{:.4} s, limit {limit} s, {}",
            plain.0,
            plain.1,
            number.0,
            number.1,
            limit_status(number.0 > limit)
        );
    }

    fn tab_wait(path: &Path, kind: CatalogKind, before: impl Fn()) -> (f64, f64) {
        let mut meta_filter = MetaFilter::default();
        if let CatalogKind::Month { year, month } = kind {
            meta_filter.push(month_capture_row(year, month).unwrap());
        }
        let order = SortOrder {
            key: SortKey::Capture,
            descending: true,
        };
        let request = QueryRequest {
            kind,
            path: path.into(),
            tab: 1,
            number: 1,
            meta_filter,
            filter: Filter::default(),
            sort: sort_by(order.key),
            descending: order.descending,
            follow: None,
        };
        let drives = made_up_drives();
        median_and_longest(std::array::from_fn(|_| {
            let start = Instant::now();
            before();
            let reader = Reader::open(path).unwrap();
            let (files, offline, missing) =
                run_query_with(&reader, &request, &drives, true).unwrap();
            drop(reader);
            let mut tabs = Tabs::default();
            tabs.open_catalog(
                request.kind.clone(),
                request.filter,
                request.meta_filter.clone(),
                order,
                files,
                (offline, missing),
            )
            .unwrap();
            let elapsed = start.elapsed().as_secs_f64();
            let tab = tabs.active().unwrap();
            assert_eq!(tab.files.offline_count(), 0);
            match request.kind {
                CatalogKind::Month { .. } => assert!((900..=1100).contains(&tab.files.len())),
                _ => assert_eq!(tab.files.len(), HALF_MILLION),
            }
            elapsed
        }))
    }

    #[test]
    #[ignore = "release measurement on 500,000 images (K-Q213)"]
    fn smart_collection_numbers_on_500000() {
        let path = fresh_folder("smart-collection-numbers").join("catalog.sqlite");
        let words = write_made_up_catalog(&path, HALF_MILLION_FOLDERS);
        add_exports(&path);
        let reader = Reader::open(&path).unwrap();
        let programs = [editor()];
        let sets = collections(&words);
        assert_eq!(sets.len(), 20);
        let connected = ["volume-1".into(), "volume-2".into()];
        let mut expected = Vec::new();
        let mut slowest = (0, 0.0);
        println!("Two connected disks, median/longest of five in seconds");
        for (index, (name, rules)) in sets.iter().enumerate() {
            let (found, hidden) = tab_counts(&reader, Scope::Smart(rules), &connected, &programs);
            if index == 0 {
                let (_, links) = reader.smart_count_with_exports(rules).unwrap();
                assert_eq!(found, HALF_MILLION as u64);
                assert_eq!(links.len(), HALF_MILLION / 10);
                assert_eq!(hidden, found / 10);
                println!("{} links, {hidden} confirmed exports", links.len());
            }
            let shown = found - hidden;
            expected.push((found, shown));
            let plain = five_times(|| assert_eq!(reader.smart_count(rules).unwrap(), found));
            let number = five_times(|| {
                assert_eq!(
                    smart_collection_number(&reader, rules, &programs, false).unwrap(),
                    shown,
                    "{name}"
                )
            });
            report(
                &format!("{name} ({found} found, {hidden} hidden, {shown} shown)"),
                plain,
                number,
                0.5,
            );
            if number.0 > slowest.1 {
                slowest = (index, number.0);
            }
        }
        let plain = five_times(|| {
            for ((_, rules), &(found, _)) in sets.iter().zip(&expected) {
                assert_eq!(reader.smart_count(rules).unwrap(), found);
            }
        });
        let number = five_times(|| {
            for ((name, rules), &(_, shown)) in sets.iter().zip(&expected) {
                assert_eq!(
                    smart_collection_number(&reader, rules, &programs, false).unwrap(),
                    shown,
                    "{name}"
                );
            }
        });
        report("All 20", plain, number, 5.0);
        let (name, rules) = &sets[slowest.0];
        let single_list = five_times(|| {
            let (found, hidden) = tab_counts(&reader, Scope::Smart(rules), &connected, &programs);
            assert_eq!((found, found - hidden), expected[slowest.0], "{name}");
        });
        println!(
            "Slowest single, {name}: number {:.4} s; list {:.4}/{:.4} s",
            slowest.1, single_list.0, single_list.1
        );

        // The first set finds every image, so the groups without it start at the second. The
        // last three are in each other. A smaller group can take longer: an image that no set
        // finds is tried against all of them.
        let group: Vec<_> = sets.iter().map(|(_, rules)| rules.clone()).collect();
        let groups = [&group[..], &group[1..], &group[1..=12], &group[1..=5]].map(|group| {
            let name = format!("Group of {}", group.len());
            let scope = Scope::SmartGroup(group);
            let (found, hidden) = tab_counts(&reader, scope, &connected, &programs);
            let shown = found - hidden;
            let plain = five_times(|| assert_eq!(reader.smart_group_count(group).unwrap(), found));
            let number = five_times(|| {
                assert_eq!(
                    smart_group_number(&reader, group, &programs, false).unwrap(),
                    shown,
                    "{name}"
                )
            });
            let list = five_times(|| {
                assert_eq!(
                    tab_counts(&reader, scope, &connected, &programs),
                    (found, hidden),
                    "{name}"
                )
            });
            println!(
                "{name} ({found} found, {hidden} hidden, {shown} shown): \
                 count {:.4}/{:.4} s, number {:.4}/{:.4} s, list {:.4}/{:.4} s; \
                 number {:.2} times the slowest single one",
                plain.0,
                plain.1,
                number.0,
                number.1,
                list.0,
                list.1,
                number.0 / slowest.1
            );
            (name, group, shown, number.0)
        });
        let [_, nested @ ..] = &groups;
        let number = five_times(|| {
            for (name, group, shown, _) in nested {
                assert_eq!(
                    smart_group_number(&reader, group, &programs, false).unwrap(),
                    *shown,
                    "{name}"
                );
            }
        });
        println!(
            "Three groups in each other, of 19, 12 and 5: numbers {:.4}/{:.4} s",
            number.0, number.1
        );
        let (group_name, group, group_shown, _) = groups
            .iter()
            .max_by(|left, right| left.3.total_cmp(&right.3))
            .unwrap();
        for kind in [
            CatalogKind::AllPhotos,
            CatalogKind::Month {
                year: 2020,
                month: 5,
            },
        ] {
            let alone = tab_wait(&path, kind.clone(), || {});
            let queued = tab_wait(&path, kind.clone(), || {
                assert_eq!(
                    smart_collection_number(&reader, rules, &programs, false).unwrap(),
                    expected[slowest.0].1
                );
            });
            println!(
                "{kind:?} alone {:.4}/{:.4} s, including {name} first {:.4}/{:.4} s",
                alone.0, alone.1, queued.0, queued.1
            );
            let behind_group = tab_wait(&path, kind.clone(), || {
                assert_eq!(
                    smart_group_number(&reader, group, &programs, false).unwrap(),
                    *group_shown
                );
            });
            println!(
                "{kind:?} including {group_name} first {:.4}/{:.4} s, {:.4} s more than alone",
                behind_group.0,
                behind_group.1,
                behind_group.0 - alone.0
            );
        }
    }
}
