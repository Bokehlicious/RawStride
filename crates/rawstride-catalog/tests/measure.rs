use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::Instant,
};

use rawstride_catalog::{
    Change, EditorLink, HitKey, HitList, ImageRecord, Query, Reader, Scope, SortBy, Writer,
};
use rawstride_core::{
    filter::{Condition, Field, Filter, Row},
    rating_filter::{self, LabelChoice, LabelFilter, StarCondition, StarFilter},
    smart_collection::{Match, Rule, RuleSet},
};
use rusqlite::Connection;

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

fn measure_size(path: &Path) -> u64 {
    let connection = Connection::open(path).expect("open the catalog for checkpointing");
    let (busy, _, _): (i64, i64, i64) = connection
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .expect("checkpoint the catalog WAL");
    assert_eq!(busy, 0, "the WAL checkpoint must complete");

    let bytes = fs::metadata(path).expect("read catalog size").len();
    println!("catalog.sqlite: {bytes} bytes");
    match fs::metadata(path.with_file_name("catalog.sqlite-wal")) {
        Ok(metadata) => println!("catalog.sqlite-wal: {} bytes", metadata.len()),
        Err(error) if error.kind() == ErrorKind::NotFound => println!("no -wal file"),
        Err(error) => panic!("read catalog WAL size: {error}"),
    }
    let search_bytes: i64 = connection
        .query_row(
            "SELECT sum(pgsize) FROM dbstat WHERE name IN
             ('search_data', 'search_idx', 'search_content', 'search_docsize', 'search_config')",
            [],
            |row| row.get(0),
        )
        .expect("read the size of the FTS5 shadow tables");
    println!("Search table: {search_bytes} bytes");
    bytes
}

fn measure_search(reader: &Reader, query: &str) -> (usize, f64) {
    reader.search(query).expect("warm up the search");
    let mut times = [0.0; 5];
    let mut hits = 0;
    for seconds in &mut times {
        let start = Instant::now();
        let results = reader.search(query).expect("measure the search");
        *seconds = start.elapsed().as_secs_f64();
        hits = results.len();
    }
    times.sort_by(f64::total_cmp);
    let median = times[2];
    let longest = times[4];
    println!("Search {query:?}: {hits} hits, median {median:.3} s, longest {longest:.3} s");
    (hits, median)
}

fn limit_status(over: bool) -> &'static str {
    if over {
        "over the limit"
    } else {
        "within the limit"
    }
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
/// `crates/rawstride/tests/catalog_tab_measure.rs` holds a copy of this function and
/// `write_catalog` as they were before the folder count was added (T602), always 2,500
/// folders; T608 updates that copy.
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

#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn catalog_size_and_search_time_with_250000_images() {
    let path = fresh_folder("catalog-measure").join("catalog.sqlite");
    let vocabulary = write_made_up_catalog(&path, FOLDER_COUNT);
    let bytes = measure_size(&path);
    let reader = Reader::open(&path).expect("open the catalog for searching");
    assert_eq!(
        reader.image_count().expect("count catalog images"),
        IMAGE_COUNT
    );

    let first = &vocabulary[0];
    let second = &vocabulary[1];
    let substring: String = first.chars().skip(1).take(3).collect();
    let two_words = format!("{first} {second}");
    let mixed = format!("{first} ka");
    let queries = ["a", "jö", &substring, first, &two_words, &mixed, "qqqqq"];
    let mut medians = Vec::with_capacity(queries.len());
    for query in queries {
        let (hits, median) = measure_search(&reader, query);
        if query == first {
            assert!(hits > 0, "the first vocabulary word must match");
        }
        if query == "qqqqq" {
            assert_eq!(hits, 0, "qqqqq must have no hits");
        }
        medians.push((query, median));
    }

    println!(
        "Catalog size limit (1000000000 bytes): {}",
        limit_status(bytes > 1_000_000_000)
    );
    for (query, median) in medians {
        println!(
            "Search {query:?} median limit (1.000 s): {}",
            limit_status(median > 1.0)
        );
    }

    drop(reader);
    measure_library_and_scopes(&path);
}

fn measure_library_and_scopes(path: &Path) {
    let connection = Connection::open(path).expect("open the catalog to set up the scoped queries");
    connection
        .execute_batch(
            "BEGIN;
             INSERT INTO roots (volume_id, path) SELECT id, '' FROM volumes;
             UPDATE images SET missing = 1 WHERE id % 100 = 1;
             UPDATE images SET unreadable = 1 WHERE id % 100 = 2;
             COMMIT;",
        )
        .expect("add catalog roots and mark synthetic images");
    drop(connection);
    let reader = Reader::open(path).expect("open the catalog for scoped queries");
    let summary = reader.library().expect("read the library");
    assert_eq!(summary.folders.len() as i64, FOLDER_COUNT);
    assert_eq!(summary.missing, IMAGE_COUNT / 100);
    assert_eq!(summary.unreadable, IMAGE_COUNT / 100);
    measure_read("Library", || {
        drop(reader.library().expect("measure the library"));
    });

    let (volume_key, folder) = summary.folders.first().expect("a folder to measure");
    let connected = ["volume-1".to_owned(), "volume-2".to_owned()];
    for (name, scope, expected_total) in [
        ("All Photos", Scope::Search, IMAGE_COUNT - summary.missing),
        (
            "Folder",
            Scope::Folder { volume_key, folder },
            IMAGES_PER_FOLDER as u64 - 1,
        ),
        ("Missing", Scope::Missing, summary.missing),
        ("Unreadable", Scope::Unreadable, summary.unreadable),
    ] {
        let query = Query {
            scope,
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Capture,
            descending: true,
            connected: &connected,
            limit: Some(10_000),
        };
        let hits = reader.query(&query).expect("warm up the scoped query");
        assert_eq!(hits.total, expected_total);
        assert_eq!(hits.hits.len() as u64, expected_total.min(10_000));
        drop(hits);
        measure_read(name, || {
            drop(reader.query(&query).expect("measure the scoped query"));
        });
    }
}

/// Times five runs of `read` and prints the median and the slowest, with `report`'s line
/// for the last run's result, which it returns.
fn measure_five<T>(name: &str, mut read: impl FnMut() -> T, report: impl Fn(&T) -> String) -> T {
    let mut times = [0.0; 5];
    let mut last = None;
    for seconds in &mut times {
        drop(last.take());
        let start = Instant::now();
        let result = read();
        *seconds = start.elapsed().as_secs_f64();
        last = Some(result);
    }
    let last = last.expect("five runs");
    times.sort_by(f64::total_cmp);
    let (median, slowest) = (times[2], times[4]);
    println!(
        "{name}: {}, median {median:.3} s, slowest {slowest:.3} s ({})",
        report(&last),
        if median > 1.5 {
            "over 1.500 s, reported"
        } else {
            "within 1.500 s"
        }
    );
    last
}

#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn hit_list_with_500000_images() {
    const FOLDERS: i64 = 5000;
    let path = fresh_folder("hit-list-measure").join("catalog.sqlite");
    write_made_up_catalog(&path, FOLDERS);
    let reader = Reader::open(&path).expect("open the catalog for the hit lists");
    println!(
        "Images: {}",
        reader.image_count().expect("count catalog images")
    );

    let connected = ["volume-1".to_owned(), "volume-2".to_owned()];
    let no_filter = Filter::default();
    let mut search_a = Filter::default();
    search_a.set_search("a");
    let rating = rating_filter::Filter::default();
    let query = |scope, filter, sort| Query {
        scope,
        filter,
        rating: &rating,
        sort,
        descending: sort == SortBy::Capture,
        connected: &connected,
        limit: None,
    };
    let report = |list: &HitList| {
        format!(
            "{} hits, total {}, {} folders",
            list.hits.len(),
            list.total,
            list.folders.len()
        )
    };
    let all = query(Scope::Search, &no_filter, SortBy::Capture);
    let first = measure_five(
        "hit_list, Search, capture time descending",
        || reader.hit_list(&all).expect("read the hit list"),
        report,
    );
    for (name, query) in [
        (
            "hit_list, Search, name ascending",
            query(Scope::Search, &no_filter, SortBy::Name),
        ),
        (
            "hit_list, Search text \"a\", capture time descending",
            query(Scope::Search, &search_a, SortBy::Capture),
        ),
        (
            "hit_list, Folder volume-1 \"\" (the whole volume), capture time descending",
            query(
                Scope::Folder {
                    volume_key: "volume-1",
                    folder: "",
                },
                &no_filter,
                SortBy::Capture,
            ),
        ),
    ] {
        measure_five(
            name,
            || reader.hit_list(&query).expect("read the hit list"),
            report,
        );
    }

    let step = (first.hits.len() / 200).max(1);
    let keys: Vec<_> = first
        .hits
        .iter()
        .step_by(step)
        .take(200)
        .map(|entry| {
            let folder = &first.folders[entry.folder as usize];
            HitKey {
                volume_key: first.volumes[folder.volume as usize].volume_key.clone(),
                folder: folder.path.clone(),
                file_name: entry.file_name.clone(),
            }
        })
        .collect();
    measure_five(
        &format!("hit_details, {} keys spread over the list", keys.len()),
        || reader.hit_details(&keys).expect("read the hit details"),
        |details| {
            format!(
                "{} found",
                details.iter().filter(|details| details.is_some()).count()
            )
        },
    );

    let bytes = first.heap_bytes();
    println!(
        "HitList::heap_bytes() of the first list: {bytes} bytes ({:.1} MB)",
        bytes as f64 / 1_000_000.0
    );
    println!(
        "Links are not measured: the made-up images have no links, and none is Missing or \
         unreadable."
    );
}

fn measure_read(name: &str, mut read: impl FnMut()) {
    let mut times = [0.0; 5];
    for seconds in &mut times {
        let start = Instant::now();
        read();
        *seconds = start.elapsed().as_secs_f64();
    }
    times.sort_by(f64::total_cmp);
    let median = times[2];
    let longest = times[4];
    println!("{name}: median {median:.3} s, longest {longest:.3} s");
    println!(
        "{name} median limit (1.000 s): {}",
        limit_status(median > 1.0)
    );
}

#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn catalog_schema_3_migration_with_250000_images() {
    let path = fresh_folder("catalog-migration-measure").join("catalog.sqlite");
    write_made_up_catalog(&path, FOLDER_COUNT);

    // Turn the catalog back into schema 2: what an existing catalog holds before the update.
    let connection = Connection::open(&path).expect("open the catalog to make it schema 2");
    connection
        .execute_batch(
            "DROP TABLE image_values;
             ALTER TABLE images DROP COLUMN orientation;
             ALTER TABLE images DROP COLUMN xmp_capture_time;
             PRAGMA user_version = 2;",
        )
        .expect("make the catalog schema 2");
    drop(connection);

    let start = Instant::now();
    let writer = Writer::start(&path).expect("start the writer, migrating 2 to 3");
    writer.close().expect("close the catalog writer");
    let seconds = start.elapsed().as_secs_f64();
    println!("Writer::start (migration 2 to 3) and close(): {seconds:.3} s");

    let connection = Connection::open(&path).expect("open the migrated catalog");
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("read the schema version");
    let rows: i64 = connection
        .query_row("SELECT count(*) FROM image_values", [], |row| row.get(0))
        .expect("count the image_values rows");
    println!("Schema version after the migration: {version}");
    println!("image_values rows: {rows}");
    assert_eq!(version, 3, "the catalog must be migrated to schema 3");
    assert!(
        rows > IMAGE_COUNT as i64,
        "every image must have values after the migration"
    );

    println!(
        "Schema 3 migration: the catalog is unavailable for {seconds:.3} s at the first start after the \
         update (no limit set; for the owner to judge)"
    );
}

/// The tab's list for the rules, with both disks connected.
fn smart_list(reader: &Reader, rules: &RuleSet) -> HitList {
    reader
        .hit_list_with_offline(&Query {
            scope: Scope::Smart(rules),
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Capture,
            descending: false,
            connected: &["volume-1".to_owned(), "volume-2".to_owned()],
            limit: None,
        })
        .expect("read the tab's list")
}

/// Gives the first of every ten images in the list the next one as its confirmed export, as
/// T670's `add_exports` does.
fn add_exports(path: &Path, list: &HitList) {
    let key = |index: usize| {
        let entry = &list.hits[index];
        let folder = &list.folders[entry.folder as usize];
        HitKey {
            volume_key: list.volumes[folder.volume as usize].volume_key.clone(),
            folder: folder.path.clone(),
            file_name: entry.file_name.clone(),
        }
    };
    let writer = Writer::start(path).expect("start the writer for the links");
    let originals: Vec<_> = (0..list.hits.len()).step_by(10).collect();
    for batch in originals.chunks(500) {
        let mut changes = Vec::with_capacity(batch.len() * 2);
        for &index in batch {
            let (original, export) = (key(index), key(index + 1));
            assert_eq!(original.folder, export.folder);
            assert_eq!(original.volume_key, export.volume_key);
            changes.push(Change::SetPreservedName {
                volume_key: export.volume_key,
                folder: export.folder,
                file_name: export.file_name.clone(),
                name: original.file_name.clone(),
            });
            changes.push(Change::SetLinks {
                volume_key: original.volume_key,
                folder: original.folder,
                file_name: original.file_name,
                links: vec![EditorLink {
                    position: 0,
                    program: "Editor".to_owned(),
                    edit_file: None,
                    edit_mtime_ns: None,
                    export_file: Some(export.file_name),
                    export_mtime_ns: Some(1),
                }],
            });
        }
        writer
            .write(changes)
            .expect("queue the links")
            .recv()
            .expect("receive the links' result")
            .expect("commit the links");
    }
    writer.close().expect("close the writer of the links");
}

/// The median and the longest of five runs, in seconds.
fn five_times(mut run: impl FnMut()) -> (f64, f64) {
    let mut times: [f64; 5] = std::array::from_fn(|_| {
        let start = Instant::now();
        run();
        start.elapsed().as_secs_f64()
    });
    times.sort_by(f64::total_cmp);
    (times[2], times[4])
}

/// The count alone and the count with its exports (ADR 0030 K-Q213, T690), with a reader kept
/// open and with one opened for each count, as the program's worker does.
#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn smart_counts_with_500000_images() {
    let path = fresh_folder("smart-count-measure").join("catalog.sqlite");
    let words = write_made_up_catalog(&path, 5000);
    let every = RuleSet::new(Match::All, vec![Rule::AnyText("DSC".to_owned())]).unwrap();
    let list = smart_list(&Reader::open(&path).unwrap(), &every);
    assert_eq!(list.hits.len(), 500_000);
    add_exports(&path, &list);
    drop(list);

    let row = |field, condition| Rule::Row(Row::new(field, condition).unwrap());
    let red = Rule::Label(LabelFilter::only(LabelChoice::Label("Red")));
    let stars = |n, condition| Rule::Rating(StarFilter::Stars(n), condition);
    let keyword = row(Field::Keywords, Condition::Is(words[0].clone()));
    let title = row(Field::Title, Condition::HasNo);
    let half = stars(3, StarCondition::AtLeast);
    let few = Rule::AnyText(format!("{} {}", words[2], words[3]));
    let sets = [
        ("Every image", every),
        ("Half", RuleSet::new(Match::All, vec![half]).unwrap()),
        ("Few", RuleSet::new(Match::All, vec![few]).unwrap()),
        (
            "Keyword",
            RuleSet::new(Match::All, vec![keyword.clone()]).unwrap(),
        ),
        (
            "Empty title",
            RuleSet::new(Match::All, vec![title]).unwrap(),
        ),
        (
            "Any of keyword and red",
            RuleSet::new(Match::Any, vec![keyword, red.clone()]).unwrap(),
        ),
        (
            "None of red and five stars",
            RuleSet::new(Match::None, vec![red, stars(5, StarCondition::Exactly)]).unwrap(),
        ),
    ];
    let reader = Reader::open(&path).unwrap();
    let mut sums = [0.0; 4];
    println!("Median/longest of five in seconds");
    for (name, rules) in &sets {
        let total = smart_list(&reader, rules).total;
        let links = reader.smart_count_with_exports(rules).unwrap().1.len();
        if *name == "Every image" {
            assert_eq!(links, 50_000);
        }
        let plain = |reader: &Reader| assert_eq!(reader.smart_count(rules).unwrap(), total);
        let exports = |reader: &Reader| {
            let (count, found) = reader.smart_count_with_exports(rules).unwrap();
            assert_eq!((count, found.len()), (total, links));
        };
        let times = [
            five_times(|| plain(&reader)),
            five_times(|| exports(&reader)),
            five_times(|| plain(&Reader::open(&path).unwrap())),
            five_times(|| exports(&Reader::open(&path).unwrap())),
        ];
        for (sum, (median, _)) in sums.iter_mut().zip(times) {
            *sum += median;
        }
        let [kept, kept_exports, opened, opened_exports] =
            times.map(|(median, longest)| format!("{median:.4}/{longest:.4}"));
        println!(
            "{name} ({total} images, {links} links): kept reader {kept}, with exports \
             {kept_exports}; opened each time {opened}, with exports {opened_exports}"
        );
    }
    println!("Sum of the medians, in the same order: {sums:.4?}");
}
