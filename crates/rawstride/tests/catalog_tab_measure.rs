//! A catalog tab with 250,000 hits (ADR 0030 K5k, T479): the time of `Reader::hit_list`
//! and `Reader::hit_details`, `catalog_files` and `Tabs::open_catalog`, the memory the tab
//! holds, and the time of value counts over the catalog and over one disk.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::Instant,
};

use rawstride::meta_filter::{Condition, Field, Filter as MetaFilter, Row};
use rawstride::{CatalogKind, Filter, SortKey, SortOrder, Tabs, catalog_files, catalog_hit_keys};
use rawstride_catalog::{Change, ImageRecord, Query, Reader, Scope, SortBy, Writer};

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
) {
    const EPOCH_TO_2005: i64 = 12_784;
    let start = Instant::now();
    let writer = Writer::start(path).expect("start the catalog writer");
    for batch in 0..FOLDER_COUNT / FOLDERS_PER_BATCH {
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
        IMAGE_COUNT as f64 / seconds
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

/// Writes T454's 250,000 made-up images, with T472's orientation from a second generator, and
/// returns the vocabulary.
fn write_made_up_catalog(path: &Path) -> Vec<String> {
    let mut random = Generator(0x5253_5443);
    let vocabulary = vocabulary(&mut random);
    let accented = vocabulary
        .iter()
        .filter(|word| word.contains(['å', 'ä', 'ö']))
        .count();
    println!("Vocabulary: {accented} of 1000 words contain å, ä or ö");

    let mut turns = Generator(0x5253_5444);
    write_catalog(path, &mut random, &mut turns, &vocabulary);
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
    let details = reader.hit_details(&keys).expect("read the listed values");
    let query_seconds = start.elapsed().as_secs_f64();
    assert_eq!(
        hits.not_connected, 0,
        "no hit may be on a disk not connected"
    );
    assert_eq!(hits.missing, 0, "no hit may be missing");
    let counts = (hits.not_connected, hits.missing);
    let total = hits.total;

    let start = Instant::now();
    let files = catalog_files(hits, details, letters).expect("build catalog files");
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
    write_made_up_catalog(&path);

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
        // ADR 0030 K-Q59 caps a catalog tab at 10,000 hits.
        limit: Some(10_000),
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
        assert_eq!(
            measured.hits, 10_000,
            "only the first 10,000 hits are listed"
        );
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
