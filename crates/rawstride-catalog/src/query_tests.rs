use std::{collections::BTreeSet, fs, path::PathBuf};

use rawstride_core::{
    dates::{SECONDS_PER_DAY, day_number},
    filter::{Condition, ConditionKind, Field, Filter, Group, Row, Value},
    rating_filter::{self, LabelChoice, LabelFilter, STAR_CONDITIONS, STAR_FILTERS, StarFilter},
};

use crate::{
    CatalogError, Change, EditorLink, Hit, HitFlags, HitKey, HitLink, HitList, HitVolume, Hits,
    ImageRecord, LanguageField, LibrarySummary, Query, Reader, Scope, SmartExport, SortBy, Writer,
    export_location, image_values,
    query::{
        DETAILS_BY_PATH, EXPORT_BY_PATH, HIT_LIST_LINKS, LINKS_BY_ID, SMART_EXPORT_BESIDE,
        VALUE_COUNT_ROWS, VALUES_BY_ID, uncut_hit_list_sql,
    },
};

const VOLUME: &str = "test-volume";
const OTHER_VOLUME: &str = "other-volume";

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rawstride-catalog-query-{name}-{}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, changes: Vec<Change>) -> Reader {
        let path = self.0.join("catalog.sqlite");
        let writer = Writer::start(&path).unwrap();
        writer.write(changes).unwrap().recv().unwrap().unwrap();
        writer.close().unwrap();
        Reader::open(&path).unwrap()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn image(name: &str) -> ImageRecord {
    ImageRecord {
        volume_key: VOLUME.into(),
        folder: "photos".into(),
        file_name: name.into(),
        size: 100,
        mtime_ns: 200,
        sidecar_size: None,
        sidecar_mtime_ns: None,
        unreadable: false,
        file_type: None,
        stars: None,
        label: None,
        capture_time: None,
        xmp_capture_time: None,
        orientation: None,
        camera: None,
        lens: None,
        focal_length: None,
        aperture: None,
        exposure_time: None,
        iso: None,
        title: None,
        headline: None,
        description: None,
        copyright_notice: None,
        city: None,
        country: None,
        location: None,
        latitude: None,
        longitude: None,
        keywords: Vec::new(),
        person_shown: Vec::new(),
        creators: Vec::new(),
        other_languages: Vec::new(),
    }
}

fn full_image(name: &str, text: &str, n: f64, seconds: i64) -> ImageRecord {
    ImageRecord {
        file_type: Some("RAW".into()),
        camera: Some(text.into()),
        lens: Some(text.into()),
        focal_length: Some(n),
        aperture: Some(n),
        exposure_time: Some(n),
        iso: Some(n),
        capture_time: Some(seconds),
        title: Some(text.into()),
        headline: Some(text.into()),
        description: Some(text.into()),
        copyright_notice: Some(text.into()),
        city: Some(text.into()),
        country: Some(text.into()),
        location: Some(text.into()),
        keywords: vec![text.into()],
        person_shown: vec![text.into()],
        creators: vec![text.into()],
        ..image(name)
    }
}

fn common_images() -> Vec<ImageRecord> {
    vec![
        ImageRecord {
            stars: Some(1),
            label: Some("Red".into()),
            orientation: Some(6),
            xmp_capture_time: Some("2026:12:07 10:11:12".into()),
            other_languages: vec![
                (LanguageField::Title, "Vinterljus".into()),
                (LanguageField::Description, "Other description".into()),
                (LanguageField::CopyrightNotice, "Other copyright".into()),
            ],
            keywords: vec!["ÅSA".into(), "Night".into()],
            ..full_image("ÅSA.RAW", "ÅSA", 10.0, 100)
        },
        ImageRecord {
            stars: Some(3),
            label: Some("Purple".into()),
            folder: "elsewhere".into(),
            keywords: vec![" åsa ".into(), " åsa".into(), " åsa".into()],
            ..full_image("åsa.raw", "åsa", 12.0, 102)
        },
        ImageRecord {
            stars: Some(5),
            label: Some("Orange".into()),
            ..full_image("asa.raw", "asa", 14.0, 104)
        },
        ImageRecord {
            stars: Some(-1),
            label: Some("Red".into()),
            ..full_image("ridge.jpg", "Ridge", 11.0, 101)
        },
        ImageRecord {
            label: Some("Purple".into()),
            file_type: Some("JPEG".into()),
            ..full_image("coast.jpg", "Coast", 13.0, 103)
        },
        ImageRecord {
            stars: Some(3),
            ..full_image("lake.tif", "Lake", 9.0, 99)
        },
        ImageRecord {
            stars: Some(1),
            ..full_image("oak.tif", "Oak", 15.0, 105)
        },
        ImageRecord {
            file_type: Some("TIFF".into()),
            ..image("slope.tif")
        },
        ImageRecord {
            file_type: Some("DNG".into()),
            ..image("field.dng")
        },
        ImageRecord {
            camera: Some(" \t ".into()),
            aperture: Some(f64::INFINITY),
            ..image("wave.raw")
        },
        ImageRecord {
            unreadable: true,
            ..image("unreadable.raw")
        },
        // The writer also accepts unreadable records with metadata. Query by name only.
        ImageRecord {
            unreadable: true,
            ..full_image("unknown.raw", "Buried", 12.0, 102)
        },
    ]
}

fn search(reader: &Reader, filter: &Filter, rating: &rating_filter::Filter) -> Hits {
    reader
        .query(&Query {
            scope: Scope::Search,
            filter,
            rating,
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: None,
        })
        .unwrap()
}

#[test]
fn hits_report_positions_only_for_complete_pairs_and_keep_unreadable_flags() {
    let directory = TestDir::new("hit-positions");
    let cases = [
        ("a-position.jpg", Some(-33.5), Some(151.25), false),
        ("b-absent.jpg", None, None, false),
        ("c-latitude.jpg", Some(-33.5), None, false),
        ("d-longitude.jpg", None, Some(151.25), false),
        ("e-unreadable.jpg", None, None, true),
        ("f-unreadable-position.jpg", Some(0.0), Some(0.0), true),
    ];
    let reader = directory.write(
        cases
            .into_iter()
            .map(|(name, latitude, longitude, unreadable)| {
                Change::Upsert(ImageRecord {
                    latitude,
                    longitude,
                    unreadable,
                    ..image(name)
                })
            })
            .collect(),
    );
    let hits = search(
        &reader,
        &Filter::default(),
        &rating_filter::Filter::default(),
    );
    let actual: Vec<_> = hits
        .hits
        .iter()
        .map(|hit| (hit.file_name.as_str(), hit.position, hit.unreadable))
        .collect();
    assert_eq!(
        actual,
        [
            ("a-position.jpg", Some((-33.5, 151.25)), false),
            ("b-absent.jpg", None, false),
            ("c-latitude.jpg", None, false),
            ("d-longitude.jpg", None, false),
            ("e-unreadable.jpg", None, true),
            ("f-unreadable-position.jpg", Some((0.0, 0.0)), true),
        ]
    );
}

fn condition_cases(field: Field, kind: ConditionKind) -> Vec<Condition> {
    use ConditionKind::*;
    let words = match field {
        Field::FileName => &["ÅSA.RAW", "åsa.raw", "asa.raw", ".raw", "a", "å", "unknown"][..],
        Field::FileType => &["RAW", "jpeg", "TIFF", "DNG"][..],
        Field::Title => &[
            "ÅSA",
            "åsa",
            "asa",
            "ridge",
            "vinterljus",
            "int",
            "a",
            "å",
            "buried",
        ][..],
        Field::Keywords => &["ÅSA", "åsa", "asa", "night", "igh", "a", "å", "buried"][..],
        _ => &["ÅSA", "åsa", "asa", "ridge", "idg", "a", "å", "buried"][..],
    };
    let offset = if field == Field::CaptureDate {
        90.0
    } else {
        0.0
    };
    match kind {
        Contains | Is | IsNot => words
            .iter()
            .copied()
            .chain(["absent"])
            .map(|text| match kind {
                Contains => Condition::Contains(text.into()),
                Is => Condition::Is(text.into()),
                _ => Condition::IsNot(text.into()),
            })
            .collect(),
        OneOf => words
            .iter()
            .map(|text| Condition::OneOf(vec![(*text).into()]))
            .chain([
                Condition::OneOf(vec![words[0].into(), " ".into(), words[2].into()]),
                Condition::OneOf(vec!["absent".into()]),
            ])
            .collect(),
        AtLeast | AtMost => [10.0, 11.5, 12.0, 14.0]
            .into_iter()
            .map(|n| {
                if kind == AtLeast {
                    Condition::AtLeast(n + offset)
                } else {
                    Condition::AtMost(n + offset)
                }
            })
            .collect(),
        Between => [(10.0, 14.0), (12.0, 12.0), (13.5, 10.5)]
            .into_iter()
            .map(|(a, b)| Condition::Between(a + offset, b + offset))
            .collect(),
        IsEmpty => vec![Condition::HasNo],
    }
}

#[test]
fn sql_and_rust_agree_on_the_common_filter_cases() {
    let directory = TestDir::new("common");
    let records = common_images();
    let reader = directory.write(records.iter().cloned().map(Change::Upsert).collect());
    let records: Vec<_> = records
        .iter()
        .map(|record| {
            reader
                .image(&record.volume_key, &record.folder, &record.file_name)
                .unwrap()
                .unwrap()
        })
        .collect();
    let assert_matches = |filter: &Filter, rating: &rating_filter::Filter| {
        let expected: BTreeSet<_> = records
            .iter()
            .filter(|record| {
                filter.matches(&image_values(record))
                    && rating_filter::matches(rating, record.stars, record.label.as_deref())
            })
            .map(|record| (record.folder.as_str(), record.file_name.as_str()))
            .collect();
        let got = search(&reader, filter, rating);
        let pairs = got
            .hits
            .iter()
            .map(|hit| (hit.folder.as_str(), hit.file_name.as_str()))
            .collect();
        assert_eq!(expected, pairs, "{filter:?}, {rating:?}");
        assert_eq!(
            got.hits.len(),
            expected.len(),
            "duplicate hit with {filter:?}, {rating:?}"
        );
        assert_eq!((got.not_connected, got.missing), (0, 0));
    };

    let all_ratings = rating_filter::Filter::default();
    for field in Field::ALL {
        for &kind in field.kinds() {
            for condition in condition_cases(field, kind) {
                let mut filter = Filter::default();
                filter.push(Row::new(field, condition).unwrap());
                assert_matches(&filter, &all_ratings);
            }
        }
    }
    for text in [
        "",
        " \t ",
        "a",
        "å",
        "as",
        "ås",
        "asa",
        "ÅSA",
        "idge",
        "raw night",
        "raw å",
        "vinterljus",
        "absent",
        "buried",
        "UNKNOWN",
    ] {
        let mut filter = Filter::default();
        filter.set_search(text);
        assert_matches(&filter, &all_ratings);
    }
    let red = LabelChoice::Label("Red");
    let purple = LabelChoice::Label("Purple");
    let no_label = LabelChoice::NoLabel;
    for choices in [
        &[][..],
        &[red],
        &[purple],
        &[red, purple],
        &[no_label],
        &[red, no_label],
    ] {
        let mut label = LabelFilter::all();
        for &choice in choices {
            label.toggle(choice);
        }
        for stars in STAR_FILTERS
            .into_iter()
            .chain([StarFilter::Stars(0), StarFilter::Stars(6)])
        {
            for condition in STAR_CONDITIONS {
                assert_matches(
                    &Filter::default(),
                    &rating_filter::Filter {
                        stars,
                        condition,
                        label,
                    },
                );
            }
        }
    }
}

#[test]
fn query_values_match_the_read_record_and_keep_written_text() {
    use Field::*;
    let records = common_images();
    let mut full = records[0].clone();
    full.iso = Some(f64::INFINITY);
    full.location = Some(" ".into());
    let values = image_values(&full);
    for group in [Group::Exif, Group::Iptc] {
        assert!(values.is_read(group));
    }
    let texts = |texts: &[&str]| Value::List(texts.iter().map(|text| (*text).into()).collect());
    for (field, expected) in [
        (FileType, Value::Text("RAW".into())),
        (Camera, Value::Text("ÅSA".into())),
        (Lens, Value::Text("ÅSA".into())),
        (FocalLength, Value::Number(10.0)),
        (Aperture, Value::Number(10.0)),
        (ExposureTime, Value::Number(10.0)),
        (CaptureDate, Value::Date(100)),
        (Title, texts(&["ÅSA", "Vinterljus"])),
        (Headline, Value::Text("ÅSA".into())),
        (Description, texts(&["ÅSA", "Other description"])),
        (Keywords, texts(&["Night", "ÅSA"])),
        (PersonShown, texts(&["ÅSA"])),
        (Creator, texts(&["ÅSA"])),
        (CopyrightNotice, texts(&["ÅSA", "Other copyright"])),
        (City, Value::Text("ÅSA".into())),
        (Country, Value::Text("ÅSA".into())),
    ] {
        assert_eq!(values.value(field), Some(&expected), "{field:?}");
    }
    assert_eq!(values.value(Iso), None);
    assert_eq!(values.value(Location), None);
    let complete = image_values(&records[0]);
    assert_eq!(complete.value(Iso), Some(&Value::Number(10.0)));
    assert_eq!(complete.value(Location), Some(&Value::Text("ÅSA".into())));
    for record in records.iter().filter(|record| record.unreadable) {
        let unreadable = image_values(record);
        assert!(unreadable.is_read(Group::Exif) && unreadable.is_read(Group::Iptc));
        assert!(
            Field::ALL
                .into_iter()
                .all(|field| unreadable.value(field).is_none())
        );
    }

    let directory = TestDir::new("values");
    let reader = directory.write(records.into_iter().map(Change::Upsert).collect());
    let got = search(
        &reader,
        &Filter::default(),
        &rating_filter::Filter::default(),
    );
    assert_eq!(got.hits.len(), 12);
    for hit in got.hits {
        let record = reader
            .image(&hit.volume_key, &hit.folder, &hit.file_name)
            .unwrap()
            .unwrap();
        assert_eq!(hit.values, image_values(&record), "{}", hit.file_name);
        assert_eq!(hit.stars, record.stars);
        assert_eq!(hit.label, record.label);
        assert_eq!(hit.orientation, record.orientation);
        assert_eq!(hit.xmp_capture_time, record.xmp_capture_time);
    }
}

#[test]
fn limited_query_values_match_the_read_records_in_name_order() {
    let directory = TestDir::new("limited-record-values");
    let reader = directory.write(common_images().into_iter().map(Change::Upsert).collect());
    let ascending = [
        "asa.raw",
        "coast.jpg",
        "field.dng",
        "lake.tif",
        "oak.tif",
        "ridge.jpg",
        "slope.tif",
        "unknown.raw",
        "unreadable.raw",
        "wave.raw",
        "åsa.raw",
        "ÅSA.RAW",
    ];
    let descending = ["åsa.raw", "unknown.raw", "oak.tif", "coast.jpg", "asa.raw"];
    let capped_ascending: Vec<_> = ascending
        .into_iter()
        .filter(|&name| name != "wave.raw")
        .collect();
    for (reverse, limit, expected) in [
        (false, 12, ascending.as_slice()),
        (false, 11, capped_ascending.as_slice()),
        (true, 5, descending.as_slice()),
    ] {
        let got = reader
            .query(&Query {
                scope: Scope::Search,
                filter: &Filter::default(),
                rating: &rating_filter::Filter::default(),
                sort: SortBy::Name,
                descending: reverse,
                connected: &[VOLUME.into()],
                limit: Some(limit),
            })
            .unwrap();
        let names: Vec<_> = got.hits.iter().map(|hit| hit.file_name.as_str()).collect();
        assert_eq!(names, expected);
        for hit in got.hits {
            let record = reader
                .image(&hit.volume_key, &hit.folder, &hit.file_name)
                .unwrap()
                .unwrap();
            assert_eq!(hit.values, image_values(&record), "{}", hit.file_name);
            assert_eq!(hit.stars, record.stars);
            assert_eq!(hit.label, record.label);
            assert_eq!(hit.orientation, record.orientation);
            assert_eq!(hit.xmp_capture_time, record.xmp_capture_time);
        }
    }
}

#[test]
fn values_by_id_use_the_primary_key_without_a_temporary_sort() {
    let directory = TestDir::new("values-by-id-plan");
    let reader = directory.write(vec![Change::Upsert(image("plan.raw"))]);
    let mut statement = reader
        .connection
        .prepare(&format!("EXPLAIN QUERY PLAN {VALUES_BY_ID}"))
        .unwrap();
    let plan = statement
        .query_map([1_i64], |row| row.get::<_, String>(3))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    for line in &plan {
        println!("{line}");
    }
    assert!(
        plan.iter()
            .any(|line| line.starts_with("SEARCH image_values USING PRIMARY KEY (image_id=?)")),
        "{plan:?}"
    );
    assert!(
        plan.iter().all(|line| !line.contains("USE TEMP B-TREE")),
        "{plan:?}"
    );
}

#[test]
fn export_location_resolves_relative_windows_paths() {
    for (folder, export, expected_folder) in [
        ("photos", "IMG_1.jpg", "photos"),
        ("photos", r"Exports\IMG_1.jpg", r"photos\Exports"),
        (
            "photos",
            r"Exports\Finished\IMG_1.jpg",
            r"photos\Exports\Finished",
        ),
        ("", r"Exports\IMG_1.jpg", "Exports"),
        ("", "IMG_1.jpg", ""),
    ] {
        assert_eq!(
            export_location(folder, export),
            (expected_folder.to_owned(), "IMG_1.jpg")
        );
    }
}

fn set_links(record: &ImageRecord, links: Vec<EditorLink>) -> Change {
    Change::SetLinks {
        volume_key: record.volume_key.clone(),
        folder: record.folder.clone(),
        file_name: record.file_name.clone(),
        links,
    }
}

fn set_preserved_name(record: &ImageRecord, name: &str) -> Change {
    Change::SetPreservedName {
        volume_key: record.volume_key.clone(),
        folder: record.folder.clone(),
        file_name: record.file_name.clone(),
        name: name.into(),
    }
}

fn export_link(position: u16, export_file: &str) -> EditorLink {
    EditorLink {
        position,
        program: "editor".into(),
        edit_file: None,
        edit_mtime_ns: None,
        export_file: Some(export_file.into()),
        export_mtime_ns: None,
    }
}

#[test]
fn query_keeps_ordered_editor_links_with_and_without_a_limit_and_offline() {
    let directory = TestDir::new("editor-links");
    let mut original = image("IMG_1.ARW");
    original.capture_time = Some(100);
    let export = image("IMG_1_DxO.jpg");
    let mut other_volume_export = export.clone();
    other_volume_export.volume_key = OTHER_VOLUME.into();
    let first = EditorLink {
        position: 0,
        program: "editor-a".into(),
        edit_file: Some("IMG_1.edit".into()),
        edit_mtime_ns: Some(111),
        export_file: Some(export.file_name.clone()),
        export_mtime_ns: Some(222),
    };
    let second = EditorLink {
        position: 2,
        program: "editor-b".into(),
        edit_file: Some(r"Edits\IMG_1.edit".into()),
        edit_mtime_ns: Some(333),
        export_file: None,
        export_mtime_ns: None,
    };
    let reader = directory.write(vec![
        Change::Upsert(original.clone()),
        Change::Upsert(export.clone()),
        Change::Upsert(other_volume_export.clone()),
        set_links(&original, vec![second.clone(), first.clone()]),
        set_preserved_name(&export, &original.file_name),
        set_preserved_name(&other_volume_export, "OTHER.ARW"),
    ]);
    let expected = [
        HitLink {
            link: first,
            export_preserved: Some(original.file_name.clone()),
        },
        HitLink {
            link: second,
            export_preserved: None,
        },
    ];
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let all = reader.query(&query).unwrap();
    assert_eq!(hit_names(&all), [original.file_name, export.file_name]);
    assert_eq!(all.hits[0].links, expected);
    assert!(all.hits[1].links.is_empty());

    let limit = Some(1);
    let limited = reader.query(&Query { limit, ..query }).unwrap();
    assert_eq!(limited.total, all.total);
    assert_eq!(hit_names(&limited), [all.hits[0].file_name.as_str()]);
    assert_eq!(limited.hits[0].links, expected);

    let offline = reader
        .query_with_offline(&Query {
            connected: &[OTHER_VOLUME.into()],
            limit,
            ..query
        })
        .unwrap();
    assert_eq!(hit_names(&offline), [all.hits[0].file_name.as_str()]);
    assert!(!offline.hits[0].connected);
    assert_eq!(offline.hits[0].links, expected);
}

#[test]
fn unreadable_hit_keeps_links_with_the_exports_stored_values() {
    let directory = TestDir::new("editor-link-export-values");
    let mut original = image("IMG_1.ARW");
    original.unreadable = true;
    let exports = [
        (
            r"Exports\Absent.jpg",
            Some((r"photos\Exports", "Absent.jpg", Some(""), false)),
            Some(""),
        ),
        (
            r"Exports\Unknown.jpg",
            Some((r"photos\Exports", "Unknown.jpg", None, false)),
            None,
        ),
        ("Uncatalogued.png", None, None),
        (
            "Missing.jpg",
            Some(("photos", "Missing.jpg", Some("IMG_1.ARW"), true)),
            None,
        ),
        (
            r"Exports\Finished\IMG_1.jpg",
            Some((
                r"photos\Exports\Finished",
                "IMG_1.jpg",
                Some("IMG_1.ARW"),
                false,
            )),
            Some("IMG_1.ARW"),
        ),
        (r"exports\Absent.jpg", None, None),
    ];
    let mut changes = vec![Change::Upsert(original.clone())];
    let mut expected = Vec::new();
    for (position, (path, record, value)) in exports.into_iter().enumerate() {
        if let Some((folder, file_name, stored, missing)) = record {
            let mut export = image(file_name);
            export.folder = folder.into();
            changes.push(Change::Upsert(export.clone()));
            if let Some(stored) = stored {
                changes.push(set_preserved_name(&export, stored));
            }
            if missing {
                changes.push(mark_missing(&export));
            }
        }
        expected.push(HitLink {
            link: export_link(position.try_into().unwrap(), path),
            export_preserved: value.map(str::to_owned),
        });
    }
    changes.push(set_links(
        &original,
        expected
            .iter()
            .map(|hit_link| hit_link.link.clone())
            .collect(),
    ));
    let reader = directory.write(changes);
    let hits = reader
        .query(&Query {
            scope: Scope::Unreadable,
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: Some(10),
        })
        .unwrap();
    assert_eq!(hit_names(&hits), ["IMG_1.ARW"]);
    assert_eq!(hits.hits[0].links, expected);
}

#[test]
fn query_finds_an_export_in_a_subfolder_of_the_volume_root() {
    let directory = TestDir::new("root-editor-export");
    let mut original = image("IMG_1.ARW");
    original.folder.clear();
    let mut export = image("IMG_1.jpg");
    export.folder = "Exports".into();
    let link = export_link(0, r"Exports\IMG_1.jpg");
    let reader = directory.write(vec![
        Change::Upsert(original.clone()),
        Change::Upsert(export.clone()),
        set_links(&original, vec![link.clone()]),
        set_preserved_name(&export, &original.file_name),
    ]);
    let hits = search(
        &reader,
        &Filter::default(),
        &rating_filter::Filter::default(),
    );
    let original = hits.hits.iter().find(|hit| hit.folder.is_empty()).unwrap();
    assert_eq!(
        original.links,
        [HitLink {
            link,
            export_preserved: Some("IMG_1.ARW".into()),
        }]
    );
}

#[test]
fn missing_hit_has_no_editor_links() {
    let directory = TestDir::new("missing-editor-original");
    let original = image("IMG_1.ARW");
    let reader = directory.write(vec![
        Change::Upsert(original.clone()),
        set_links(&original, vec![export_link(0, "IMG_1.jpg")]),
        mark_missing(&original),
    ]);
    for limit in [None, Some(10)] {
        let hits = reader
            .query(&Query {
                scope: Scope::Missing,
                filter: &Filter::default(),
                rating: &rating_filter::Filter::default(),
                sort: SortBy::Name,
                descending: false,
                connected: &[VOLUME.into()],
                limit,
            })
            .unwrap();
        assert_eq!(hit_names(&hits), ["IMG_1.ARW"]);
        assert!(hits.hits[0].links.is_empty());
    }
}

#[test]
fn editor_links_and_exports_use_their_indexes_without_a_temporary_sort() {
    let directory = TestDir::new("editor-links-plan");
    let reader = directory.write(vec![Change::Upsert(image("plan.raw"))]);
    for (sql, params, expected) in [
        (
            LINKS_BY_ID,
            rusqlite::params![1_i64],
            &["SEARCH editor_links USING PRIMARY KEY (image_id=?)"][..],
        ),
        (
            EXPORT_BY_PATH,
            rusqlite::params![1_i64, "photos", "plan.raw"],
            &[
                "SEARCH f USING COVERING INDEX sqlite_autoindex_folders_1 (volume_id=? AND path=?)",
                "SEARCH i USING INDEX sqlite_autoindex_images_1 (folder_id=? AND file_name=?)",
            ][..],
        ),
    ] {
        let mut statement = reader
            .connection
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        let plan = statement
            .query_map(params, |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        for expected in expected {
            assert!(
                plan.iter().any(|line| line.starts_with(expected)),
                "{plan:?}"
            );
        }
        assert!(
            plan.iter()
                .all(|line| !line.contains("SCAN") && !line.contains("USE TEMP B-TREE")),
            "{plan:?}"
        );
    }
}

#[test]
fn query_counts_only_omitted_matches_and_leaves_missing_offline_images_out() {
    let directory = TestDir::new("omitted");
    let mut changes = Vec::new();
    for (volume, name, missing, city, stars) in [
        (VOLUME, "keep.raw", false, "Lund", 3),
        (VOLUME, "keep-missing.raw", true, "Lund", 3),
        (OTHER_VOLUME, "keep-other.raw", false, "Lund", 3),
        (OTHER_VOLUME, "keep-other-missing.raw", true, "Lund", 3),
        (OTHER_VOLUME, "skip-search.raw", true, "Lund", 3),
        (VOLUME, "keep-wrong-city.raw", true, "Umeå", 3),
        (OTHER_VOLUME, "keep-wrong-stars.raw", true, "Lund", 1),
    ] {
        let record = ImageRecord {
            volume_key: volume.into(),
            city: Some(city.into()),
            stars: Some(stars),
            ..image(name)
        };
        if missing {
            changes.push(Change::Upsert(record.clone()));
            changes.push(Change::SetMissing {
                volume_key: record.volume_key,
                folder: record.folder,
                file_name: record.file_name,
                missing: true,
            });
        } else {
            changes.push(Change::Upsert(record));
        }
    }
    let reader = directory.write(changes);
    let mut filter = Filter::default();
    filter.set_search("keep");
    filter.push(Row::new(Field::City, Condition::Is("Lund".into())).unwrap());
    filter.push(Row::new(Field::FileName, Condition::IsNot("wrong.raw".into())).unwrap());
    let rating = rating_filter::Filter {
        stars: StarFilter::Stars(3),
        ..Default::default()
    };
    let got = search(&reader, &filter, &rating);
    assert_eq!((got.not_connected, got.missing), (1, 1));
    assert_eq!(
        got.hits
            .iter()
            .map(|hit| hit.file_name.as_str())
            .collect::<Vec<_>>(),
        ["keep.raw"]
    );
    let got = reader
        .query(&Query {
            scope: Scope::Search,
            filter: &filter,
            rating: &rating,
            sort: SortBy::Name,
            descending: false,
            connected: &[],
            limit: None,
        })
        .unwrap();
    assert_eq!((got.not_connected, got.missing), (2, 0));
    assert!(got.hits.is_empty());
}

#[test]
fn each_sql_sort_orders_keys_in_both_directions_with_fixed_ties() {
    let rows = [
        ("A", VOLUME, "IMG.CR2", Some(20), 20, Some(3), Some("Red")),
        (
            "A",
            OTHER_VOLUME,
            "IMG.CR2",
            Some(20),
            20,
            Some(3),
            Some("Red"),
        ),
        (
            "B",
            OTHER_VOLUME,
            "IMG.CR2",
            Some(20),
            20,
            Some(3),
            Some("Red"),
        ),
        (
            "A",
            OTHER_VOLUME,
            "img.arw",
            Some(10),
            30,
            Some(3),
            Some("Purple"),
        ),
        ("A", OTHER_VOLUME, "bare", None, 10, None, None),
        (
            "A",
            OTHER_VOLUME,
            "a.CR2",
            Some(20),
            20,
            Some(3),
            Some("Red"),
        ),
        (
            "A",
            OTHER_VOLUME,
            "orange.ARW",
            Some(20),
            20,
            Some(3),
            Some("Orange"),
        ),
        ("A", OTHER_VOLUME, "zero.jpg", Some(10), 10, Some(3), None),
        (
            "A",
            OTHER_VOLUME,
            "label.jpg",
            None,
            10,
            None,
            Some("Purple"),
        ),
        (
            "A",
            OTHER_VOLUME,
            "reject.jpg",
            Some(10),
            10,
            Some(-1),
            Some("Blue"),
        ),
        ("B", OTHER_VOLUME, "a.jpg", Some(10), 10, Some(3), None),
    ];
    let directory = TestDir::new("sort");
    let reader = directory.write(
        rows.iter()
            .rev()
            .map(|&(folder, volume, name, capture, modified, stars, label)| {
                Change::Upsert(ImageRecord {
                    folder: folder.into(),
                    volume_key: volume.into(),
                    capture_time: capture,
                    mtime_ns: modified,
                    stars,
                    label: label.map(str::to_owned),
                    ..image(name)
                })
            })
            .collect(),
    );
    for (sort, ascending, descending) in [
        (
            SortBy::Name,
            [5, 10, 4, 3, 1, 0, 2, 8, 6, 9, 7],
            [7, 9, 6, 8, 1, 0, 2, 3, 4, 10, 5],
        ),
        (
            SortBy::Capture,
            [3, 9, 7, 10, 5, 1, 0, 6, 2, 4, 8],
            [5, 1, 0, 6, 2, 3, 9, 7, 10, 4, 8],
        ),
        (
            SortBy::Modified,
            [4, 8, 9, 7, 10, 5, 1, 0, 6, 2, 3],
            [3, 5, 1, 0, 6, 2, 4, 8, 9, 7, 10],
        ),
        (
            SortBy::Type,
            [4, 3, 6, 5, 1, 0, 2, 10, 8, 9, 7],
            [10, 8, 9, 7, 5, 1, 0, 2, 3, 6, 4],
        ),
        (
            SortBy::Rating,
            [9, 8, 7, 10, 6, 3, 5, 1, 0, 2, 4],
            [5, 1, 0, 2, 3, 6, 7, 10, 8, 9, 4],
        ),
    ] {
        for (descending, expected) in [(false, ascending), (true, descending)] {
            let got = reader
                .query(&Query {
                    scope: Scope::Search,
                    filter: &Filter::default(),
                    rating: &rating_filter::Filter::default(),
                    sort,
                    descending,
                    connected: &[VOLUME.into(), OTHER_VOLUME.into()],
                    limit: None,
                })
                .unwrap();
            let identities: Vec<_> = got
                .hits
                .iter()
                .map(|hit| {
                    (
                        hit.folder.as_str(),
                        hit.volume_key.as_str(),
                        hit.file_name.as_str(),
                    )
                })
                .collect();
            assert_eq!(
                identities,
                expected.map(|index| {
                    let (folder, volume, name, ..) = rows[index];
                    (folder, volume, name)
                }),
                "{sort:?}, descending {descending}"
            );
        }
    }
}

#[test]
fn limited_query_keeps_the_first_hits_even_when_the_sort_key_ties() {
    let rows = [
        ("A", VOLUME, "IMG.CR2", Some(20), 20, Some(3), Some("Red")),
        (
            "A",
            OTHER_VOLUME,
            "IMG.CR2",
            Some(20),
            20,
            Some(3),
            Some("Red"),
        ),
        (
            "B",
            OTHER_VOLUME,
            "IMG.CR2",
            Some(20),
            20,
            Some(3),
            Some("Red"),
        ),
        (
            "A",
            OTHER_VOLUME,
            "img.arw",
            Some(10),
            30,
            Some(3),
            Some("Purple"),
        ),
        ("A", OTHER_VOLUME, "bare", None, 10, None, None),
        (
            "A",
            OTHER_VOLUME,
            "a.CR2",
            Some(20),
            20,
            Some(3),
            Some("Red"),
        ),
        (
            "A",
            OTHER_VOLUME,
            "orange.ARW",
            Some(20),
            20,
            Some(3),
            Some("Orange"),
        ),
        ("A", OTHER_VOLUME, "zero.jpg", Some(10), 10, Some(3), None),
        (
            "A",
            OTHER_VOLUME,
            "label.jpg",
            None,
            10,
            None,
            Some("Purple"),
        ),
        (
            "A",
            OTHER_VOLUME,
            "reject.jpg",
            Some(10),
            10,
            Some(-1),
            Some("Blue"),
        ),
        ("B", OTHER_VOLUME, "a.jpg", Some(10), 10, Some(3), None),
    ];
    let directory = TestDir::new("limited-sort");
    let reader = directory.write(
        rows.iter()
            .rev()
            .map(|&(folder, volume, name, capture, modified, stars, label)| {
                Change::Upsert(ImageRecord {
                    folder: folder.into(),
                    volume_key: volume.into(),
                    capture_time: capture,
                    mtime_ns: modified,
                    stars,
                    label: label.map(str::to_owned),
                    ..image(name)
                })
            })
            .collect(),
    );
    fn identities(hits: &[crate::Hit]) -> Vec<(&str, &str, &str)> {
        hits.iter()
            .map(|hit| {
                (
                    hit.folder.as_str(),
                    hit.volume_key.as_str(),
                    hit.file_name.as_str(),
                )
            })
            .collect()
    }

    // The capture order decides membership, including at a tie across the cut.
    let newest = reader
        .query(&Query {
            scope: Scope::Search,
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Capture,
            descending: true,
            connected: &[VOLUME.into(), OTHER_VOLUME.into()],
            limit: None,
        })
        .unwrap();
    let newest = identities(&newest.hits);
    for (sort, ascending, descending) in [
        (SortBy::Name, 5, 6),
        (SortBy::Capture, 3, 2),
        (SortBy::Modified, 4, 3),
        (SortBy::Type, 2, 1),
        (SortBy::Rating, 8, 7),
    ] {
        for (descending, limit) in [(false, ascending), (true, descending)] {
            let query = Query {
                scope: Scope::Search,
                filter: &Filter::default(),
                rating: &rating_filter::Filter::default(),
                sort,
                descending,
                connected: &[VOLUME.into(), OTHER_VOLUME.into()],
                limit: None,
            };
            let all = reader.query(&query).unwrap();
            let expected: Vec<_> = identities(&all.hits)
                .into_iter()
                .filter(|identity| newest[..limit].contains(identity))
                .collect();
            let limited = reader
                .query(&Query {
                    limit: Some(limit),
                    ..query
                })
                .unwrap();
            assert_eq!(
                identities(&limited.hits),
                expected,
                "{sort:?}, descending {descending}"
            );
        }
    }
}

#[test]
fn limited_query_preserves_values_rating_and_orientation() {
    let directory = TestDir::new("limited-values");
    let reader = directory.write(
        [
            ("c.raw", "Forest", 2, "Green", 3),
            ("b.raw", "River", 4, "Blue", 8),
            ("a.raw", "Coast", 5, "Red", 6),
        ]
        .into_iter()
        .map(|(name, text, stars, label, orientation)| {
            Change::Upsert(ImageRecord {
                stars: Some(stars),
                label: Some(label.into()),
                orientation: Some(orientation),
                ..full_image(name, text, 10.0, 100)
            })
        })
        .collect(),
    );
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let all = reader.query(&query).unwrap();
    let limited = reader
        .query(&Query {
            limit: Some(2),
            ..query
        })
        .unwrap();
    assert_eq!(all.hits.len(), 3);
    assert_eq!(limited.hits.len(), 2);
    for (hit, expected) in limited.hits.iter().zip(&all.hits) {
        assert_eq!(hit.file_name, expected.file_name);
        assert!(hit.values.value(Field::Keywords).is_some());
        assert!(hit.values.value(Field::Title).is_some());
        assert_eq!(hit.values, expected.values);
        assert_eq!(hit.stars, expected.stars);
        assert_eq!(hit.label, expected.label);
        assert_eq!(hit.orientation, expected.orientation);
    }
}

#[test]
fn query_counts_all_matches_and_omissions_at_every_limit() {
    let directory = TestDir::new("limited-counts");
    let missing = image("match-missing.raw");
    let reader = directory.write(vec![
        Change::Upsert(image("match-a.raw")),
        Change::Upsert(image("match-b.raw")),
        Change::Upsert(image("match-c.raw")),
        Change::Upsert(image("unrelated.raw")),
        Change::Upsert(ImageRecord {
            volume_key: OTHER_VOLUME.into(),
            ..image("match-offline.raw")
        }),
        Change::Upsert(missing.clone()),
        Change::SetMissing {
            volume_key: missing.volume_key,
            folder: missing.folder,
            file_name: missing.file_name,
            missing: true,
        },
    ]);
    let mut filter = Filter::default();
    filter.set_search("match");
    let query = Query {
        scope: Scope::Search,
        filter: &filter,
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let all = reader.query(&query).unwrap();
    assert_eq!(all.hits.len(), 3);
    assert_eq!(all.total, 3);
    assert_eq!((all.not_connected, all.missing), (1, 1));
    for limit in [1, 0] {
        let limited = reader
            .query(&Query {
                limit: Some(limit),
                ..query
            })
            .unwrap();
        assert_eq!(limited.hits.len(), limit);
        assert_eq!(limited.total, all.total);
        assert_eq!(limited.not_connected, all.not_connected);
        assert_eq!(limited.missing, all.missing);
    }
}

#[test]
fn a_limit_above_the_hit_count_returns_every_hit() {
    let directory = TestDir::new("large-limit");
    let reader = directory.write(vec![
        Change::Upsert(image("b.raw")),
        Change::Upsert(image("a.raw")),
    ]);
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let all = reader.query(&query).unwrap();
    assert_eq!(all.hits.len(), 2);
    for limit in [3, usize::MAX] {
        let limited = reader
            .query(&Query {
                limit: Some(limit),
                ..query
            })
            .unwrap();
        assert_eq!(limited.hits.len(), all.hits.len());
        assert_eq!(limited.total, all.total);
        for (hit, expected) in limited.hits.iter().zip(&all.hits) {
            assert_eq!(hit.file_name, expected.file_name);
        }
    }
}

fn mark_missing(record: &ImageRecord) -> Change {
    Change::SetMissing {
        volume_key: record.volume_key.clone(),
        folder: record.folder.clone(),
        file_name: record.file_name.clone(),
        missing: true,
    }
}

#[test]
fn disconnected_missing_images_are_not_unconnected_hits_outside_missing_scope() {
    let directory = TestDir::new("disconnected-missing");
    let missing = ImageRecord {
        volume_key: OTHER_VOLUME.into(),
        ..image("missing.raw")
    };
    let present = ImageRecord {
        volume_key: OTHER_VOLUME.into(),
        ..image("present.raw")
    };
    let reader = directory.write(vec![
        Change::Upsert(missing.clone()),
        mark_missing(&missing),
        Change::Upsert(present),
    ]);
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let all = reader.query(&query).unwrap();
    assert_eq!(all.not_connected, 1);
    let missing = reader
        .query(&Query {
            scope: Scope::Missing,
            ..query
        })
        .unwrap();
    assert_eq!(missing.not_connected, 1);
}

#[test]
fn disconnected_missing_undated_image_is_not_an_undated_hit() {
    let directory = TestDir::new("disconnected-missing-undated");
    let missing = ImageRecord {
        volume_key: OTHER_VOLUME.into(),
        ..image("missing-undated.raw")
    };
    let reader = directory.write(vec![
        Change::Upsert(missing.clone()),
        mark_missing(&missing),
    ]);
    let undated = reader
        .query(&Query {
            scope: Scope::Undated,
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: None,
        })
        .unwrap();
    assert_eq!(undated.not_connected, 0);
}

fn scoped_catalog(directory: &TestDir) -> Reader {
    let dated = ImageRecord {
        stars: Some(3),
        label: Some("Purple".into()),
        ..full_image("dawn.raw", "ÅSA", 10.0, 100)
    };
    let missing = image("gone.raw");
    let offline_missing = ImageRecord {
        volume_key: OTHER_VOLUME.into(),
        unreadable: true,
        ..image("offline-gone.raw")
    };
    let mut changes = vec![
        Change::Upsert(dated.clone()),
        Change::Upsert(ImageRecord {
            folder: r"photos\child".into(),
            ..full_image("dawn-child.raw", "ÅSA", 10.0, 101)
        }),
        Change::Upsert(ImageRecord {
            folder: "Photos".into(),
            ..full_image("dawn-case.raw", "ÅSA", 10.0, 102)
        }),
        Change::Upsert(image("undated.raw")),
        Change::Upsert(ImageRecord {
            volume_key: OTHER_VOLUME.into(),
            ..image("offline-undated.raw")
        }),
        Change::Upsert(ImageRecord {
            unreadable: true,
            ..full_image("broken.raw", "ÅSA", 10.0, 103)
        }),
        Change::Upsert(ImageRecord {
            volume_key: OTHER_VOLUME.into(),
            unreadable: true,
            ..image("offline-broken.raw")
        }),
        Change::Upsert(missing.clone()),
        Change::Upsert(offline_missing.clone()),
        mark_missing(&missing),
        mark_missing(&offline_missing),
        Change::BeginImport { number: 1 },
    ];
    for record in [dated, missing, offline_missing] {
        changes.push(Change::AddToLastImport {
            number: 1,
            volume_key: record.volume_key,
            folder: record.folder,
            file_name: record.file_name,
        });
    }
    directory.write(changes)
}

fn hit_names(hits: &Hits) -> Vec<&str> {
    hits.hits.iter().map(|hit| hit.file_name.as_str()).collect()
}

fn assert_offline_query(hits: &Hits, expected: &[(&str, bool)], counts: (u64, u64, u64)) {
    let names_and_connections: Vec<_> = hits
        .hits
        .iter()
        .map(|hit| (hit.file_name.as_str(), hit.connected))
        .collect();
    assert_eq!(names_and_connections, expected);
    assert_eq!((hits.total, hits.not_connected, hits.missing), counts);
}

#[test]
fn all_photos_lists_offline_images_in_capture_order() {
    let directory = TestDir::new("all-photos-offline");
    let records = common_images().into_iter().take(3).map(|mut record| {
        if record.file_name == "asa.raw" {
            record.volume_key = OTHER_VOLUME.into();
        }
        Change::Upsert(record)
    });
    let reader = directory.write(records.collect());
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Capture,
        descending: true,
        connected: &[VOLUME.into()],
        limit: None,
    };
    assert_offline_query(
        &reader.query_with_offline(&query).unwrap(),
        &[("asa.raw", false), ("åsa.raw", true), ("ÅSA.RAW", true)],
        (3, 1, 0),
    );
    assert_offline_query(
        &reader
            .query_with_offline(&Query {
                connected: &[],
                ..query
            })
            .unwrap(),
        &[("asa.raw", false), ("åsa.raw", false), ("ÅSA.RAW", false)],
        (3, 3, 0),
    );
    assert_offline_query(
        &reader.query(&query).unwrap(),
        &[("åsa.raw", true), ("ÅSA.RAW", true)],
        (2, 1, 0),
    );
}

#[test]
fn offline_query_caps_the_combined_set_before_display_sorting() {
    let directory = TestDir::new("offline-cap");
    let reader = directory.write(
        [
            ("newest.raw", OTHER_VOLUME, 5),
            ("middle.raw", VOLUME, 4),
            ("first-by-name.raw", OTHER_VOLUME, 3),
            ("a-cut-offline.raw", OTHER_VOLUME, 2),
            ("a-cut-online.raw", VOLUME, 1),
        ]
        .into_iter()
        .map(|(name, volume, capture)| {
            Change::Upsert(ImageRecord {
                volume_key: volume.into(),
                capture_time: Some(capture),
                ..image(name)
            })
        })
        .collect(),
    );
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Capture,
        descending: true,
        connected: &[VOLUME.into()],
        limit: Some(3),
    };
    assert_offline_query(
        &reader.query_with_offline(&query).unwrap(),
        &[
            ("newest.raw", false),
            ("middle.raw", true),
            ("first-by-name.raw", false),
        ],
        (5, 3, 0),
    );
    assert_offline_query(
        &reader
            .query_with_offline(&Query {
                sort: SortBy::Name,
                descending: false,
                ..query
            })
            .unwrap(),
        &[
            ("first-by-name.raw", false),
            ("middle.raw", true),
            ("newest.raw", false),
        ],
        (5, 3, 0),
    );
}

#[test]
fn offline_folder_scope_includes_only_that_folder_and_its_descendants() {
    let directory = TestDir::new("offline-folder");
    let reader = directory.write(
        [
            (OTHER_VOLUME, "photos", "photo.raw"),
            (OTHER_VOLUME, r"photos\child\grandchild", "descendant.raw"),
            (OTHER_VOLUME, "photos2", "sibling.raw"),
            (VOLUME, "photos", "connected.raw"),
        ]
        .into_iter()
        .map(|(volume, folder, name)| {
            Change::Upsert(ImageRecord {
                volume_key: volume.into(),
                folder: folder.into(),
                ..image(name)
            })
        })
        .collect(),
    );
    let hits = reader
        .query_with_offline(&Query {
            scope: Scope::Folder {
                volume_key: OTHER_VOLUME,
                folder: "photos",
            },
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: None,
        })
        .unwrap();
    assert_offline_query(
        &hits,
        &[("descendant.raw", false), ("photo.raw", false)],
        (2, 2, 0),
    );
}

#[test]
fn missing_and_unreadable_scopes_keep_the_connected_only_results() {
    let directory = TestDir::new("offline-status-scopes");
    let reader = scoped_catalog(&directory);
    for (scope, name) in [
        (Scope::Missing, "gone.raw"),
        (Scope::Unreadable, "broken.raw"),
    ] {
        let query = Query {
            scope,
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: None,
        };
        let connected = reader.query(&query).unwrap();
        let offline = reader.query_with_offline(&query).unwrap();
        assert_offline_query(&connected, &[(name, true)], (1, 1, 0));
        assert_offline_query(
            &offline,
            &[(name, true)],
            (connected.total, connected.not_connected, connected.missing),
        );
    }
}

#[test]
fn offline_missing_images_do_not_appear_or_count_in_all_photos() {
    let directory = TestDir::new("offline-missing");
    let reader = scoped_catalog(&directory);
    let hits = reader
        .query_with_offline(&Query {
            scope: Scope::Search,
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: None,
        })
        .unwrap();
    assert_offline_query(
        &hits,
        &[
            ("broken.raw", true),
            ("dawn-case.raw", true),
            ("dawn-child.raw", true),
            ("dawn.raw", true),
            ("offline-broken.raw", false),
            ("offline-undated.raw", false),
            ("undated.raw", true),
        ],
        (7, 2, 1),
    );
}

#[test]
fn search_can_find_an_unreadable_offline_image_by_name() {
    let directory = TestDir::new("offline-unreadable-search");
    let reader = scoped_catalog(&directory);
    let mut filter = Filter::default();
    filter.set_search("offline broken");
    let hits = reader
        .query_with_offline(&Query {
            scope: Scope::Search,
            filter: &filter,
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: None,
        })
        .unwrap();
    assert_offline_query(&hits, &[("offline-broken.raw", false)], (1, 1, 0));
}

#[test]
fn text_and_rating_filters_apply_independently_to_offline_images() {
    let directory = TestDir::new("offline-filters");
    let records = common_images()
        .into_iter()
        .filter(|record| matches!(record.file_name.as_str(), "ridge.jpg" | "coast.jpg"))
        .map(|mut record| {
            record.volume_key = OTHER_VOLUME.into();
            Change::Upsert(record)
        });
    let reader = directory.write(records.collect());
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let mut filter = Filter::default();
    filter.set_search("Coast");
    let rating = rating_filter::Filter {
        stars: StarFilter::Rejected,
        ..Default::default()
    };
    assert_offline_query(
        &reader
            .query_with_offline(&Query {
                filter: &filter,
                ..query
            })
            .unwrap(),
        &[("coast.jpg", false)],
        (1, 1, 0),
    );
    assert_offline_query(
        &reader
            .query_with_offline(&Query {
                rating: &rating,
                ..query
            })
            .unwrap(),
        &[("ridge.jpg", false)],
        (1, 1, 0),
    );
}

#[test]
fn scopes_apply_before_filters_and_classify_omissions() {
    let directory = TestDir::new("scopes");
    let reader = scoped_catalog(&directory);
    let folder = Scope::Folder {
        volume_key: VOLUME,
        folder: "photos",
    };
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    for (scope, names, total, missing, not_connected) in [
        (
            Scope::Search,
            &[
                "broken.raw",
                "dawn-case.raw",
                "dawn-child.raw",
                "dawn.raw",
                "undated.raw",
            ][..],
            5,
            1,
            2,
        ),
        (
            folder,
            &["broken.raw", "dawn-child.raw", "dawn.raw", "undated.raw"],
            4,
            1,
            0,
        ),
        (Scope::LastImport, &["dawn.raw"], 1, 1, 0),
        (Scope::Undated, &["undated.raw"], 1, 1, 1),
        (Scope::Missing, &["gone.raw"], 1, 0, 1),
        (Scope::Unreadable, &["broken.raw"], 1, 0, 1),
        (
            Scope::Folder {
                volume_key: VOLUME,
                folder: "Photos",
            },
            &["dawn-case.raw"],
            1,
            0,
            0,
        ),
        (
            Scope::Folder {
                volume_key: OTHER_VOLUME,
                folder: "photos",
            },
            &[],
            0,
            0,
            2,
        ),
    ] {
        let hits = reader.query(&Query { scope, ..query }).unwrap();
        assert_eq!(hit_names(&hits), names, "{scope:?}");
        assert_eq!(
            (hits.total, hits.missing, hits.not_connected),
            (total, missing, not_connected),
            "{scope:?}"
        );
    }

    let mut filter = Filter::default();
    filter.set_search("DAWN raw");
    let hits = reader
        .query(&Query {
            scope: folder,
            filter: &filter,
            ..query
        })
        .unwrap();
    assert_eq!(hit_names(&hits), ["dawn-child.raw", "dawn.raw"]);

    filter.set_search("ÅSA");
    let hits = reader
        .query(&Query {
            scope: Scope::Unreadable,
            filter: &filter,
            ..query
        })
        .unwrap();
    assert!(hits.hits.is_empty());
    filter.set_search("BROKEN");
    let hits = reader
        .query(&Query {
            scope: Scope::Unreadable,
            filter: &filter,
            ..query
        })
        .unwrap();
    assert_eq!(hit_names(&hits), ["broken.raw"]);
    assert_eq!(hits.not_connected, 1);
    filter.push(Row::new(Field::Title, Condition::Is("åsa".into())).unwrap());
    let hits = reader
        .query(&Query {
            scope: Scope::Unreadable,
            filter: &filter,
            ..query
        })
        .unwrap();
    assert_eq!((hits.total, hits.not_connected), (0, 0));

    let rating = rating_filter::Filter {
        stars: StarFilter::Stars(3),
        condition: rating_filter::StarCondition::Exactly,
        label: LabelFilter::only(LabelChoice::Label("Purple")),
    };
    let hits = reader
        .query(&Query {
            scope: folder,
            rating: &rating,
            ..query
        })
        .unwrap();
    assert_eq!(hit_names(&hits), ["dawn.raw"]);
    assert_eq!(hits.missing, 0);
}

#[test]
fn folder_scope_matches_literal_components_on_one_volume() {
    let directory = TestDir::new("folder-scope");
    let reader = directory.write(
        [
            (VOLUME, "", "root.raw"),
            (VOLUME, "photos", "photo.raw"),
            (VOLUME, r"photos\child\grandchild", "descendant.raw"),
            (VOLUME, "photos2", "sibling.raw"),
            (VOLUME, "2017_06", "month.raw"),
            (VOLUME, r"2017_06\child", "month-child.raw"),
            (VOLUME, "2017x06", "other-month.raw"),
            (VOLUME, "100%", "percent.raw"),
            (VOLUME, r"100%\child", "percent-child.raw"),
            (VOLUME, "100x", "other-percent.raw"),
            (OTHER_VOLUME, "photos", "other-volume.raw"),
            (OTHER_VOLUME, r"photos\child", "other-volume-child.raw"),
        ]
        .into_iter()
        .map(|(volume_key, folder, name)| {
            Change::Upsert(ImageRecord {
                volume_key: volume_key.into(),
                folder: folder.into(),
                ..image(name)
            })
        })
        .collect(),
    );
    for (folder, names) in [
        ("photos", &["descendant.raw", "photo.raw"][..]),
        ("2017_06", &["month-child.raw", "month.raw"]),
        ("100%", &["percent-child.raw", "percent.raw"]),
        (
            "",
            &[
                "descendant.raw",
                "month-child.raw",
                "month.raw",
                "other-month.raw",
                "other-percent.raw",
                "percent-child.raw",
                "percent.raw",
                "photo.raw",
                "root.raw",
                "sibling.raw",
            ],
        ),
    ] {
        let hits = reader
            .query(&Query {
                scope: Scope::Folder {
                    volume_key: VOLUME,
                    folder,
                },
                filter: &Filter::default(),
                rating: &rating_filter::Filter::default(),
                sort: SortBy::Name,
                descending: false,
                connected: &[VOLUME.into(), OTHER_VOLUME.into()],
                limit: None,
            })
            .unwrap();
        assert_eq!(hit_names(&hits), names, "{folder:?}");
        assert_eq!(
            (hits.total, hits.missing, hits.not_connected),
            (u64::try_from(names.len()).unwrap(), 0, 0)
        );
    }
}

#[test]
fn name_sorted_cap_keeps_the_newest_and_fills_from_undated_hits_last() {
    let directory = TestDir::new("cap-newest");
    let reader = directory.write(
        [
            ("a-undated.raw", None),
            ("b-oldest.raw", Some(1)),
            ("c-newest.raw", Some(4)),
            ("d-older.raw", Some(2)),
            ("e-newer.raw", Some(3)),
        ]
        .into_iter()
        .map(|(name, capture_time)| {
            Change::Upsert(ImageRecord {
                capture_time,
                ..image(name)
            })
        })
        .collect(),
    );
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: Some(3),
    };
    let hits = reader.query(&query).unwrap();
    assert_eq!(hits.total, 5);
    assert_eq!(
        hit_names(&hits),
        ["c-newest.raw", "d-older.raw", "e-newer.raw"]
    );
    let hits = reader
        .query(&Query {
            limit: Some(4),
            ..query
        })
        .unwrap();
    assert_eq!(hits.total, 5);
    assert_eq!(
        hit_names(&hits),
        ["b-oldest.raw", "c-newest.raw", "d-older.raw", "e-newer.raw"]
    );

    drop(reader);
    let reader = directory.write(vec![
        Change::Remove {
            volume_key: VOLUME.into(),
            folder: "photos".into(),
            file_name: "b-oldest.raw".into(),
        },
        Change::Upsert(image("z-undated.raw")),
    ]);
    let hits = reader
        .query(&Query {
            limit: Some(4),
            ..query
        })
        .unwrap();
    assert_eq!(hits.total, 5);
    assert_eq!(
        hit_names(&hits),
        [
            "a-undated.raw",
            "c-newest.raw",
            "d-older.raw",
            "e-newer.raw"
        ]
    );
}

#[test]
fn library_months_match_capture_date_queries_and_folders_follow_roots() {
    let directory = TestDir::new("library-months");
    let missing = ImageRecord {
        folder: r"photos\A".into(),
        ..full_image("february.raw", "Snow", 10.0, 31 * SECONDS_PER_DAY)
    };
    let reader = directory.write(vec![
        Change::AddRoot {
            volume_key: VOLUME.into(),
            path: "photos".into(),
            label: None,
            letter: None,
        },
        Change::AddRoot {
            volume_key: VOLUME.into(),
            path: "empty".into(),
            label: None,
            letter: None,
        },
        Change::AddRoot {
            volume_key: OTHER_VOLUME.into(),
            path: String::new(),
            label: None,
            letter: None,
        },
        Change::Upsert(full_image("january-first.raw", "Frost", 10.0, 0)),
        Change::Upsert(ImageRecord {
            folder: r"photos\a".into(),
            ..full_image("january-last.raw", "Frost", 10.0, 31 * SECONDS_PER_DAY - 1)
        }),
        Change::Upsert(ImageRecord {
            volume_key: OTHER_VOLUME.into(),
            folder: "archive".into(),
            ..full_image("december-last.raw", "Frost", 10.0, -1)
        }),
        Change::Upsert(ImageRecord {
            volume_key: OTHER_VOLUME.into(),
            folder: "archive".into(),
            ..full_image("march-first.raw", "Spring", 10.0, 59 * SECONDS_PER_DAY)
        }),
        Change::Upsert(ImageRecord {
            unreadable: true,
            ..full_image("broken-february.raw", "Snow", 10.0, 32 * SECONDS_PER_DAY)
        }),
        Change::Upsert(missing.clone()),
        mark_missing(&missing),
        Change::Upsert(ImageRecord {
            folder: "photos-old".into(),
            ..image("outside.raw")
        }),
        Change::Upsert(ImageRecord {
            folder: r"empty\child".into(),
            ..image("removed.raw")
        }),
        Change::Remove {
            volume_key: VOLUME.into(),
            folder: r"empty\child".into(),
            file_name: "removed.raw".into(),
        },
    ]);
    let library = reader.library().unwrap();
    assert_eq!(
        library.folders,
        [
            (OTHER_VOLUME.into(), "archive".into()),
            (VOLUME.into(), "photos".into()),
            (VOLUME.into(), r"photos\A".into()),
            (VOLUME.into(), r"photos\a".into()),
        ]
    );
    assert_eq!(library.months, [(1970, 3), (1970, 1), (1969, 12)]);
    for (year, month, expected) in [(1969, 12, 1), (1970, 1, 2), (1970, 2, 0), (1970, 3, 1)] {
        let first = day_number(year, month, 1).unwrap() * SECONDS_PER_DAY;
        let end = day_number(year + month / 12, month % 12 + 1, 1).unwrap() * SECONDS_PER_DAY - 1;
        let mut filter = Filter::default();
        filter.push(
            Row::new(
                Field::CaptureDate,
                Condition::Between(first as f64, end as f64),
            )
            .unwrap(),
        );
        let hits = reader
            .query(&Query {
                scope: Scope::Search,
                filter: &filter,
                rating: &rating_filter::Filter::default(),
                sort: SortBy::Capture,
                descending: true,
                connected: &[VOLUME.into(), OTHER_VOLUME.into()],
                limit: None,
            })
            .unwrap();
        assert_eq!(hits.total, expected, "{year}-{month}");
        assert_eq!(
            library.months.contains(&(year as i32, month as u8)),
            expected > 0
        );
    }
}

#[test]
fn library_statuses_agree_with_connected_and_disconnected_scope_counts() {
    let directory = TestDir::new("library-statuses");
    let reader = scoped_catalog(&directory);
    let query = Query {
        scope: Scope::Undated,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let undated = reader.query(&query).unwrap();
    let missing = reader
        .query(&Query {
            scope: Scope::Missing,
            ..query
        })
        .unwrap();
    let unreadable = reader
        .query(&Query {
            scope: Scope::Unreadable,
            ..query
        })
        .unwrap();
    let library = reader.library().unwrap();
    assert_eq!(library.undated, undated.total + undated.not_connected > 0);
    assert_eq!(library.missing, missing.total + missing.not_connected);
    assert_eq!(
        library.unreadable,
        unreadable.total + unreadable.not_connected
    );

    let directory = TestDir::new("library-undated");
    let missing = image("missing-undated.raw");
    let reader = directory.write(vec![
        Change::Upsert(missing.clone()),
        mark_missing(&missing),
        Change::Upsert(ImageRecord {
            unreadable: true,
            ..image("broken-undated.raw")
        }),
    ]);
    let undated = reader.query(&query).unwrap();
    assert_eq!(undated.total + undated.not_connected, 0);
    assert!(!reader.library().unwrap().undated);
    drop(reader);
    let reader = directory.write(vec![Change::Upsert(ImageRecord {
        volume_key: OTHER_VOLUME.into(),
        ..image("offline-undated.raw")
    })]);
    let undated = reader.query(&query).unwrap();
    assert_eq!((undated.total, undated.not_connected), (0, 1));
    assert!(reader.library().unwrap().undated);
}

#[test]
fn empty_catalog_has_an_empty_library_summary() {
    let directory = TestDir::new("empty-library");
    let reader = directory.write(Vec::new());
    assert_eq!(
        reader.library().unwrap(),
        LibrarySummary {
            folders: Vec::new(),
            months: Vec::new(),
            undated: false,
            missing: 0,
            unreadable: 0,
        }
    );
}

#[test]
fn search_and_row_operands_treat_quotes_and_percent_as_text() {
    let directory = TestDir::new("bound");
    let literal = "text'\"%";
    let reader = directory.write(vec![
        Change::Upsert(ImageRecord {
            title: Some(literal.into()),
            ..image("yes.raw")
        }),
        Change::Upsert(ImageRecord {
            title: Some("text'\"wildcard".into()),
            ..image("no.raw")
        }),
    ]);
    let mut filter = Filter::default();
    filter.set_search(literal);
    let rating = rating_filter::Filter::default();
    assert_eq!(
        search(&reader, &filter, &rating).hits[0].file_name,
        "yes.raw"
    );
    assert_eq!(search(&reader, &filter, &rating).hits.len(), 1);
    filter.set_search("");
    filter.push(Row::new(Field::Title, Condition::Contains(literal.into())).unwrap());
    let got = search(&reader, &filter, &rating);
    assert_eq!(got.hits.len(), 1);
    assert_eq!(got.hits[0].file_name, "yes.raw");
}

#[test]
fn value_counts_cover_the_whole_catalog_and_merge_spellings_per_image() {
    let directory = TestDir::new("value-counts");
    let keywords = |name: &str, volume: &str, texts: &[&str]| ImageRecord {
        volume_key: volume.into(),
        keywords: texts.iter().map(|text| (*text).to_owned()).collect(),
        ..image(name)
    };
    let missing = keywords("missing.raw", VOLUME, &["Fiskgjuse", "Gone"]);
    let reader = directory.write(vec![
        Change::Upsert(keywords("a.raw", VOLUME, &["Fiskgjuse", " Fiskgjuse "])),
        Change::Upsert(keywords("b.raw", VOLUME, &["Fiskgjuse"])),
        // A disk that is not connected is still part of the catalog.
        Change::Upsert(keywords("c.raw", OTHER_VOLUME, &["fiskgjuse"])),
        Change::Upsert(keywords("d.raw", VOLUME, &["ugglor", "Ugglor"])),
        Change::Upsert(ImageRecord {
            unreadable: true,
            ..keywords("unreadable.raw", VOLUME, &["Unread"])
        }),
        Change::Upsert(missing.clone()),
        Change::SetMissing {
            volume_key: missing.volume_key,
            folder: missing.folder,
            file_name: missing.file_name,
            missing: true,
        },
        Change::Upsert(ImageRecord {
            city: Some("lund".into()),
            title: Some("Title".into()),
            ..image("e.raw")
        }),
        Change::Upsert(ImageRecord {
            city: Some("Lund".into()),
            ..image("f.raw")
        }),
    ]);
    assert_eq!(
        reader.value_counts(Field::Keywords).unwrap(),
        [("Fiskgjuse".to_owned(), 3), ("Ugglor".to_owned(), 1)]
    );
    // A tie between spellings goes to the first in byte order.
    assert_eq!(
        reader.value_counts(Field::City).unwrap(),
        [("Lund".to_owned(), 2)]
    );
    for field in [Field::Title, Field::FileType, Field::FileName, Field::Iso] {
        assert!(reader.value_counts(field).unwrap().is_empty(), "{field:?}");
    }
}

#[test]
fn value_counts_follow_folder_disk_and_library_scopes() {
    let directory = TestDir::new("value-counts-scope");
    let record = |name: &str, volume: &str, folder: &str, keywords: &[&str]| ImageRecord {
        volume_key: volume.into(),
        folder: folder.into(),
        capture_time: Some(20),
        keywords: keywords.iter().map(|text| (*text).to_owned()).collect(),
        ..image(name)
    };
    let parent = record("parent.raw", VOLUME, "Photos", &["Hawk", "hawk"]);
    let missing = record("missing.raw", VOLUME, "Photos", &["Gone"]);
    let reader = directory.write(vec![
        Change::Upsert(parent.clone()),
        Change::Upsert(record("child.raw", VOLUME, r"Photos\Child", &["Hawk"])),
        Change::Upsert(ImageRecord {
            capture_time: None,
            ..record("sibling.raw", VOLUME, "Photos2", &["Hawk", "Undated"])
        }),
        Change::Upsert(record(
            "other.raw",
            OTHER_VOLUME,
            "Photos",
            &["Hawk", "Other"],
        )),
        Change::Upsert(ImageRecord {
            unreadable: true,
            ..record("unreadable.raw", VOLUME, "Photos", &["Unreadable"])
        }),
        Change::Upsert(missing.clone()),
        Change::BeginImport { number: 1 },
        Change::AddToLastImport {
            number: 1,
            volume_key: parent.volume_key,
            folder: parent.folder,
            file_name: parent.file_name,
        },
        Change::AddToLastImport {
            number: 1,
            volume_key: missing.volume_key.clone(),
            folder: missing.folder.clone(),
            file_name: missing.file_name.clone(),
        },
        Change::SetMissing {
            volume_key: missing.volume_key,
            folder: missing.folder,
            file_name: missing.file_name,
            missing: true,
        },
    ]);

    let folder = |folder| Scope::Folder {
        volume_key: VOLUME,
        folder,
    };
    let counts = |scope| {
        reader
            .value_counts_in(Field::Keywords, scope, None)
            .unwrap()
    };
    assert_eq!(counts(folder("Photos")), [("Hawk".into(), 2)]);
    assert_eq!(
        counts(folder("")),
        [("Hawk".into(), 3), ("Undated".into(), 1)]
    );
    assert_eq!(counts(Scope::LastImport), [("Hawk".into(), 1)]);
    assert_eq!(
        counts(Scope::Undated),
        [("Hawk".into(), 1), ("Undated".into(), 1)]
    );
    assert_eq!(counts(Scope::Missing), [("Gone".into(), 1)]);
    assert!(counts(Scope::Unreadable).is_empty());
}

#[test]
fn value_counts_use_both_ends_of_the_capture_time_range() {
    let directory = TestDir::new("value-counts-captured");
    let reader = directory.write(
        [
            ("before", Some(9)),
            ("first", Some(10)),
            ("last", Some(20)),
            ("after", Some(21)),
            ("undated", None),
        ]
        .map(|(keyword, capture_time)| {
            Change::Upsert(ImageRecord {
                capture_time,
                keywords: vec![keyword.into()],
                ..image(&format!("{keyword}.raw"))
            })
        })
        .into(),
    );
    assert_eq!(
        reader
            .value_counts_in(Field::Keywords, Scope::Search, Some((10, 20)))
            .unwrap(),
        [("first".into(), 1), ("last".into(), 1)]
    );
}

#[test]
fn value_counts_choose_spellings_by_distinct_images_then_byte_order() {
    let directory = TestDir::new("value-counts-spellings");
    let reader = directory.write(vec![
        Change::Upsert(ImageRecord {
            keywords: ["HAWK", "Hawk", "owl"].map(String::from).to_vec(),
            ..image("a.raw")
        }),
        Change::Upsert(ImageRecord {
            keywords: ["hawk", "Hawk", "Owl"].map(String::from).to_vec(),
            ..image("b.raw")
        }),
    ]);

    assert_eq!(
        reader.value_counts(Field::Keywords).unwrap(),
        [("Hawk".to_owned(), 2), ("Owl".to_owned(), 2)]
    );
}

#[test]
fn value_counts_are_ordered_by_normalised_value() {
    let directory = TestDir::new("value-counts-order");
    let reader = directory.write(vec![Change::Upsert(ImageRecord {
        keywords: ["Zebra", "älg", "b", "A"].map(String::from).to_vec(),
        ..image("order.raw")
    })]);

    assert_eq!(
        reader.value_counts(Field::Keywords).unwrap(),
        ["A", "b", "Zebra", "älg"].map(|text| (text.to_owned(), 1))
    );
}

#[test]
fn value_counts_are_empty_for_an_empty_catalog() {
    let directory = TestDir::new("value-counts-empty");
    let reader = directory.write(Vec::new());

    assert!(reader.value_counts(Field::Keywords).unwrap().is_empty());
}

#[test]
fn value_counts_are_empty_when_images_have_no_values_for_the_field() {
    let directory = TestDir::new("value-counts-no-keywords");
    let reader = directory.write(vec![Change::Upsert(ImageRecord {
        camera: Some("Camera".to_owned()),
        ..image("no-keywords.raw")
    })]);

    assert!(reader.value_counts(Field::Keywords).unwrap().is_empty());
}

#[test]
fn value_counts_sort_values_when_images_are_in_reverse_value_order() {
    let directory = TestDir::new("value-counts-image-order");
    let reader = directory.write(
        [("a.raw", "zebra"), ("b.raw", "apple")]
            .into_iter()
            .map(|(name, keyword)| {
                Change::Upsert(ImageRecord {
                    keywords: vec![keyword.to_owned()],
                    ..image(name)
                })
            })
            .collect(),
    );
    assert_eq!(
        reader.value_counts(Field::Keywords).unwrap(),
        [("apple".to_owned(), 1), ("zebra".to_owned(), 1)]
    );
}

#[test]
fn value_counts_merge_separated_images_and_skip_missing_images() {
    let directory = TestDir::new("value-counts-separated");
    let with_keywords = |name, keywords: &[&str]| ImageRecord {
        keywords: keywords.iter().map(|text| (*text).to_owned()).collect(),
        ..image(name)
    };
    let missing = with_keywords("c.raw", &["hawk"]);
    let reader = directory.write(vec![
        Change::Upsert(with_keywords("a.raw", &["Hawk", "hawk"])),
        Change::Upsert(with_keywords("b.raw", &["owl"])),
        Change::Upsert(missing.clone()),
        Change::Upsert(with_keywords("d.raw", &["Hawk"])),
        Change::SetMissing {
            volume_key: missing.volume_key,
            folder: missing.folder,
            file_name: missing.file_name,
            missing: true,
        },
    ]);
    assert_eq!(
        reader.value_counts(Field::Keywords).unwrap(),
        [("Hawk".to_owned(), 2), ("owl".to_owned(), 1)]
    );
}

#[test]
fn value_counts_read_images_in_id_order_without_a_temporary_sort() {
    let directory = TestDir::new("value-counts-plan");
    let check_plan = |reader: Reader| {
        let mut statement = reader
            .connection
            .prepare(&format!("EXPLAIN QUERY PLAN {VALUE_COUNT_ROWS}"))
            .unwrap();
        let plan = statement
            .query_map(["keywords"], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(plan.first().map(String::as_str), Some("SCAN i"), "{plan:?}");
        assert!(
            plan.get(1).is_some_and(
                |line| line.starts_with("SEARCH iv USING PRIMARY KEY (image_id=? AND field=?)")
            ),
            "{plan:?}"
        );
        assert!(
            plan.iter().all(|line| !line.contains("USE TEMP B-TREE")),
            "{plan:?}"
        );
    };
    check_plan(directory.write(Vec::new()));
    drop(
        directory.write(
            ["a.raw", "b.raw", "c.raw"]
                .into_iter()
                .map(|name| {
                    Change::Upsert(ImageRecord {
                        keywords: vec![name.to_owned()],
                        camera: Some("Camera".to_owned()),
                        ..image(name)
                    })
                })
                .collect(),
        ),
    );
    let path = directory.0.join("catalog.sqlite");
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch("ANALYZE").unwrap();
    drop(connection);
    check_plan(Reader::open(&path).unwrap());
}

/// A hit as (volume key, connected, folder, file name, flags, position).
type HitRow<'a> = (
    &'a str,
    bool,
    &'a str,
    &'a str,
    HitFlags,
    Option<(f64, f64)>,
);

fn hit_list_rows(list: &HitList) -> Vec<HitRow<'_>> {
    list.hits
        .iter()
        .map(|entry| {
            let folder = &list.folders[entry.folder as usize];
            let volume = &list.volumes[folder.volume as usize];
            (
                volume.volume_key.as_str(),
                volume.connected,
                folder.path.as_str(),
                entry.file_name.as_str(),
                entry.flags,
                entry.position,
            )
        })
        .collect()
}

fn assert_same_hits(list: &HitList, hits: &Hits, missing_scope: bool, context: &str) {
    let expected: Vec<_> = hits
        .hits
        .iter()
        .map(|hit| {
            (
                hit.volume_key.as_str(),
                hit.connected,
                hit.folder.as_str(),
                hit.file_name.as_str(),
                HitFlags::new(missing_scope, hit.unreadable, hit.stars == Some(-1)),
                hit.position,
            )
        })
        .collect();
    assert_eq!(hit_list_rows(list), expected, "{context}");
    assert_eq!(
        (list.total, list.not_connected, list.missing),
        (hits.total, hits.not_connected, hits.missing),
        "{context}"
    );
    let links: Vec<_> = hits
        .hits
        .iter()
        .enumerate()
        .filter(|(_, hit)| !hit.links.is_empty())
        .map(|(index, hit)| (u32::try_from(index).unwrap(), hit.links.clone()))
        .collect();
    assert_eq!(list.links, links, "{context}");
}

/// Two volumes, nested folders, ties in every sort key, Missing, unreadable, undated and
/// rejected images, positions, a last import and editor links.
fn hit_list_catalog(directory: &TestDir) -> Reader {
    let common = common_images();
    let mut records = common.clone();
    for record in common.iter().take(6) {
        records.push(ImageRecord {
            volume_key: OTHER_VOLUME.into(),
            folder: r"photos\child".into(),
            latitude: Some(1.5),
            longitude: Some(2.5),
            ..record.clone()
        });
    }
    let child = ImageRecord {
        folder: r"photos\child".into(),
        latitude: Some(-33.5),
        longitude: Some(151.25),
        ..full_image("child.raw", "Child", 10.0, 101)
    };
    let gone = ImageRecord {
        capture_time: Some(104),
        stars: Some(-1),
        ..image("gone.raw")
    };
    let offline_gone = ImageRecord {
        volume_key: OTHER_VOLUME.into(),
        ..image("offline-gone.raw")
    };
    let export = ImageRecord {
        folder: r"photos\Exports".into(),
        ..image("ÅSA.jpg")
    };
    records.extend([
        child.clone(),
        ImageRecord {
            folder: String::new(),
            ..full_image("root.jpg", "asa", 11.0, 100)
        },
        gone.clone(),
        offline_gone.clone(),
        export.clone(),
    ]);
    let other_asa = &records[common.len() + 2];
    let mut changes: Vec<_> = records.iter().cloned().map(Change::Upsert).collect();
    changes.extend([
        set_links(
            &common[0],
            vec![
                export_link(0, r"Exports\ÅSA.jpg"),
                EditorLink {
                    position: 3,
                    program: "editor-b".into(),
                    edit_file: Some("ÅSA.edit".into()),
                    edit_mtime_ns: Some(7),
                    export_file: None,
                    export_mtime_ns: None,
                },
            ],
        ),
        set_preserved_name(&export, "ÅSA.RAW"),
        set_links(other_asa, vec![export_link(1, "asa.tif")]),
        set_links(&common[10], vec![export_link(0, "unreadable.jpg")]),
        set_links(&gone, vec![export_link(0, "gone.jpg")]),
        mark_missing(&gone),
        mark_missing(&offline_gone),
        Change::BeginImport { number: 1 },
    ]);
    for record in [&common[0], &gone, &child, other_asa] {
        changes.push(Change::AddToLastImport {
            number: 1,
            volume_key: record.volume_key.clone(),
            folder: record.folder.clone(),
            file_name: record.file_name.clone(),
        });
    }
    directory.write(changes)
}

#[test]
fn hit_list_gives_the_same_hits_order_counts_and_links_as_query() {
    let directory = TestDir::new("hit-list-same-hits");
    let reader = hit_list_catalog(&directory);
    let no_filter = Filter::default();
    let mut search_text = Filter::default();
    search_text.set_search("a");
    let mut metadata = Filter::default();
    metadata.push(Row::new(Field::Camera, Condition::Contains("a".into())).unwrap());
    let any_rating = rating_filter::Filter::default();
    let rated = rating_filter::Filter {
        stars: StarFilter::Stars(1),
        ..rating_filter::Filter::default()
    };
    let filters = [
        ("no filter", &no_filter, &any_rating),
        ("search text", &search_text, &any_rating),
        ("metadata filter", &metadata, &any_rating),
        ("rating filter", &no_filter, &rated),
    ];
    let scopes = [
        Scope::Search,
        Scope::Folder {
            volume_key: VOLUME,
            folder: "photos",
        },
        Scope::Folder {
            volume_key: OTHER_VOLUME,
            folder: "",
        },
        Scope::LastImport,
        Scope::Undated,
        Scope::Missing,
        Scope::Unreadable,
    ];
    let connected = [VOLUME.to_owned()];
    let (mut cut, mut linked, mut offline_hits) = (0, 0, 0);
    for sort in [
        SortBy::Name,
        SortBy::Capture,
        SortBy::Modified,
        SortBy::Type,
        SortBy::Rating,
    ] {
        for descending in [false, true] {
            for scope in scopes {
                for (name, filter, rating) in filters {
                    for limit in [None, Some(3)] {
                        let query = Query {
                            scope,
                            filter,
                            rating,
                            sort,
                            descending,
                            connected: &connected,
                            limit,
                        };
                        for offline in [false, true] {
                            let context = format!(
                                "{sort:?} descending {descending} {scope:?} {name} limit \
                                 {limit:?} offline {offline}"
                            );
                            let (hits, list) = if offline {
                                (
                                    reader.query_with_offline(&query).unwrap(),
                                    reader.hit_list_with_offline(&query).unwrap(),
                                )
                            } else {
                                (
                                    reader.query(&query).unwrap(),
                                    reader.hit_list(&query).unwrap(),
                                )
                            };
                            assert_same_hits(&list, &hits, scope == Scope::Missing, &context);
                            cut += usize::from((list.hits.len() as u64) < list.total);
                            linked += usize::from(!list.links.is_empty());
                            offline_hits +=
                                usize::from(list.volumes.iter().any(|volume| !volume.connected));
                        }
                    }
                }
            }
        }
    }
    assert!(cut > 0 && linked > 0 && offline_hits > 0);
}

#[test]
fn hit_list_matches_query_for_search_words_disconnected_volumes_and_capture_ties() {
    let directory = TestDir::new("hit-list-search-and-ties");
    let reader = directory.write(
        [
            full_image("Zebra.raw", "coastal heron", 10.0, 100),
            full_image("a-Heron.raw", "coastal", 10.0, 100),
            full_image("tern.raw", "coastal tern", 10.0, 100),
            ImageRecord {
                unreadable: true,
                ..full_image("kingfisher.raw", "coastal heron", 10.0, 100)
            },
        ]
        .into_iter()
        .map(Change::Upsert)
        .collect(),
    );
    let rating = rating_filter::Filter::default();
    let connected = [VOLUME.to_owned()];
    for (text, expected) in [
        ("heron", &["a-Heron.raw", "Zebra.raw"][..]),
        ("coastal heron", &["a-Heron.raw", "Zebra.raw"][..]),
        ("kingfisher", &["kingfisher.raw"][..]),
    ] {
        let mut filter = Filter::default();
        filter.set_search(text);
        for connected in [connected.as_slice(), &[]] {
            let query = Query {
                scope: Scope::Search,
                filter: &filter,
                rating: &rating,
                sort: SortBy::Capture,
                descending: true,
                connected,
                limit: None,
            };
            let hits = reader.query_with_offline(&query).unwrap();
            let names: Vec<_> = hits.hits.iter().map(|hit| hit.file_name.as_str()).collect();
            assert_eq!(names, expected, "{text}");
            let list = reader.hit_list_with_offline(&query).unwrap();
            assert_same_hits(&list, &hits, false, text);
            assert_same_hits(
                &reader.hit_list(&query).unwrap(),
                &reader.query(&query).unwrap(),
                false,
                text,
            );
        }
    }
}

#[test]
fn hit_list_flags_and_positions_match_the_stored_rows() {
    let directory = TestDir::new("hit-list-flags");
    let gone = ImageRecord {
        stars: Some(-1),
        latitude: Some(10.0),
        longitude: Some(20.0),
        ..image("d-gone.jpg")
    };
    let reader = directory.write(vec![
        Change::Upsert(ImageRecord {
            stars: Some(-1),
            latitude: Some(-33.5),
            longitude: Some(151.25),
            ..image("a-rejected.jpg")
        }),
        Change::Upsert(ImageRecord {
            stars: Some(2),
            unreadable: true,
            latitude: Some(-33.5),
            ..image("b-unreadable.jpg")
        }),
        Change::Upsert(ImageRecord {
            unreadable: true,
            latitude: Some(0.0),
            longitude: Some(0.0),
            ..image("c-unreadable-position.jpg")
        }),
        Change::Upsert(gone.clone()),
        mark_missing(&gone),
    ]);
    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let list = reader.hit_list(&query).unwrap();
    let rows: Vec<_> = hit_list_rows(&list)
        .into_iter()
        .map(|(_, _, _, name, flags, position)| (name, flags, position))
        .collect();
    assert_eq!(
        rows,
        [
            (
                "a-rejected.jpg",
                HitFlags::new(false, false, true),
                Some((-33.5, 151.25))
            ),
            ("b-unreadable.jpg", HitFlags::new(false, true, false), None),
            (
                "c-unreadable-position.jpg",
                HitFlags::new(false, true, false),
                Some((0.0, 0.0))
            ),
        ]
    );
    let rejected = list.hits[0].flags;
    assert!(rejected.rejected() && !rejected.missing() && !rejected.unreadable());
    let unreadable = list.hits[1].flags;
    assert!(unreadable.unreadable() && !unreadable.missing() && !unreadable.rejected());

    let missing = reader
        .hit_list(&Query {
            scope: Scope::Missing,
            ..query
        })
        .unwrap();
    assert_eq!(missing.hits.len(), 1);
    let entry = &missing.hits[0];
    assert_eq!(
        (entry.file_name.as_str(), entry.position),
        ("d-gone.jpg", Some((10.0, 20.0)))
    );
    assert!(entry.flags.missing() && entry.flags.rejected() && !entry.flags.unreadable());
    assert!(missing.links.is_empty());
}

#[test]
fn a_hit_lists_folders_and_volumes_are_each_listed_once() {
    let directory = TestDir::new("hit-list-folders-once");
    let reader = directory.write(
        [
            (VOLUME, "photos", "a.raw"),
            (OTHER_VOLUME, "photos", "b.raw"),
            (VOLUME, r"photos\child", "c.raw"),
            (VOLUME, "photos", "d.raw"),
            (OTHER_VOLUME, "", "e.raw"),
            (OTHER_VOLUME, "photos", "f.raw"),
            (VOLUME, "", "g.raw"),
            (VOLUME, r"photos\child", "h.raw"),
        ]
        .into_iter()
        .map(|(volume_key, folder, name)| {
            Change::Upsert(ImageRecord {
                volume_key: volume_key.into(),
                folder: folder.into(),
                ..image(name)
            })
        })
        .collect(),
    );
    let list = reader
        .hit_list_with_offline(&Query {
            scope: Scope::Search,
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: None,
        })
        .unwrap();
    assert_eq!(
        list.volumes,
        [
            HitVolume {
                volume_key: VOLUME.into(),
                connected: true,
            },
            HitVolume {
                volume_key: OTHER_VOLUME.into(),
                connected: false,
            },
        ]
    );
    let folders: Vec<_> = list
        .folders
        .iter()
        .map(|folder| (folder.volume, folder.path.as_str()))
        .collect();
    assert_eq!(
        folders,
        [
            (0, "photos"),
            (1, "photos"),
            (0, r"photos\child"),
            (1, ""),
            (0, ""),
        ]
    );
    let entries: Vec<_> = list
        .hits
        .iter()
        .map(|entry| (entry.folder, entry.file_name.as_str()))
        .collect();
    assert_eq!(
        entries,
        [
            (0, "a.raw"),
            (1, "b.raw"),
            (2, "c.raw"),
            (0, "d.raw"),
            (3, "e.raw"),
            (1, "f.raw"),
            (4, "g.raw"),
            (2, "h.raw"),
        ]
    );
    assert!(list.heap_bytes() > 0);
}

#[test]
fn hit_details_give_the_query_hits_values_in_the_keys_order() {
    let directory = TestDir::new("hit-details");
    let gone = ImageRecord {
        stars: Some(4),
        label: Some("Green".into()),
        ..full_image("gone.raw", "Gone", 8.0, 98)
    };
    let mut changes: Vec<_> = common_images().into_iter().map(Change::Upsert).collect();
    changes.extend([Change::Upsert(gone.clone()), mark_missing(&gone)]);
    let reader = directory.write(changes);
    assert_eq!(reader.hit_details(&[]).unwrap(), []);

    let query = Query {
        scope: Scope::Search,
        filter: &Filter::default(),
        rating: &rating_filter::Filter::default(),
        sort: SortBy::Name,
        descending: false,
        connected: &[VOLUME.into()],
        limit: None,
    };
    let mut hits = reader.query(&query).unwrap().hits;
    hits.extend(
        reader
            .query(&Query {
                scope: Scope::Missing,
                ..query
            })
            .unwrap()
            .hits,
    );
    hits.reverse();
    let key = |volume_key: &str, folder: &str, file_name: &str| HitKey {
        volume_key: volume_key.into(),
        folder: folder.into(),
        file_name: file_name.into(),
    };
    let mut keys: Vec<_> = hits
        .iter()
        .map(|hit| key(&hit.volume_key, &hit.folder, &hit.file_name))
        .collect();
    let absent = [
        (1, key(VOLUME, "photos", "absent.raw")),
        (3, key(VOLUME, "Photos", "ÅSA.RAW")),
        (5, key(OTHER_VOLUME, "photos", "ÅSA.RAW")),
    ];
    for (index, key) in absent.clone() {
        keys.insert(index, key);
    }
    let details = reader.hit_details(&keys).unwrap();
    assert_eq!(details.len(), keys.len());

    let mut found = details.into_iter();
    let mut position = 0;
    for hit in &hits {
        while absent.iter().any(|(index, _)| *index == position) {
            assert_eq!(found.next(), Some(None), "{position}");
            position += 1;
        }
        let details = found.next().flatten().unwrap();
        assert_eq!(
            (
                details.stars,
                &details.label,
                details.orientation,
                &details.xmp_capture_time,
                details.unreadable,
                details.missing,
                &details.values,
            ),
            (
                hit.stars,
                &hit.label,
                hit.orientation,
                &hit.xmp_capture_time,
                hit.unreadable,
                hit.file_name == gone.file_name,
                &hit.values,
            ),
            "{}",
            hit.file_name
        );
        position += 1;
    }
    assert_eq!(found.next(), None);
}

#[test]
fn uncut_hit_list_uses_the_capture_index_or_drives_a_search_from_fts() {
    let directory = TestDir::new("hit-list-plan");
    let reader = directory.write(vec![Change::Upsert(image("plan.raw"))]);
    let rating = rating_filter::Filter::default();
    let connected = [VOLUME.to_owned()];
    for (sort, search, expected) in [
        (
            SortBy::Capture,
            "",
            "SCAN i USING INDEX images_capture_time",
        ),
        (SortBy::Name, "", "USE TEMP B-TREE FOR ORDER BY"),
        (SortBy::Capture, "a", "SCAN search VIRTUAL TABLE INDEX"),
        (SortBy::Capture, "plan", "SCAN search VIRTUAL TABLE INDEX"),
    ] {
        let mut filter = Filter::default();
        filter.set_search(search);
        let (sql, params) = uncut_hit_list_sql(&Query {
            scope: Scope::Search,
            filter: &filter,
            rating: &rating,
            sort,
            descending: sort == SortBy::Capture,
            connected: &connected,
            limit: None,
        });
        let mut statement = reader
            .connection
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        let plan = statement
            .query_map(rusqlite::params_from_iter(params), |row| {
                row.get::<_, String>(3)
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        println!("{sort:?} {search:?} {plan:?}");
        assert!(
            plan.iter().any(|line| line.starts_with(expected)),
            "{plan:?}"
        );
        if search.is_empty() && sort == SortBy::Capture {
            assert!(
                plan.iter()
                    .any(|line| line.contains("LAST") && line.contains("ORDER BY")),
                "{plan:?}"
            );
        }
        if !search.is_empty() {
            let scans = plan
                .iter()
                .filter(|line| line.starts_with("SCAN search VIRTUAL TABLE INDEX"))
                .count();
            assert_eq!(scans, 1, "{plan:?}");
            assert!(
                plan.iter()
                    .any(|line| line.starts_with("SEARCH i USING INTEGER PRIMARY KEY")),
                "{plan:?}"
            );
            assert!(
                plan.iter().all(|line| !line.contains("LIST SUBQUERY")),
                "{plan:?}"
            );
        }
    }
}

#[test]
fn hit_list_links_scan_the_link_primary_key_without_a_sort_or_search() {
    let directory = TestDir::new("hit-list-links-plan");
    let reader = directory.write(vec![Change::Upsert(image("plan.raw"))]);
    let mut statement = reader
        .connection
        .prepare(&format!("EXPLAIN QUERY PLAN {HIT_LIST_LINKS}"))
        .unwrap();
    let plan = statement
        .query_map([], |row| row.get::<_, String>(3))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    println!("{plan:?}");
    assert_eq!(
        plan,
        [
            "SCAN e",
            "SEARCH i USING INTEGER PRIMARY KEY (rowid=?)",
            "SEARCH f USING INTEGER PRIMARY KEY (rowid=?)",
        ]
    );
}

#[test]
fn hit_details_use_the_unique_indexes_without_a_scan() {
    let directory = TestDir::new("hit-details-plan");
    let reader = directory.write(vec![Change::Upsert(image("plan.raw"))]);
    let mut statement = reader
        .connection
        .prepare(&format!("EXPLAIN QUERY PLAN {DETAILS_BY_PATH}"))
        .unwrap();
    let plan = statement
        .query_map(rusqlite::params![VOLUME, "photos", "plan.raw"], |row| {
            row.get::<_, String>(3)
        })
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    for line in &plan {
        println!("{line}");
    }
    for expected in [
        "SEARCH f USING COVERING INDEX sqlite_autoindex_folders_1 (volume_id=? AND path=?)",
        "SEARCH i USING INDEX sqlite_autoindex_images_1 (folder_id=? AND file_name=?)",
    ] {
        assert!(
            plan.iter().any(|line| line.starts_with(expected)),
            "{plan:?}"
        );
    }
    assert!(plan.iter().all(|line| !line.contains("SCAN")), "{plan:?}");
}

mod smart {
    use super::*;
    use rawstride_core::{
        dates::day_number,
        moving_date::{DayCount, MovingDate},
        rating_filter::{LABEL_CHOICES, StarCondition},
        smart_collection::{Match, Rule, RuleSet},
    };

    fn folder(volume: &str, path: &str) -> Rule {
        Rule::Folder {
            volume_key: volume.into(),
            folder: path.into(),
        }
    }

    fn row(field: Field, condition: Condition) -> Rule {
        Rule::Row(Row::new(field, condition).unwrap())
    }

    fn red() -> Rule {
        Rule::Label(LabelFilter::only(LabelChoice::Label("Red")))
    }

    #[test]
    fn unreadable_links_fail_the_snapshot_but_plain_count_needs_no_links() {
        let directory = TestDir::new("smart-unreadable-links");
        let reader = directory.write(vec![Change::Upsert(image("one.jpg"))]);
        let rules = RuleSet::new(Match::All, vec![folder(VOLUME, "photos")]).unwrap();
        let db = rusqlite::Connection::open(directory.0.join("catalog.sqlite")).unwrap();
        // Damage only this disposable catalog after the reader has opened it.
        db.execute_batch("DROP TABLE editor_links").unwrap();
        assert!(reader.smart_count_with_exports(&rules).is_err());
        assert_eq!(reader.smart_count(&rules).unwrap(), 1);
    }

    /// An image in or outside the collection of five stars.
    fn rated(volume: &str, folder: &str, name: &str, found: bool) -> ImageRecord {
        ImageRecord {
            volume_key: volume.into(),
            folder: folder.into(),
            stars: Some(if found { 5 } else { 1 }),
            ..image(name)
        }
    }

    fn five_stars() -> RuleSet {
        let five = Rule::Rating(StarFilter::Stars(5), StarCondition::Exactly);
        RuleSet::new(Match::All, vec![five]).unwrap()
    }

    /// The count, and per link the original's and the export's volume, folder and name, the
    /// name the link carries, the program and the preserved name. Sorted, repeated links kept.
    fn count_and_links(directory: &TestDir, reader: &Reader) -> (u64, Vec<[String; 5]>) {
        let set = five_stars();
        let (count, links) = reader.smart_count_with_exports(&set).unwrap();
        assert_eq!(count, reader.smart_count(&set).unwrap());
        let db = rusqlite::Connection::open(directory.0.join("catalog.sqlite")).unwrap();
        let place = |id: i64| {
            db.query_row(
                "SELECT v.volume_key || ':' || f.path || ':' || i.file_name FROM images AS i
                 JOIN folders AS f ON f.id = i.folder_id JOIN volumes AS v ON v.id = f.volume_id
                 WHERE i.id = ?",
                [id],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
        };
        let mut links: Vec<_> = links
            .into_iter()
            .map(|link| {
                [
                    place(link.original),
                    place(link.export),
                    link.original_name,
                    link.program,
                    link.preserved.unwrap_or_else(|| "unknown".into()),
                ]
            })
            .collect();
        links.sort();
        (count, links)
    }

    fn at(folder: &str, name: &str) -> String {
        format!("{VOLUME}:{folder}:{name}")
    }

    fn found_link(original: &str, export: String) -> [String; 5] {
        [
            at("photos", original),
            export,
            original.into(),
            "editor".into(),
            "unknown".into(),
        ]
    }

    #[test]
    fn links_need_both_ends_among_the_found_images() {
        for (original_found, export_found) in
            [(true, true), (true, false), (false, true), (false, false)]
        {
            let directory = TestDir::new(&format!("smart-ends-{original_found}-{export_found}"));
            let original = rated(VOLUME, "photos", "a.raw", original_found);
            let export = rated(VOLUME, "photos", "a.jpg", export_found);
            let reader = directory.write(vec![
                Change::Upsert(original.clone()),
                Change::Upsert(export.clone()),
                set_links(&original, vec![export_link(0, "a.jpg")]),
                set_preserved_name(&export, "a.raw"),
            ]);
            let mut expected = Vec::new();
            if original_found && export_found {
                let mut link = found_link("a.raw", at("photos", "a.jpg"));
                link[4] = "a.raw".into();
                expected.push(link);
            }
            let count = u64::from(original_found) + u64::from(export_found);
            assert_eq!(count_and_links(&directory, &reader), (count, expected));
        }
    }

    #[test]
    fn missing_originals_and_exports_give_no_links() {
        for missing_original in [true, false] {
            let directory = TestDir::new(&format!("smart-missing-{missing_original}"));
            let original = rated(VOLUME, "photos", "a.raw", true);
            let export = rated(VOLUME, "photos", "a.jpg", true);
            let missing = if missing_original { &original } else { &export };
            let gone = mark_missing(missing);
            let reader = directory.write(vec![
                Change::Upsert(original.clone()),
                Change::Upsert(export.clone()),
                set_links(&original, vec![export_link(0, "a.jpg")]),
                gone,
            ]);
            assert_eq!(count_and_links(&directory, &reader), (1, Vec::new()));
        }
    }

    #[test]
    fn exports_are_found_beside_and_below_the_original_on_its_own_volume() {
        let directory = TestDir::new("smart-places");
        let beside = rated(VOLUME, "photos", "a.raw", true);
        let below = rated(VOLUME, "photos", "b.raw", true);
        let only_elsewhere = rated(VOLUME, "photos", "c.raw", true);
        let top = rated(VOLUME, "", "top.raw", true);
        let mut changes: Vec<_> = [
            beside.clone(),
            below.clone(),
            only_elsewhere.clone(),
            top.clone(),
            rated(VOLUME, "photos", "same.jpg", true),
            rated(VOLUME, r"photos\out\web", "same.jpg", true),
            rated(VOLUME, "out", "same.jpg", true),
            rated(OTHER_VOLUME, "photos", "same.jpg", true),
            rated(OTHER_VOLUME, "photos", "c.jpg", true),
            rated(OTHER_VOLUME, r"photos\out", "c.jpg", true),
            rated(VOLUME, "elsewhere", "c.jpg", true),
        ]
        .into_iter()
        .map(Change::Upsert)
        .collect();
        changes.extend([
            set_links(&beside, vec![export_link(0, "same.jpg")]),
            set_links(&below, vec![export_link(0, r"out\web\same.jpg")]),
            set_links(
                &only_elsewhere,
                vec![export_link(0, "c.jpg"), export_link(1, r"out\c.jpg")],
            ),
            set_links(&top, vec![export_link(0, r"out\same.jpg")]),
        ]);
        let reader = directory.write(changes);
        let mut from_top = found_link("top.raw", at("out", "same.jpg"));
        from_top[0] = at("", "top.raw");
        assert_eq!(
            count_and_links(&directory, &reader),
            (
                11,
                vec![
                    from_top,
                    found_link("a.raw", at("photos", "same.jpg")),
                    found_link("b.raw", at(r"photos\out\web", "same.jpg")),
                ]
            )
        );
    }

    #[test]
    fn shared_chained_and_repeated_links_are_all_kept() {
        let directory = TestDir::new("smart-repeated");
        let raw = rated(VOLUME, "photos", "a.raw", true);
        let second = rated(VOLUME, "photos", "b.raw", true);
        let export = rated(VOLUME, "photos", "a.jpg", true);
        let mut changes: Vec<_> = [
            raw.clone(),
            second.clone(),
            export.clone(),
            rated(VOLUME, "photos", "a.tif", true),
        ]
        .into_iter()
        .map(Change::Upsert)
        .collect();
        let edit_only = EditorLink {
            edit_file: Some("a.raw.dop".into()),
            export_file: None,
            ..export_link(2, "")
        };
        changes.extend([
            set_links(
                &raw,
                vec![
                    export_link(0, "a.jpg"),
                    export_link(1, "a.jpg"),
                    edit_only,
                    export_link(3, "a.tif"),
                    export_link(4, "not-in-the-catalog.jpg"),
                    export_link(5, r"none\a.jpg"),
                ],
            ),
            set_links(&second, vec![export_link(0, "a.jpg")]),
            set_links(&export, vec![export_link(0, "a.tif")]),
        ]);
        let reader = directory.write(changes);
        assert_eq!(
            count_and_links(&directory, &reader),
            (
                4,
                vec![
                    found_link("a.jpg", at("photos", "a.tif")),
                    found_link("a.raw", at("photos", "a.jpg")),
                    found_link("a.raw", at("photos", "a.jpg")),
                    found_link("a.raw", at("photos", "a.tif")),
                    found_link("b.raw", at("photos", "a.jpg")),
                ]
            )
        );
    }

    #[test]
    fn a_set_that_finds_nothing_gives_no_count_and_no_links() {
        let directory = TestDir::new("smart-nothing");
        let original = rated(VOLUME, "photos", "a.raw", false);
        let reader = directory.write(vec![
            Change::Upsert(original.clone()),
            Change::Upsert(rated(VOLUME, "photos", "a.jpg", false)),
            set_links(&original, vec![export_link(0, "a.jpg")]),
        ]);
        assert_eq!(count_and_links(&directory, &reader), (0, Vec::new()));
    }

    #[test]
    fn links_are_found_with_gaps_and_ids_of_any_size() {
        let directory = TestDir::new("smart-ids");
        let originals = ["a.raw", "b.raw", "c.raw", "d.raw"];
        let mut changes = Vec::new();
        for name in originals {
            let original = rated(VOLUME, "photos", name, true);
            let export = name.replace(".raw", ".jpg");
            changes.extend([
                Change::Upsert(original.clone()),
                Change::Upsert(rated(VOLUME, "photos", &export, true)),
                set_links(&original, vec![export_link(0, &export)]),
            ]);
        }
        changes.push(Change::Remove {
            volume_key: VOLUME.into(),
            folder: "photos".into(),
            file_name: "b.raw".into(),
        });
        drop(directory.write(changes));
        let path = directory.0.join("catalog.sqlite");
        let db = rusqlite::Connection::open(&path).unwrap();
        // The program never gives such ids; this disposable catalog shows that they are safe.
        db.execute_batch(
            "PRAGMA foreign_keys = OFF;
             UPDATE editor_links SET image_id = -9223372036854775807
              WHERE image_id = (SELECT id FROM images WHERE file_name = 'c.raw');
             UPDATE images SET id = -9223372036854775807 WHERE file_name = 'c.raw';
             UPDATE images SET id = 9223372036854775807 WHERE file_name = 'c.jpg';",
        )
        .unwrap();
        drop(db);
        let reader = Reader::open(&path).unwrap();
        assert_eq!(
            count_and_links(&directory, &reader),
            (
                7,
                ["a", "c", "d"]
                    .map(|name| {
                        found_link(&format!("{name}.raw"), at("photos", &format!("{name}.jpg")))
                    })
                    .to_vec()
            )
        );
    }

    /// The search reads these images by their stars, so it does not give them in the order of
    /// their ids, which the lookup of the links needs.
    #[test]
    fn links_are_found_when_the_search_gives_the_images_in_another_order() {
        let directory = TestDir::new("smart-order");
        let starred = |name: &str, stars| ImageRecord {
            stars: Some(stars),
            ..image(name)
        };
        let mut changes = Vec::new();
        let mut expected = Vec::new();
        for (index, (original, export)) in [(5, 3), (4, 5), (3, 4), (5, 4), (3, 5), (4, 3)]
            .into_iter()
            .enumerate()
        {
            let raw = starred(&format!("{index}.raw"), original);
            let jpg = format!("{index}.jpg");
            changes.extend([
                Change::Upsert(raw.clone()),
                Change::Upsert(starred(&jpg, export)),
                set_links(&raw, vec![export_link(0, &jpg)]),
            ]);
            expected.push(raw.file_name);
        }
        let reader = directory.write(changes);
        let three = Rule::Rating(StarFilter::Stars(3), StarCondition::AtLeast);
        let set = RuleSet::new(Match::All, vec![three]).unwrap();
        let (count, links) = reader.smart_count_with_exports(&set).unwrap();
        let mut originals: Vec<_> = links.into_iter().map(|link| link.original_name).collect();
        originals.sort();
        assert_eq!((count, originals), (12, expected));
    }

    #[test]
    fn the_lookup_of_an_export_beside_its_original_reads_no_whole_table() {
        let directory = TestDir::new("smart-export-plan");
        let reader = directory.write(vec![Change::Upsert(image("one.jpg"))]);
        let plan = reader
            .connection
            .prepare(&format!("EXPLAIN QUERY PLAN {SMART_EXPORT_BESIDE}"))
            .unwrap()
            .query_map(rusqlite::params![1, "one.jpg"], |row| {
                row.get::<_, String>(3)
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert!(
            plan.iter().all(|line| line.starts_with("SEARCH")),
            "{plan:?}"
        );
    }

    fn catalog(directory: &TestDir) -> Reader {
        let mut records = common_images();
        let missing = full_image("gone.raw", "ÅSA", 10.0, 100);
        records.extend([
            missing.clone(),
            image("bare.jpg"),
            ImageRecord {
                volume_key: OTHER_VOLUME.into(),
                ..full_image("offline.raw", "ÅSA", 10.0, 100)
            },
            ImageRecord {
                unreadable: true,
                stars: Some(5),
                label: Some("Red".into()),
                ..full_image("broken.raw", "ÅSA", 10.0, 100)
            },
        ]);
        let link = set_links(&records[0], vec![export_link(0, "bare.jpg")]);
        let mut changes: Vec<_> = records.into_iter().map(Change::Upsert).collect();
        changes.extend([mark_missing(&missing), link]);
        directory.write(changes)
    }

    fn names(reader: &Reader, mode: Match, rules: &[Rule]) -> BTreeSet<String> {
        let set = RuleSet::new(mode, rules.to_vec()).unwrap();
        let hits = reader
            .query_with_offline(&Query {
                scope: Scope::Smart(&set),
                filter: &Filter::default(),
                rating: &rating_filter::Filter::default(),
                sort: SortBy::Name,
                descending: false,
                connected: &[VOLUME.into()],
                limit: None,
            })
            .unwrap();
        assert_eq!(
            reader.smart_count(&set).unwrap(),
            hits.hits.len() as u64,
            "{set:?}"
        );
        hits.hits.into_iter().map(|hit| hit.file_name).collect()
    }

    // Compare with the ordinary tab, which can express one rule of each kind together.
    fn ordinary(reader: &Reader, rules: &[Rule]) -> Hits {
        let mut filter = Filter::default();
        let mut rating = rating_filter::Filter::default();
        let mut scope = Scope::Search;
        for rule in rules {
            match rule {
                Rule::Row(row) => filter.push(row.clone()),
                Rule::Rating(stars, condition) => {
                    rating.stars = *stars;
                    rating.condition = *condition;
                }
                Rule::Label(labels) => rating.label = *labels,
                Rule::Folder { volume_key, folder } => scope = Scope::Folder { volume_key, folder },
                Rule::AnyText(text) => filter.set_search(text),
            }
        }
        reader
            .query_with_offline(&Query {
                scope,
                filter: &filter,
                rating: &rating,
                sort: SortBy::Name,
                descending: false,
                connected: &[VOLUME.into()],
                limit: None,
            })
            .unwrap()
    }

    fn check_rules(reader: &Reader, universe: &BTreeSet<String>, rules: &[Rule]) {
        let mut all = universe.clone();
        let mut any = BTreeSet::new();
        for rule in rules {
            let single = ordinary(reader, std::slice::from_ref(rule));
            let found: BTreeSet<_> = single.hits.into_iter().map(|h| h.file_name).collect();
            all.retain(|name| found.contains(name));
            any.extend(found);
        }
        let none = universe.difference(&any).cloned().collect();
        for (mode, expected) in [(Match::All, all), (Match::Any, any), (Match::None, none)] {
            assert_eq!(names(reader, mode, rules), expected, "{mode:?} {rules:?}");
        }
        let set = RuleSet::new(Match::All, rules.to_vec()).unwrap();
        let list = reader
            .hit_list_with_offline(&Query {
                scope: Scope::Smart(&set),
                filter: &Filter::default(),
                rating: &rating_filter::Filter::default(),
                sort: SortBy::Name,
                descending: false,
                connected: &[VOLUME.into()],
                limit: None,
            })
            .unwrap();
        assert_same_hits(
            &list,
            &ordinary(reader, rules),
            false,
            &format!("{rules:?}"),
        );
    }

    #[test]
    fn all_any_none_agree_with_individual_tab_conditions_and_mixed_rules() {
        let directory = TestDir::new("smart-sets");
        let reader = catalog(&directory);
        let universe = ordinary(&reader, &[])
            .hits
            .into_iter()
            .map(|h| h.file_name)
            .collect();
        let check = |rule| check_rules(&reader, &universe, &[rule]);
        for field in Field::ALL {
            for &kind in field.kinds() {
                let condition = condition_cases(field, kind).into_iter().next().unwrap();
                check(row(field, condition));
            }
        }
        for stars in STAR_FILTERS {
            if stars != StarFilter::All {
                for condition in STAR_CONDITIONS {
                    check(Rule::Rating(stars, condition));
                }
            }
        }
        for choice in LABEL_CHOICES {
            check(Rule::Label(LabelFilter::only(choice)));
        }
        let mut labels = LabelFilter::only(LabelChoice::NoLabel);
        labels.toggle(LabelChoice::Label("Red"));
        check(Rule::Label(labels));
        check(folder(VOLUME, "photos"));
        check(Rule::AnyText("raw å".into()));
        let mixed = [
            row(Field::Iso, Condition::AtLeast(10.0)),
            Rule::Rating(StarFilter::Stars(1), StarCondition::Exactly),
            red(),
            folder(VOLUME, "photos"),
            Rule::AnyText("ÅSA night".into()),
        ];
        check_rules(&reader, &universe, &mixed);
        check_rules(&reader, &universe, &mixed[..3]);
        check_rules(&reader, &universe, &mixed[3..]);
    }

    fn without_value(test: &str, rule: Rule) {
        let directory = TestDir::new(test);
        let reader = catalog(&directory);
        let found = names(&reader, Match::None, &[rule]);
        assert!(found.contains("bare.jpg"));
        assert!(!found.contains("ÅSA.RAW"));
        assert!(!found.contains("gone.raw"));
    }

    #[test]
    fn none_includes_missing_number() {
        without_value("smart-number", row(Field::Iso, Condition::AtLeast(10.0)));
    }

    #[test]
    fn none_includes_missing_capture_date() {
        without_value(
            "smart-date",
            row(Field::CaptureDate, Condition::AtMost(100.0)),
        );
    }

    #[test]
    fn none_includes_missing_rating() {
        without_value(
            "smart-rating",
            Rule::Rating(StarFilter::Stars(1), StarCondition::Exactly),
        );
    }

    #[test]
    fn none_includes_missing_label() {
        without_value("smart-label", red());
    }

    #[test]
    fn none_includes_missing_text_field() {
        without_value(
            "smart-title",
            row(Field::Title, Condition::Is("Åsa".into())),
        );
    }

    #[test]
    fn none_includes_missing_keywords() {
        without_value(
            "smart-keywords",
            row(Field::Keywords, Condition::Contains("night".into())),
        );
    }

    #[test]
    fn none_for_any_text_includes_an_image_with_only_a_nonmatching_file_name() {
        without_value("smart-name", Rule::AnyText("Åsa".into()));
    }

    #[test]
    fn any_requires_both_words_of_one_text_rule() {
        let directory = TestDir::new("smart-words");
        let reader = catalog(&directory);
        let found = names(
            &reader,
            Match::Any,
            &[
                Rule::AnyText("raw night".into()),
                Rule::Rating(StarFilter::Rejected, StarCondition::AtLeast),
            ],
        );
        assert_eq!(
            found,
            BTreeSet::from(["ÅSA.RAW".into(), "ridge.jpg".into()])
        );
    }

    #[test]
    fn tab_filters_narrow_the_whole_collection_including_its_text_search() {
        let directory = TestDir::new("smart-tab");
        let base = ImageRecord {
            label: Some("Red".into()),
            stars: Some(3),
            iso: Some(800.0),
            title: Some("winter".into()),
            ..image("oak.jpg")
        };
        let reader = directory.write(
            [
                base.clone(),
                ImageRecord {
                    file_name: "pine.jpg".into(),
                    ..base.clone()
                },
                ImageRecord {
                    file_name: "oak1.jpg".into(),
                    title: None,
                    ..base.clone()
                },
                ImageRecord {
                    file_name: "oak2.jpg".into(),
                    stars: None,
                    ..base.clone()
                },
                ImageRecord {
                    file_name: "oak3.jpg".into(),
                    label: None,
                    ..base.clone()
                },
                ImageRecord {
                    file_name: "oak4.jpg".into(),
                    iso: None,
                    ..base.clone()
                },
                ImageRecord {
                    file_name: "birch.jpg".into(),
                    ..base
                },
            ]
            .into_iter()
            .map(Change::Upsert)
            .collect(),
        );
        let mut filter = Filter::default();
        filter.set_search("winter");
        filter.push(Row::new(Field::Iso, Condition::AtLeast(800.0)).unwrap());
        let rating = rating_filter::Filter {
            stars: StarFilter::Stars(3),
            label: LabelFilter::only(LabelChoice::Label("Red")),
            ..Default::default()
        };
        for (mode, expected) in [
            (Match::Any, vec!["oak.jpg", "pine.jpg"]),
            (Match::None, vec!["birch.jpg"]),
        ] {
            let set = RuleSet::new(
                mode,
                vec![Rule::AnyText("oak".into()), Rule::AnyText("pine".into())],
            )
            .unwrap();
            let query = Query {
                scope: Scope::Smart(&set),
                filter: &filter,
                rating: &rating,
                sort: SortBy::Name,
                descending: false,
                connected: &[VOLUME.into()],
                limit: None,
            };
            let hits = reader.query(&query).unwrap();
            assert_eq!(hit_names(&hits), expected);
            assert_same_hits(
                &reader.hit_list(&query).unwrap(),
                &hits,
                false,
                "tab search",
            );
        }
    }

    #[test]
    fn list_and_query_agree_with_limits_sorts_links_and_disconnected_volumes() {
        let directory = TestDir::new("smart-list");
        let reader = catalog(&directory);
        let set = RuleSet::new(Match::Any, vec![Rule::AnyText("raw".into()), red()]).unwrap();
        for sort in [
            SortBy::Name,
            SortBy::Capture,
            SortBy::Modified,
            SortBy::Rating,
            SortBy::Type,
        ] {
            for descending in [false, true] {
                for limit in [None, Some(2)] {
                    let query = Query {
                        scope: Scope::Smart(&set),
                        filter: &Filter::default(),
                        rating: &rating_filter::Filter::default(),
                        sort,
                        descending,
                        connected: &[VOLUME.into()],
                        limit,
                    };
                    let online = reader.query(&query).unwrap();
                    let offline = reader.query_with_offline(&query).unwrap();
                    assert_eq!((online.not_connected, online.missing), (1, 1));
                    assert_eq!(offline.total, online.total + 1);
                    assert_same_hits(
                        &reader.hit_list(&query).unwrap(),
                        &online,
                        false,
                        "connected",
                    );
                    let list = reader.hit_list_with_offline(&query).unwrap();
                    assert_same_hits(&list, &offline, false, "with offline");
                    if limit.is_none() {
                        assert_eq!(reader.smart_count(&set).unwrap(), list.hits.len() as u64);
                        assert_eq!(list.links.len(), 1);
                    } else {
                        assert_eq!(list.hits.len(), 2);
                    }
                }
            }
        }
    }

    #[test]
    fn folder_rules_use_exact_components_and_volume_and_allow_absent_folders() {
        let directory = TestDir::new("smart-folder");
        let reader = directory.write(
            [
                (VOLUME, "Sommar", "a"),
                (VOLUME, r"Sommar\Juni", "b"),
                (VOLUME, "Sommar 2", "c"),
                (VOLUME, "sommar", "d"),
                (OTHER_VOLUME, "Sommar", "e"),
            ]
            .into_iter()
            .map(|(volume, path, name)| {
                Change::Upsert(ImageRecord {
                    volume_key: volume.into(),
                    folder: path.into(),
                    ..image(name)
                })
            })
            .collect(),
        );
        let summer = folder(VOLUME, "Sommar");
        let absent = folder(VOLUME, "Winter");
        let found =
            |mode, rules: &[Rule]| names(&reader, mode, rules).into_iter().collect::<Vec<_>>();
        assert_eq!(found(Match::All, std::slice::from_ref(&summer)), ["a", "b"]);
        assert_eq!(
            found(Match::All, &[folder(VOLUME, "")]),
            ["a", "b", "c", "d"]
        );
        for mode in [Match::All, Match::Any] {
            assert!(found(mode, std::slice::from_ref(&absent)).is_empty());
        }
        assert_eq!(
            found(Match::None, std::slice::from_ref(&absent)),
            ["a", "b", "c", "d", "e"]
        );
        let pair = [summer, absent];
        assert!(found(Match::All, &pair).is_empty());
        assert_eq!(found(Match::Any, &pair), ["a", "b"]);
        assert_eq!(found(Match::None, &pair), ["c", "d", "e"]);
    }

    #[test]
    fn value_lists_follow_any_none_folder_and_capture_range() {
        let directory = TestDir::new("smart-values");
        let reader = catalog(&directory);
        let counts = |mode, rules: &[Rule], range| {
            let set = RuleSet::new(mode, rules.to_vec()).unwrap();
            reader
                .value_counts_in(Field::Camera, Scope::Smart(&set), range)
                .unwrap()
        };
        let rules = [red(), folder(OTHER_VOLUME, "")];
        assert_eq!(
            counts(Match::Any, &rules, None),
            [("Ridge".into(), 1), ("ÅSA".into(), 2)]
        );
        assert_eq!(
            counts(Match::Any, &rules, Some((100, 100))),
            [("ÅSA".into(), 2)]
        );
        assert_eq!(
            counts(Match::None, &rules, Some((102, 103))),
            [("Coast".into(), 1), ("åsa".into(), 1)]
        );
        assert_eq!(
            counts(Match::All, &[folder(VOLUME, "elsewhere")], None),
            [("åsa".into(), 1)]
        );
    }

    #[test]
    fn moving_dates_find_the_same_images_in_the_catalog_as_in_a_folder() {
        let day = |year, month, day| day_number(year, month, day).unwrap();
        let today = day(2024, 3, 1);
        let last_7 = MovingDate::LastDays(DayCount::new(7).unwrap());
        for (moving, first, last) in [
            (MovingDate::ThisYear, day(2024, 1, 1), day(2024, 12, 31)),
            (MovingDate::LastYear, day(2023, 1, 1), day(2023, 12, 31)),
            (last_7, day(2024, 2, 24), today),
        ] {
            let directory = TestDir::new(&format!("smart-moving-{first}-{last}"));
            let (start, end) = (first * 86_400, last * 86_400 + 86_399);
            let dated = |name: &str, seconds| ImageRecord {
                capture_time: Some(seconds),
                ..image(name)
            };
            let records = [
                dated("before.jpg", start - 1),
                dated("first.jpg", start),
                dated("last.jpg", end),
                dated("after.jpg", end + 1),
                image("undated.jpg"),
                ImageRecord {
                    unreadable: true,
                    ..dated("broken.jpg", start)
                },
            ];
            let reader = directory.write(records.iter().cloned().map(Change::Upsert).collect());
            let row = moving.row(today).unwrap();
            let mut filter = Filter::default();
            filter.push(row.clone());
            let in_folder = |wanted: bool| -> BTreeSet<String> {
                records
                    .iter()
                    .filter(|record| filter.matches(&image_values(record)) == wanted)
                    .map(|record| record.file_name.clone())
                    .collect()
            };
            let rules = [Rule::Row(row)];
            let found = names(&reader, Match::All, &rules);
            assert_eq!(found, ["first.jpg", "last.jpg"].map(String::from).into());
            assert_eq!(found, in_folder(true), "{moving:?}");
            let rest = names(&reader, Match::None, &rules);
            assert_eq!(
                rest,
                ["after.jpg", "before.jpg", "broken.jpg", "undated.jpg"]
                    .map(String::from)
                    .into()
            );
            assert_eq!(rest, in_folder(false), "{moving:?}");
        }
    }

    /// Overlapping sets of All, Any and None. In `catalog` they find: ÅSA.RAW and offline.raw;
    /// lake.tif, ridge.jpg and åsa.raw; the images without a readable ISO; and offline.raw with
    /// the red images.
    fn group_sets() -> Vec<RuleSet> {
        let iso = |condition| row(Field::Iso, condition);
        [
            (
                Match::All,
                vec![
                    iso(Condition::Between(9.5, 10.5)),
                    Rule::AnyText("raw ås".into()),
                    row(Field::Camera, Condition::Is("åsa".into())),
                ],
            ),
            (
                Match::Any,
                vec![
                    Rule::AnyText("lake".into()),
                    folder(VOLUME, "elsewhere"),
                    iso(Condition::Between(11.0, 11.0)),
                ],
            ),
            (
                Match::None,
                vec![iso(Condition::AtLeast(0.5)), folder(OTHER_VOLUME, "photos")],
            ),
            (Match::Any, vec![folder(OTHER_VOLUME, ""), red()]),
        ]
        .into_iter()
        .map(|(mode, rules)| RuleSet::new(mode, rules).unwrap())
        .collect()
    }

    /// The group's sets by their place in `group_sets`, some more than once.
    const GROUPS: [&[usize]; 10] = [
        &[0],
        &[1],
        &[2],
        &[3],
        &[0, 1],
        &[1, 0],
        &[2, 0, 3],
        &[1, 3, 1],
        &[0, 1, 2, 3],
        &[3, 2, 1, 0],
    ];

    fn hit_key(hit: &Hit) -> (String, String, String) {
        (
            hit.volume_key.clone(),
            hit.folder.clone(),
            hit.file_name.clone(),
        )
    }

    /// A tab's search text, stars, labels and rows.
    fn tab_filters() -> [(Filter, rating_filter::Filter); 3] {
        let mut rows = Filter::default();
        rows.set_search("raw");
        rows.push(Row::new(Field::Iso, Condition::AtMost(12.0)).unwrap());
        let mut labels = LabelFilter::only(LabelChoice::Label("Red"));
        labels.toggle(LabelChoice::NoLabel);
        let rating = rating_filter::Filter {
            stars: StarFilter::Stars(3),
            condition: StarCondition::AtMost,
            label: labels,
        };
        [
            (Filter::default(), rating_filter::Filter::default()),
            (rows, rating_filter::Filter::default()),
            (Filter::default(), rating),
        ]
    }

    #[test]
    fn a_group_lists_and_counts_once_each_image_that_a_set_finds() {
        let directory = TestDir::new("group-lists");
        let reader = catalog(&directory);
        let all_sets = group_sets();
        let both = [VOLUME.to_owned(), OTHER_VOLUME.to_owned()];
        for (filter, rating) in &tab_filters() {
            for connected in [&both[..1], &both[..], &[]] {
                let search = Query {
                    scope: Scope::Search,
                    filter,
                    rating,
                    sort: SortBy::Capture,
                    descending: true,
                    connected,
                    limit: None,
                };
                let single: Vec<_> = all_sets
                    .iter()
                    .map(|set| {
                        reader
                            .query_with_offline(&Query {
                                scope: Scope::Smart(set),
                                ..search
                            })
                            .unwrap()
                    })
                    .collect();
                for group in GROUPS {
                    let sets: Vec<_> = group.iter().map(|&n| all_sets[n].clone()).collect();
                    let scope = Scope::SmartGroup(&sets);
                    let found: BTreeSet<_> = group
                        .iter()
                        .flat_map(|&n| single[n].hits.iter().map(hit_key))
                        .collect();
                    // The catalog has one Missing image.
                    let missing = group.iter().map(|&n| single[n].missing).max().unwrap();
                    let not_connected = found
                        .iter()
                        .filter(|(volume, ..)| !connected.contains(volume))
                        .count() as u64;
                    if filter.rows().is_empty() && rating.stars == StarFilter::All {
                        let count = found.len() as u64;
                        assert_eq!(reader.smart_group_count(&sets).unwrap(), count);
                        let (with_exports, _) =
                            reader.smart_group_count_with_exports(&sets).unwrap();
                        assert_eq!(with_exports, count);
                    }
                    for offline in [false, true] {
                        let shown = |query: &Query<'_>| -> Vec<_> {
                            let hits = if offline {
                                reader.query_with_offline(query)
                            } else {
                                reader.query(query)
                            };
                            let hits = hits.unwrap().hits;
                            hits.iter()
                                .map(hit_key)
                                .filter(|key| found.contains(key))
                                .collect()
                        };
                        let newest = shown(&search);
                        for (sort, descending) in [
                            (SortBy::Name, false),
                            (SortBy::Capture, true),
                            (SortBy::Rating, true),
                        ] {
                            let ordered = shown(&Query {
                                sort,
                                descending,
                                ..search
                            });
                            for limit in [None, Some(2)] {
                                let context = format!(
                                    "{group:?} {connected:?} {offline} {sort:?} {limit:?} \
                                     {filter:?} {rating:?}"
                                );
                                let query = Query {
                                    scope,
                                    sort,
                                    descending,
                                    limit,
                                    ..search
                                };
                                let (hits, list) = if offline {
                                    (
                                        reader.query_with_offline(&query).unwrap(),
                                        reader.hit_list_with_offline(&query).unwrap(),
                                    )
                                } else {
                                    (
                                        reader.query(&query).unwrap(),
                                        reader.hit_list(&query).unwrap(),
                                    )
                                };
                                assert_same_hits(&list, &hits, false, &context);
                                let kept =
                                    &newest[..limit.unwrap_or(newest.len()).min(newest.len())];
                                let expected: Vec<_> = ordered
                                    .iter()
                                    .filter(|key| kept.contains(key))
                                    .cloned()
                                    .collect();
                                let keys: Vec<_> = hits.hits.iter().map(hit_key).collect();
                                assert_eq!(keys, expected, "{context}");
                                assert_eq!(
                                    (hits.total, hits.not_connected, hits.missing),
                                    (newest.len() as u64, not_connected, missing),
                                    "{context}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_groups_images_are_those_of_its_sets_also_without_a_value() {
        let directory = TestDir::new("group-names");
        let reader = catalog(&directory);
        let sets = group_sets();
        let found = |sets: &[RuleSet]| {
            let hits = reader
                .query_with_offline(&Query {
                    scope: Scope::SmartGroup(sets),
                    filter: &Filter::default(),
                    rating: &rating_filter::Filter::default(),
                    sort: SortBy::Capture,
                    descending: false,
                    connected: &[VOLUME.into()],
                    limit: None,
                })
                .unwrap();
            assert_eq!(hits.missing, u64::from(sets[0] == group_sets()[0]));
            let mut names: Vec<_> = hits.hits.into_iter().map(|hit| hit.file_name).collect();
            names.sort();
            names
        };
        let no_iso = [
            "bare.jpg",
            "broken.raw",
            "field.dng",
            "slope.tif",
            "unknown.raw",
            "unreadable.raw",
            "wave.raw",
        ];
        assert_eq!(found(&sets[..1]), ["offline.raw", "ÅSA.RAW"]);
        assert_eq!(found(&sets[1..2]), ["lake.tif", "ridge.jpg", "åsa.raw"]);
        assert_eq!(found(&sets[2..3]), no_iso);
        assert_eq!(
            found(&sets[3..]),
            ["broken.raw", "offline.raw", "ridge.jpg", "ÅSA.RAW"]
        );
        let mut every: Vec<_> = ["lake.tif", "offline.raw", "ridge.jpg", "ÅSA.RAW", "åsa.raw"]
            .into_iter()
            .chain(no_iso)
            .collect();
        every.sort();
        assert_eq!(found(&sets), every);
    }

    #[test]
    fn a_group_of_no_sets_finds_no_image() {
        let directory = TestDir::new("group-empty");
        let reader = catalog(&directory);
        assert_eq!(reader.smart_group_count(&[]).unwrap(), 0);
        let (count, links) = reader.smart_group_count_with_exports(&[]).unwrap();
        assert_eq!((count, links.len()), (0, 0));
        for range in [None, Some((0, 200))] {
            let values = reader.value_counts_in(Field::Camera, Scope::SmartGroup(&[]), range);
            assert_eq!(values.unwrap(), []);
        }
        for (filter, rating) in &tab_filters() {
            for connected in [&[VOLUME.to_owned()][..], &[]] {
                for limit in [None, Some(2)] {
                    let query = Query {
                        scope: Scope::SmartGroup(&[]),
                        filter,
                        rating,
                        sort: SortBy::Name,
                        descending: false,
                        connected,
                        limit,
                    };
                    for hits in [reader.query(&query), reader.query_with_offline(&query)] {
                        let hits = hits.unwrap();
                        assert!(hits.hits.is_empty());
                        assert_eq!((hits.total, hits.not_connected, hits.missing), (0, 0, 0));
                    }
                    for list in [
                        reader.hit_list(&query),
                        reader.hit_list_with_offline(&query),
                    ] {
                        let list = list.unwrap();
                        assert!(list.hits.is_empty());
                        assert_eq!((list.total, list.not_connected, list.missing), (0, 0, 0));
                    }
                }
            }
        }
    }

    #[test]
    fn a_group_of_one_set_once_or_twice_answers_as_the_set_alone() {
        let directory = TestDir::new("group-one");
        let reader = catalog(&directory);
        let links = |found: (u64, Vec<SmartExport>)| {
            let links: Vec<_> = found
                .1
                .into_iter()
                .map(|link| (link.original, link.export, link.original_name, link.program))
                .collect();
            (found.0, links)
        };
        // The only set that finds both ends of a link.
        let linked = RuleSet::new(
            Match::Any,
            vec![
                red(),
                row(Field::FileName, Condition::Is("bare.jpg".into())),
            ],
        )
        .unwrap();
        for set in group_sets().into_iter().chain([linked.clone()]) {
            let alone = links(reader.smart_count_with_exports(&set).unwrap());
            assert_eq!(alone.1.len(), usize::from(set == linked));
            for group in [vec![set.clone()], vec![set.clone(); 2]] {
                assert_eq!(
                    reader.smart_group_count(&group).unwrap(),
                    reader.smart_count(&set).unwrap()
                );
                assert_eq!(
                    links(reader.smart_group_count_with_exports(&group).unwrap()),
                    alone
                );
                for field in [Field::Camera, Field::Keywords] {
                    for range in [None, Some((100, 101))] {
                        assert_eq!(
                            reader
                                .value_counts_in(field, Scope::SmartGroup(&group), range)
                                .unwrap(),
                            reader
                                .value_counts_in(field, Scope::Smart(&set), range)
                                .unwrap()
                        );
                    }
                }
                for (filter, rating) in &tab_filters() {
                    let query = Query {
                        scope: Scope::Smart(&set),
                        filter,
                        rating,
                        sort: SortBy::Name,
                        descending: false,
                        connected: &[VOLUME.into()],
                        limit: None,
                    };
                    let list = reader.hit_list_with_offline(&Query {
                        scope: Scope::SmartGroup(&group),
                        ..query
                    });
                    assert_same_hits(
                        &list.unwrap(),
                        &reader.query_with_offline(&query).unwrap(),
                        false,
                        &format!("{group:?}"),
                    );
                }
            }
        }
    }

    #[test]
    fn a_groups_links_join_images_that_different_sets_find() {
        let directory = TestDir::new("group-links");
        let red = |name: &str| ImageRecord {
            label: Some("Red".into()),
            ..image(name)
        };
        let five = |name: &str| rated(VOLUME, "photos", name, true);
        let chained = red("b.tif");
        let mut changes = Vec::new();
        for (original, export) in [
            (five("a.raw"), red("a.jpg")),
            (five("b.raw"), chained.clone()),
            (chained, five("b.jpg")),
            // No set finds this original.
            (image("c.raw"), red("c.jpg")),
        ] {
            changes.extend([
                Change::Upsert(original.clone()),
                Change::Upsert(export.clone()),
                set_links(&original, vec![export_link(0, &export.file_name)]),
            ]);
        }
        let reader = directory.write(changes);
        let label = Rule::Label(LabelFilter::only(LabelChoice::Label("Red")));
        let sets = [
            five_stars(),
            RuleSet::new(Match::Any, vec![label.clone(), label]).unwrap(),
        ];
        let originals = |sets: &[RuleSet]| {
            let (count, links) = reader.smart_group_count_with_exports(sets).unwrap();
            assert_eq!(count, reader.smart_group_count(sets).unwrap());
            let mut names: Vec<_> = links.into_iter().map(|link| link.original_name).collect();
            names.sort();
            (count, names)
        };
        assert_eq!(originals(&sets[..1]), (3, vec![]));
        assert_eq!(originals(&sets[1..]), (3, vec![]));
        assert_eq!(
            originals(&sets),
            (6, vec!["a.raw".into(), "b.raw".into(), "b.tif".into()])
        );
    }

    #[test]
    fn a_groups_value_lists_count_the_images_of_all_its_sets_once() {
        let directory = TestDir::new("group-values");
        let reader = catalog(&directory);
        let sets = group_sets();
        let mut reversed = sets.clone();
        reversed.reverse();
        for sets in [&sets, &reversed] {
            let counts = |field, range| {
                reader
                    .value_counts_in(field, Scope::SmartGroup(sets), range)
                    .unwrap()
            };
            assert_eq!(
                counts(Field::Camera, None),
                [("Lake".into(), 1), ("Ridge".into(), 1), ("ÅSA".into(), 3)]
            );
            assert_eq!(
                counts(Field::Camera, Some((100, 101))),
                [("Ridge".into(), 1), ("ÅSA".into(), 2)]
            );
            assert_eq!(
                counts(Field::Keywords, None),
                [
                    ("Lake".into(), 1),
                    ("Night".into(), 1),
                    ("Ridge".into(), 1),
                    ("ÅSA".into(), 3)
                ]
            );
        }
        // A Folder rule in a set after the first.
        assert_eq!(
            reader
                .value_counts_in(Field::Camera, Scope::SmartGroup(&sets[..2]), None)
                .unwrap(),
            [("Lake".into(), 1), ("Ridge".into(), 1), ("ÅSA".into(), 3)]
        );
    }

    /// The ways to search a group.
    #[derive(Clone, Copy, Debug)]
    enum Way {
        Count,
        CountWithExports,
        List,
        LimitedList,
        ListWithOffline,
        Query,
        LimitedQueryWithOffline,
        Values,
    }

    const WAYS: [Way; 8] = [
        Way::Count,
        Way::CountWithExports,
        Way::List,
        Way::LimitedList,
        Way::ListWithOffline,
        Way::Query,
        Way::LimitedQueryWithOffline,
        Way::Values,
    ];

    /// The number of images found.
    fn found_in(way: Way, reader: &Reader, sets: &[RuleSet]) -> Result<u64, CatalogError> {
        let limited = matches!(way, Way::LimitedList | Way::LimitedQueryWithOffline);
        let query = Query {
            scope: Scope::SmartGroup(sets),
            filter: &Filter::default(),
            rating: &rating_filter::Filter::default(),
            sort: SortBy::Name,
            descending: false,
            connected: &[VOLUME.into()],
            limit: limited.then_some(1000),
        };
        let listed = |list: HitList| {
            assert_eq!(list.hits.len() as u64, list.total);
            list.total
        };
        let hits = |hits: Hits| {
            assert_eq!(hits.hits.len() as u64, hits.total);
            hits.total
        };
        match way {
            Way::Count => reader.smart_group_count(sets),
            Way::CountWithExports => reader
                .smart_group_count_with_exports(sets)
                .map(|(count, _)| count),
            Way::List | Way::LimitedList => reader.hit_list(&query).map(listed),
            Way::ListWithOffline => reader.hit_list_with_offline(&query).map(listed),
            Way::Query => reader.query(&query).map(hits),
            Way::LimitedQueryWithOffline => reader.query_with_offline(&query).map(hits),
            Way::Values => reader
                .value_counts_in(Field::Camera, query.scope, None)
                .map(|values| values.into_iter().map(|(_, count)| count).sum()),
        }
    }

    #[test]
    fn a_group_of_200_sets_of_ten_rules_finds_the_images_of_every_set() {
        const SETS: u32 = 200;
        let directory = TestDir::new("group-200");
        let numbered = |n: u32| ImageRecord {
            camera: Some(format!("Camera {n}")),
            iso: Some(f64::from(n)),
            ..image(&format!("{n:03}.raw"))
        };
        let mut changes: Vec<_> = (0..=SETS).map(|n| Change::Upsert(numbered(n))).collect();
        changes.push(set_links(&numbered(0), vec![export_link(0, "001.raw")]));
        let reader = directory.write(changes);
        let sets: Vec<_> = (0..SETS)
            .map(|n| {
                let number = f64::from(n);
                let between = |a, b| row(Field::Iso, Condition::Between(a, b));
                let (mode, mut rules) = match n % 3 {
                    0 => (
                        Match::All,
                        vec![
                            between(number, number),
                            folder(VOLUME, "photos"),
                            Rule::AnyText(format!("{n:03} raw")),
                        ],
                    ),
                    1 => (
                        Match::Any,
                        vec![
                            folder(OTHER_VOLUME, "photos"),
                            Rule::AnyText("absent".into()),
                            between(number, number),
                        ],
                    ),
                    _ => (
                        Match::None,
                        vec![
                            between(-1.0, number - 0.5),
                            folder(VOLUME, "elsewhere"),
                            row(Field::Iso, Condition::AtLeast(number + 0.5)),
                        ],
                    ),
                };
                // The other rules change nothing in their set.
                while rules.len() < 10 {
                    let extra = 1000.0 + number + rules.len() as f64;
                    rules.push(match mode {
                        Match::All => row(Field::Iso, Condition::AtMost(extra)),
                        _ => row(Field::Iso, Condition::AtLeast(extra)),
                    });
                }
                RuleSet::new(mode, rules).unwrap()
            })
            .collect();
        for way in WAYS {
            assert_eq!(
                found_in(way, &reader, &sets),
                Ok(u64::from(SETS)),
                "{way:?}"
            );
        }
        let (_, links) = reader.smart_group_count_with_exports(&sets).unwrap();
        assert_eq!(links.len(), 1);
        let hits = reader
            .query(&Query {
                scope: Scope::SmartGroup(&sets),
                filter: &Filter::default(),
                rating: &rating_filter::Filter::default(),
                sort: SortBy::Name,
                descending: false,
                connected: &[VOLUME.into()],
                limit: None,
            })
            .unwrap();
        // The last image is the one that no set finds.
        let expected: Vec<_> = (0..SETS).map(|n| format!("{n:03}.raw")).collect();
        assert_eq!(hit_names(&hits), expected);
    }

    /// Finds for each way to search the largest group that SQLite takes, between the two sizes.
    /// Up to it the images of the first and the last rule are found; one more is an error.
    fn check_size_limit(
        test: &str,
        (taken, refused): (usize, usize),
        reason: &str,
        sets: impl Fn(usize) -> Vec<RuleSet>,
    ) {
        let directory = TestDir::new(test);
        let reader = directory.write(
            ["first.jpg", "last.jpg", "other.jpg"]
                .into_iter()
                .map(|name| {
                    Change::Upsert(ImageRecord {
                        camera: Some(name.into()),
                        ..image(name)
                    })
                })
                .collect(),
        );
        for way in WAYS {
            let answer = |size| found_in(way, &reader, &sets(size));
            let (mut taken, mut refused) = (taken, refused);
            assert_eq!(answer(taken), Ok(2), "{way:?}");
            while refused - taken > 1 {
                let middle = usize::midpoint(taken, refused);
                match answer(middle) {
                    Ok(found) => {
                        assert_eq!(found, 2, "{way:?} with {middle}");
                        taken = middle;
                    }
                    Err(_) => refused = middle,
                }
            }
            let Err(CatalogError::Sqlite(message)) = answer(refused) else {
                panic!("{way:?} with {refused}");
            };
            assert!(message.starts_with(reason), "{way:?}: {message}");
            assert!(message.len() < 100, "{way:?}: {message}");
        }
    }

    fn named(name: String) -> Rule {
        row(Field::FileName, Condition::Is(name))
    }

    #[test]
    fn a_group_of_too_many_sets_is_an_error_and_never_a_part_of_the_images() {
        check_size_limit(
            "group-depth",
            (950, 1050),
            "Expression tree is too large",
            |size| {
                (0..size)
                    .map(|n| {
                        let name = match n {
                            0 => "first.jpg".into(),
                            _ if n + 1 == size => "last.jpg".into(),
                            _ => format!("{n}.jpg"),
                        };
                        RuleSet::new(Match::All, vec![named(name)]).unwrap()
                    })
                    .collect()
            },
        );
    }

    #[test]
    fn a_group_with_too_many_values_is_an_error_without_the_sql() {
        check_size_limit(
            "group-values-limit",
            (32_700, 32_800),
            "too many SQL variables",
            |size| {
                let mut names: Vec<_> = (0..size).map(|n| format!("{n}.jpg")).collect();
                names.push("last.jpg".into());
                let list = Rule::Row(Row::new(Field::Camera, Condition::OneOf(names)).unwrap());
                vec![
                    RuleSet::new(Match::All, vec![named("first.jpg".into())]).unwrap(),
                    RuleSet::new(Match::Any, vec![list]).unwrap(),
                ]
            },
        );
    }
}
