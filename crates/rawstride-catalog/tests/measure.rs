use std::{collections::HashSet, fs, io::ErrorKind, path::Path, time::Instant};

use rawstride_catalog::{Change, ImageRecord, Reader, Writer};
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
        orientation: None,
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

fn write_catalog(path: &Path, random: &mut Generator, vocabulary: &[String]) {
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

#[test]
#[ignore = "a time measurement, run by hand with --release"]
fn catalog_size_and_search_time_with_250000_images() {
    let temporary = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let folder = temporary.join("catalog-measure");
    match fs::symlink_metadata(&folder) {
        Ok(_) => {
            assert_eq!(
                folder
                    .canonicalize()
                    .expect("resolve the measurement folder"),
                temporary
                    .canonicalize()
                    .expect("resolve Cargo's temporary directory")
                    .join("catalog-measure"),
                "remove only the measurement folder",
            );
            fs::remove_dir_all(&folder).expect("remove the old measurement folder");
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => panic!("inspect the measurement folder: {error}"),
    }
    fs::create_dir_all(&folder).expect("create the measurement folder");
    let path = folder.join("catalog.sqlite");

    let mut random = Generator(0x5253_5443);
    let vocabulary = vocabulary(&mut random);
    let accented = vocabulary
        .iter()
        .filter(|word| word.contains(['å', 'ä', 'ö']))
        .count();
    println!("Vocabulary: {accented} of 1000 words contain å, ä or ö");

    write_catalog(&path, &mut random, &vocabulary);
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
}
