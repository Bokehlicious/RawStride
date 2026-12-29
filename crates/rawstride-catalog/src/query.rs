use std::{
    collections::{HashMap, HashSet},
    slice::from_ref,
};

use rawstride_core::{
    filter::{Condition, Field, Filter, ImageValues, Row, Value},
    normalized_text,
    rating_filter::{self, LABEL_CHOICES, LabelChoice, StarCondition, StarFilter},
    smart_collection::{Match, Rule, RuleSet},
};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter, types::Value as SqlValue};

use crate::{
    CatalogError, EditorLink, ImageRecord, LanguageField, Reader, from_sqlite,
    reader::{read_count, search_condition},
    schema::path_under_root,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Capture,
    Modified,
    Type,
    Rating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope<'a> {
    Search,
    /// The collection before applying the tab's own filters.
    Smart(&'a RuleSet),
    /// The images that at least one of the sets finds, each once, before applying the tab's
    /// own filters. No set finds no image.
    SmartGroup(&'a [RuleSet]),
    /// The folder and its descendants on this volume, using exact path spelling.
    /// An empty folder covers the whole volume.
    Folder {
        volume_key: &'a str,
        folder: &'a str,
    },
    LastImport,
    Undated,
    Missing,
    Unreadable,
}

#[derive(Debug)]
pub struct Query<'a> {
    pub scope: Scope<'a>,
    pub filter: &'a Filter,
    pub rating: &'a rating_filter::Filter,
    pub sort: SortBy,
    pub descending: bool,
    pub connected: &'a [String],
    pub limit: Option<usize>,
}

#[derive(Debug)]
pub struct Hit {
    pub volume_key: String,
    pub connected: bool,
    pub folder: String,
    pub file_name: String,
    pub stars: Option<i8>,
    pub label: Option<String>,
    pub orientation: Option<u16>,
    pub xmp_capture_time: Option<String>,
    /// Latitude and longitude in signed decimal degrees.
    pub position: Option<(f64, f64)>,
    pub unreadable: bool,
    pub values: ImageValues,
    /// Editor links in position order.
    pub links: Vec<HitLink>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitLink {
    pub link: EditorLink,
    /// The stored `preserved_name` of the export's own image row: `Some("")` read and
    /// absent, `Some(name)` the value; `None` when the link has no export, the export is
    /// not an image row of the catalog, its value is NULL (never read, or unreadable), or
    /// its row is Missing.
    pub export_preserved: Option<String>,
}

#[derive(Debug)]
pub struct Hits {
    pub hits: Vec<Hit>,
    pub total: u64,
    pub not_connected: u64,
    pub missing: u64,
}

/// Every hit of a query by path, stored compactly: each volume and folder once.
#[derive(Debug, Default)]
pub struct HitList {
    /// Each volume of the hits once, in the order first met.
    pub volumes: Vec<HitVolume>,
    /// Each folder of the hits once, in the order first met.
    pub folders: Vec<HitFolder>,
    /// The hits in the query's order.
    pub hits: Vec<HitEntry>,
    /// The editor links of the hits that have any, by index into `hits`, in hit order.
    pub links: Vec<(u32, Vec<HitLink>)>,
    pub total: u64,
    pub not_connected: u64,
    pub missing: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitVolume {
    pub volume_key: String,
    /// Whether the volume key is in the query's `connected`.
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitFolder {
    /// The index into `HitList::volumes`.
    pub volume: u32,
    /// The folder's path from the volume's root, as stored.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitEntry {
    /// The index into `HitList::folders`.
    pub folder: u32,
    pub file_name: String,
    pub flags: HitFlags,
    /// Latitude and longitude in signed decimal degrees.
    pub position: Option<(f64, f64)>,
}

/// A hit's Missing, unreadable and rejected (stars −1) flags in one byte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HitFlags(u8);

impl HitFlags {
    const MISSING: u8 = 1;
    const UNREADABLE: u8 = 2;
    const REJECTED: u8 = 4;

    pub fn new(missing: bool, unreadable: bool, rejected: bool) -> Self {
        Self(
            (u8::from(missing) * Self::MISSING)
                | (u8::from(unreadable) * Self::UNREADABLE)
                | (u8::from(rejected) * Self::REJECTED),
        )
    }

    pub fn missing(self) -> bool {
        self.0 & Self::MISSING != 0
    }

    pub fn unreadable(self) -> bool {
        self.0 & Self::UNREADABLE != 0
    }

    pub fn rejected(self) -> bool {
        self.0 & Self::REJECTED != 0
    }
}

impl HitList {
    /// The sum of the capacities, in bytes, of every `String` and `Vec` the list holds.
    pub fn heap_bytes(&self) -> usize {
        fn bytes<T>(capacity: usize) -> usize {
            capacity.saturating_mul(size_of::<T>())
        }
        fn text(text: Option<&String>) -> usize {
            text.map_or(0, String::capacity)
        }
        let volumes: usize = self
            .volumes
            .iter()
            .map(|volume| volume.volume_key.capacity())
            .sum();
        let folders: usize = self
            .folders
            .iter()
            .map(|folder| folder.path.capacity())
            .sum();
        let hits: usize = self.hits.iter().map(|hit| hit.file_name.capacity()).sum();
        let links: usize = self
            .links
            .iter()
            .map(|(_, links)| {
                bytes::<HitLink>(links.capacity())
                    + links
                        .iter()
                        .map(|hit_link| {
                            hit_link.link.program.capacity()
                                + text(hit_link.link.edit_file.as_ref())
                                + text(hit_link.link.export_file.as_ref())
                                + text(hit_link.export_preserved.as_ref())
                        })
                        .sum::<usize>()
            })
            .sum();
        bytes::<HitVolume>(self.volumes.capacity())
            + volumes
            + bytes::<HitFolder>(self.folders.capacity())
            + folders
            + bytes::<HitEntry>(self.hits.capacity())
            + hits
            + bytes::<(u32, Vec<HitLink>)>(self.links.capacity())
            + links
    }
}

/// An image of the catalog by path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HitKey {
    pub volume_key: String,
    /// The folder's path from the volume's root, as stored.
    pub folder: String,
    pub file_name: String,
}

/// The values of one image that a hit list leaves out.
#[derive(Debug, Clone, PartialEq)]
pub struct HitDetails {
    pub stars: Option<i8>,
    pub label: Option<String>,
    pub orientation: Option<u16>,
    pub xmp_capture_time: Option<String>,
    pub unreadable: bool,
    pub missing: bool,
    pub values: ImageValues,
}

const TEXT_FIELDS: [(Field, &str); 14] = [
    (Field::FileName, "file_name"),
    (Field::FileType, "file_type"),
    (Field::Camera, "camera"),
    (Field::Lens, "lens"),
    (Field::Title, "title"),
    (Field::Headline, "headline"),
    (Field::Description, "description"),
    (Field::Keywords, "keywords"),
    (Field::PersonShown, "person_shown"),
    (Field::Creator, "creator"),
    (Field::CopyrightNotice, "copyright_notice"),
    (Field::City, "city"),
    (Field::Country, "country"),
    (Field::Location, "location"),
];

/// Reconstructs the filter values for a catalog record, marking both groups read.
pub fn image_values(record: &ImageRecord) -> ImageValues {
    let (capture, numbers) = if record.unreadable {
        (None, [None; 4])
    } else {
        (
            record.capture_time,
            [
                record.focal_length,
                record.aperture,
                record.exposure_time,
                record.iso,
            ],
        )
    };
    let mut values = values_with_numbers(&record.file_name, capture, numbers);
    if record.unreadable {
        return values;
    }

    for (field, text) in [
        (Field::FileType, &record.file_type),
        (Field::Camera, &record.camera),
        (Field::Lens, &record.lens),
        (Field::Headline, &record.headline),
        (Field::City, &record.city),
        (Field::Country, &record.country),
        (Field::Location, &record.location),
    ] {
        set_texts(
            &mut values,
            field,
            clean_texts(text.iter().map(String::as_str)),
        );
    }
    for (field, language_field, shown) in [
        (Field::Title, LanguageField::Title, &record.title),
        (
            Field::Description,
            LanguageField::Description,
            &record.description,
        ),
        (
            Field::CopyrightNotice,
            LanguageField::CopyrightNotice,
            &record.copyright_notice,
        ),
    ] {
        let texts = shown
            .iter()
            .map(String::as_str)
            .chain(record.language_texts(language_field));
        set_texts(&mut values, field, clean_texts(texts));
    }
    for (field, texts) in [
        (Field::PersonShown, &record.person_shown),
        (Field::Creator, &record.creators),
    ] {
        set_texts(
            &mut values,
            field,
            clean_texts(texts.iter().map(String::as_str)),
        );
    }
    let mut seen = HashSet::new();
    let keywords = record
        .keywords
        .iter()
        .map(String::as_str)
        .filter(|text| seen.insert(*text));
    set_texts(&mut values, Field::Keywords, clean_texts(keywords));
    values
}

fn values_with_numbers(
    file_name: &str,
    capture: Option<i64>,
    numbers: [Option<f64>; 4],
) -> ImageValues {
    let exif = [
        Field::FocalLength,
        Field::Aperture,
        Field::ExposureTime,
        Field::Iso,
    ]
    .into_iter()
    .zip(numbers)
    .filter_map(|(field, number)| Some((field, Value::Number(number.filter(|n| n.is_finite())?))))
    .chain(capture.map(|seconds| (Field::CaptureDate, Value::Date(seconds))))
    .collect();
    let mut values = ImageValues::new(file_name);
    values.set_exif(exif);
    values.set_iptc(Vec::new());
    values
}

fn clean_texts<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    texts
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .collect()
}

fn set_texts(values: &mut ImageValues, field: Field, mut texts: Vec<String>) {
    let value = match (field, texts.as_slice()) {
        (_, []) => return,
        // The writer's order and the schema migration's order can differ.
        (Field::Keywords, _) => {
            texts.sort_unstable();
            Value::List(texts)
        }
        (Field::PersonShown | Field::Creator, _) => Value::List(texts),
        (_, [text]) => Value::Text(text.clone()),
        _ => Value::List(texts),
    };
    values.set_value(field, Some(value));
}

/// An editor link whose two ends both match a smart collection.
/// The image ids are meaningful only within this snapshot.
#[derive(Debug)]
pub struct SmartExport {
    pub original: i64,
    pub export: i64,
    pub original_name: String,
    pub program: String,
    pub preserved: Option<String>,
}

/// Leaves out the SQL that rusqlite adds to a refused statement's message, which for many
/// rules is too long to show.
fn search_error(error: rusqlite::Error) -> CatalogError {
    from_sqlite(match error {
        rusqlite::Error::SqlInputError { error, msg, .. } => {
            rusqlite::Error::SqliteFailure(error, Some(msg))
        }
        error => error,
    })
}

fn smart_sql(sets: &[RuleSet], projection: &str) -> (String, Vec<SqlValue>) {
    let mut conditions = Conditions::default();
    conditions.push_sets(sets);
    let predicate = conditions.clauses.join(" AND ");
    (
        format!(
            "SELECT {projection} FROM images AS i {FOLDER_JOINS}
              WHERE i.missing = 0 AND {predicate}"
        ),
        conditions.params,
    )
}

/// A link without a subfolder names a file in its original's own folder, which
/// `export_location` gives as the same path on the same volume.
pub(crate) const SMART_EXPORT_BESIDE: &str = "SELECT e.id, o.file_name, e.preserved_name
     FROM images AS o CROSS JOIN images AS e ON e.folder_id = o.folder_id AND e.file_name = ?2
     WHERE o.id = ?1";

/// Finds the links whose original and export are both among `ids`, which are sorted.
/// Only links from an original among them cost a lookup.
fn smart_exports(connection: &Connection, ids: &[i64]) -> rusqlite::Result<Vec<SmartExport>> {
    let mut exports = Vec::new();
    if ids.is_empty() {
        return Ok(exports);
    }
    let found = |id: &i64| ids.binary_search(id).is_ok();
    let mut links = connection.prepare(
        "SELECT image_id, program, export_file FROM editor_links WHERE export_file IS NOT NULL",
    )?;
    let mut beside = connection.prepare(SMART_EXPORT_BESIDE)?;
    let mut original_place = connection.prepare(
        "SELECT i.file_name, f.volume_id, f.path FROM images AS i
         JOIN folders AS f ON f.id = i.folder_id WHERE i.id = ?",
    )?;
    let mut below = connection.prepare(
        "SELECT i.id, i.preserved_name FROM images AS i JOIN folders AS f ON f.id = i.folder_id
         WHERE f.volume_id = ? AND f.path = ? AND i.file_name = ?",
    )?;
    let mut rows = links.query([])?;
    while let Some(row) = rows.next()? {
        let original = row.get::<_, i64>(0)?;
        if !found(&original) {
            continue;
        }
        let file: String = row.get(2)?;
        let target = if file.contains('\\') {
            let (original_name, volume, path) = original_place.query_row([original], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            let (folder, name) = export_location(&path, &file);
            below
                .query_row(params![volume, folder, name], |r| {
                    Ok((r.get::<_, i64>(0)?, original_name, r.get(1)?))
                })
                .optional()?
        } else {
            beside
                .query_row(params![original, file], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?
        };
        if let Some((export, original_name, preserved)) = target.filter(|(id, _, _)| found(id)) {
            exports.push(SmartExport {
                original,
                export,
                original_name,
                program: row.get(1)?,
                preserved,
            });
        }
    }
    Ok(exports)
}

impl Reader {
    /// Counts all matching non-Missing images, including disconnected volumes.
    pub fn smart_count(&self, rules: &RuleSet) -> Result<u64, CatalogError> {
        self.smart_group_count(from_ref(rules))
    }

    /// Counts as `smart_count` the images that at least one of the sets finds, each once.
    pub fn smart_group_count(&self, sets: &[RuleSet]) -> Result<u64, CatalogError> {
        let (sql, params) = smart_sql(sets, "COUNT(*)");
        self.connection
            .query_row(&sql, params_from_iter(params), |row| read_count(row, 0))
            .map_err(search_error)
    }

    /// Counts the matches and finds links between them in the same read snapshot.
    pub fn smart_count_with_exports(
        &self,
        rules: &RuleSet,
    ) -> Result<(u64, Vec<SmartExport>), CatalogError> {
        self.smart_group_count_with_exports(from_ref(rules))
    }

    /// Counts as `smart_count_with_exports` the images that at least one of the sets finds.
    /// The two ends of a link can be found by different sets.
    pub fn smart_group_count_with_exports(
        &self,
        sets: &[RuleSet],
    ) -> Result<(u64, Vec<SmartExport>), CatalogError> {
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(from_sqlite)?;
        let (sql, params) = smart_sql(sets, "i.id");
        let mut ids = transaction
            .prepare(&sql)
            .map_err(search_error)?
            .query_map(params_from_iter(params), |row| row.get::<_, i64>(0))
            .map_err(from_sqlite)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(from_sqlite)?;
        // The search gives the ids in whatever order its plan reads the images.
        if !ids.is_sorted() {
            ids.sort_unstable();
        }
        let exports = smart_exports(&transaction, &ids).map_err(from_sqlite)?;
        transaction.commit().map_err(from_sqlite)?;
        Ok((ids.len() as u64, exports))
    }

    /// Reads the ordered matches up to the limit, their values and editor links, and
    /// the counts in one snapshot.
    pub fn query(&self, query: &Query<'_>) -> Result<Hits, CatalogError> {
        self.query_in_snapshot(query, false)
    }

    /// Also includes matches on disconnected volumes, except in Missing and Unreadable scopes.
    pub fn query_with_offline(&self, query: &Query<'_>) -> Result<Hits, CatalogError> {
        self.query_in_snapshot(query, true)
    }

    fn query_in_snapshot(&self, query: &Query<'_>, offline: bool) -> Result<Hits, CatalogError> {
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(from_sqlite)?;
        let hits = read_hits(&transaction, query, offline).map_err(search_error)?;
        transaction.commit().map_err(from_sqlite)?;
        Ok(hits)
    }

    /// Reads the same hits in the same order as `query`, by path only, with their
    /// editor links and the counts, in one snapshot.
    pub fn hit_list(&self, query: &Query<'_>) -> Result<HitList, CatalogError> {
        self.hit_list_in_snapshot(query, false)
    }

    /// Reads the same hits in the same order as `query_with_offline`, as `hit_list` does.
    pub fn hit_list_with_offline(&self, query: &Query<'_>) -> Result<HitList, CatalogError> {
        self.hit_list_in_snapshot(query, true)
    }

    fn hit_list_in_snapshot(
        &self,
        query: &Query<'_>,
        offline: bool,
    ) -> Result<HitList, CatalogError> {
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(from_sqlite)?;
        let list = read_hit_list(&transaction, query, offline).map_err(|error| match error {
            ListError::Sqlite(error) => search_error(error),
            ListError::TooLarge => CatalogError::InvalidRecord("hit list index".into()),
        })?;
        transaction.commit().map_err(from_sqlite)?;
        Ok(list)
    }

    /// Reads, in one snapshot and in the keys' order, the details of each image, `None`
    /// for a key with no image in the catalog.
    pub fn hit_details(&self, keys: &[HitKey]) -> Result<Vec<Option<HitDetails>>, CatalogError> {
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(from_sqlite)?;
        let details = read_hit_details(&transaction, keys).map_err(from_sqlite)?;
        transaction.commit().map_err(from_sqlite)?;
        Ok(details)
    }

    /// Counts the images per value of a field with a value list over the whole catalog,
    /// Missing and unreadable images left out. Values that differ only in case are one entry,
    /// counted once per image and shown in the spelling most images have (ties by byte order),
    /// in the order of the normalised value.
    pub fn value_counts(&self, field: Field) -> Result<Vec<(String, u64)>, CatalogError> {
        self.value_counts_in(field, Scope::Search, None)
    }

    /// Counts values in a catalog scope, optionally within an inclusive capture-time range.
    /// Unreadable images are excluded, and missing images count only in the Missing scope.
    pub fn value_counts_in(
        &self,
        field: Field,
        scope: Scope<'_>,
        captured: Option<(i64, i64)>,
    ) -> Result<Vec<(String, u64)>, CatalogError> {
        let Some((_, name)) = TEXT_FIELDS
            .iter()
            .find(|(candidate, _)| field.has_value_list() && *candidate == field)
        else {
            return Ok(Vec::new());
        };
        read_value_counts(&self.connection, name, scope, captured).map_err(search_error)
    }
}

// Scan images in id order and read each image's values by primary key so both
// tables are read nearly in sequence. Sort only the distinct values in Rust.
pub(crate) const VALUE_COUNT_ROWS: &str = "SELECT iv.image_id, iv.normalized, iv.text
     FROM images AS i CROSS JOIN image_values AS iv ON iv.image_id = i.id AND iv.field = ?1
     WHERE i.missing = 0 AND i.unreadable = 0
     ORDER BY i.id";

#[derive(Default)]
struct ValueCount {
    last_image: Option<i64>,
    image_count: u64,
    spellings: HashMap<String, (i64, u64)>,
}

impl ValueCount {
    fn record(&mut self, image_id: i64, text: &str) {
        if self.last_image != Some(image_id) {
            self.last_image = Some(image_id);
            self.image_count += 1;
        }
        if let Some((last_image, count)) = self.spellings.get_mut(text) {
            if *last_image != image_id {
                *last_image = image_id;
                *count += 1;
            }
        } else {
            self.spellings.insert(text.to_owned(), (image_id, 1));
        }
    }
}

fn read_value_counts(
    connection: &Connection,
    name: &str,
    scope: Scope<'_>,
    captured: Option<(i64, i64)>,
) -> rusqlite::Result<Vec<(String, u64)>> {
    let mut conditions = Conditions {
        clauses: vec!["i.unreadable = 0".into()],
        params: vec![SqlValue::Text(name.to_owned())],
    };
    let scoped_sql;
    let sql = if scope == Scope::Search && captured.is_none() {
        VALUE_COUNT_ROWS
    } else {
        if scope != Scope::Missing {
            conditions.clauses.push("i.missing = 0".into());
        }
        conditions.push_scope(scope);
        if let Some((first, last)) = captured {
            conditions
                .clauses
                .push("i.capture_time BETWEEN ? AND ?".into());
            conditions
                .params
                .extend([SqlValue::Integer(first), SqlValue::Integer(last)]);
        }
        let joins = if matches!(
            scope,
            Scope::Folder { .. } | Scope::Smart(_) | Scope::SmartGroup(_)
        ) {
            FOLDER_JOINS
        } else {
            ""
        };
        let where_clause = conditions.clauses.join(" AND ");
        scoped_sql = format!(
            "SELECT iv.image_id, iv.normalized, iv.text
             FROM images AS i {joins}
             CROSS JOIN image_values AS iv ON iv.image_id = i.id AND iv.field = ?1
             WHERE {where_clause}
             ORDER BY i.id"
        );
        &scoped_sql
    };
    let mut statement = connection.prepare(sql)?;
    let mut rows = statement.query(params_from_iter(&conditions.params))?;
    let mut values = HashMap::<String, ValueCount>::new();
    while let Some(row) = rows.next()? {
        let text_column = |column| {
            let value = row.get_ref(column)?;
            value.as_str().map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    column,
                    value.data_type(),
                    Box::new(error),
                )
            })
        };
        let image_id: i64 = row.get(0)?;
        let value = text_column(1)?;
        let text = text_column(2)?;
        if let Some(count) = values.get_mut(value) {
            count.record(image_id, text);
        } else {
            let mut count = ValueCount::default();
            count.record(image_id, text);
            values.insert(value.to_owned(), count);
        }
    }
    let mut values: Vec<_> = values.into_iter().collect();
    values.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    Ok(values
        .into_iter()
        .filter_map(|(_, count)| finish_value_count(count))
        .collect())
}

fn finish_value_count(count: ValueCount) -> Option<(String, u64)> {
    count
        .spellings
        .into_iter()
        .min_by(|(left, (_, left_count)), (right, (_, right_count))| {
            right_count.cmp(left_count).then_with(|| left.cmp(right))
        })
        .map(|(spelling, _)| (spelling, count.image_count))
}

pub(crate) const VALUES_BY_ID: &str =
    "SELECT field, text FROM image_values WHERE image_id = ? AND field <> 'file_name'
     ORDER BY field, position";

pub(crate) const LINKS_BY_ID: &str =
    "SELECT position, program, edit_file, edit_mtime, export_file, export_mtime
     FROM editor_links WHERE image_id = ? ORDER BY position";

pub(crate) const EXPORT_BY_PATH: &str =
    "SELECT i.preserved_name, i.missing FROM images AS i JOIN folders AS f
     ON f.id = i.folder_id WHERE f.volume_id = ? AND f.path = ? AND i.file_name = ?";

/// Resolves an export path relative to the hit's folder, retaining the exact path spelling.
pub fn export_location<'a>(folder: &str, export_file: &'a str) -> (String, &'a str) {
    match export_file.rsplit_once('\\') {
        None => (folder.to_owned(), export_file),
        Some((subfolders, name)) if folder.is_empty() => (subfolders.to_owned(), name),
        Some((subfolders, name)) => (format!(r"{folder}\{subfolders}"), name),
    }
}

pub(crate) const UNDATED: &str = "i.unreadable = 0 AND i.capture_time IS NULL";
pub(crate) const UNREADABLE: &str = "i.unreadable = 1 AND i.missing = 0";
pub(crate) const MISSING: &str = "i.missing = 1";
const FOLDER_JOINS: &str = "JOIN folders AS f ON f.id = i.folder_id
                            JOIN volumes AS v ON v.id = f.volume_id";

struct HitRow {
    id: i64,
    volume_id: i64,
    missing: bool,
    unreadable: bool,
}

/// The counts and the SQL a query's hits are read with, shared by `query` and `hit_list`.
struct HitsSql {
    /// The `WITH hits AS (…)` clause.
    hits_cte: String,
    order: String,
    newest_first: bool,
    /// The limit when it cuts the hits.
    cut: Option<i64>,
    /// The parameters of `hits_cte`.
    params: Vec<SqlValue>,
    total: u64,
    not_connected: u64,
    missing: u64,
}

impl HitsSql {
    fn read(connection: &Connection, query: &Query<'_>, offline: bool) -> rusqlite::Result<Self> {
        let offline = offline && !matches!(query.scope, Scope::Missing | Scope::Unreadable);
        let connected = if query.connected.is_empty() {
            "0".to_owned()
        } else {
            format!("v.volume_key IN ({})", placeholders(query.connected.len()))
        };
        let connected_params: Vec<_> = query
            .connected
            .iter()
            .cloned()
            .map(SqlValue::Text)
            .collect();
        let mut conditions = Conditions::default();
        conditions.push_scope(query.scope);
        conditions.push_filter(query.filter, false);
        conditions.push_rating(query.rating);
        let filter = conditions.clauses.join(" AND ");
        let filter = if filter.is_empty() { "1" } else { &filter };
        let eligible = if query.scope == Scope::Missing {
            "1"
        } else {
            "i.missing = 0"
        };
        let total_condition = if offline {
            "eligible"
        } else {
            "connected AND eligible"
        };
        let (not_connected, missing, total) = connection.query_row(
            &format!(
                "SELECT COUNT(CASE WHEN NOT connected AND eligible THEN 1 END),
                    COUNT(CASE WHEN connected AND NOT eligible THEN 1 END),
                    COUNT(CASE WHEN {total_condition} THEN 1 END)
             FROM (SELECT {connected} AS connected, {eligible} AS eligible
                   FROM images AS i {FOLDER_JOINS} WHERE {filter})"
            ),
            params_from_iter(connected_params.iter().chain(&conditions.params)),
            |row| {
                Ok((
                    read_count(row, 0)?,
                    read_count(row, 1)?,
                    read_count(row, 2)?,
                ))
            },
        )?;
        let (connected_clause, hits_connected_params) = if offline {
            (String::new(), &[][..])
        } else {
            (format!("({connected}) AND "), connected_params.as_slice())
        };
        let hits_cte = format!(
            "WITH hits AS (
             SELECT i.*, v.volume_key, f.path, f.volume_id FROM images AS i {FOLDER_JOINS}
             WHERE {connected_clause}{eligible} AND {filter}
         )"
        );
        let cut = query
            .limit
            .and_then(|limit| i64::try_from(limit).ok())
            .filter(|&limit| (limit as u64) < total);
        Ok(Self {
            hits_cte,
            order: order_by(query.sort, query.descending, "normalized_name"),
            newest_first: query.sort == SortBy::Capture && query.descending,
            cut,
            params: hits_connected_params
                .iter()
                .cloned()
                .chain(conditions.params)
                .collect(),
            total,
            not_connected,
            missing,
        })
    }

    /// Selects `columns` from the hits in order, cut to the newest by capture time when the
    /// limit cuts them. `outer` is selected from the kept rows when they are sorted again.
    fn ordered(&self, columns: &str, outer: &str) -> String {
        let Self {
            hits_cte, order, ..
        } = self;
        let normalized_name = "(SELECT normalized FROM image_values WHERE image_id = h.id
                   AND field = 'file_name' AND position = 0) AS normalized_name";
        let select_hits = format!("SELECT {columns}, {normalized_name} FROM hits AS h");
        match self.cut {
            Some(_) if self.newest_first => {
                format!("{hits_cte} {select_hits} ORDER BY {order} LIMIT ?")
            }
            Some(_) => {
                let newest = order_by(SortBy::Capture, true, "normalized_name");
                format!(
                    "{hits_cte}, kept AS (SELECT h.*, {normalized_name} FROM hits AS h
                     ORDER BY {newest} LIMIT ?)
                     SELECT {outer} FROM kept AS h ORDER BY {order}"
                )
            }
            None => format!("{hits_cte} {select_hits} ORDER BY {order}"),
        }
    }

    /// The parameters of `ordered`'s statement.
    fn ordered_params(&self) -> Vec<SqlValue> {
        self.params
            .iter()
            .cloned()
            .chain(self.cut.map(SqlValue::Integer))
            .collect()
    }
}

fn read_hits(connection: &Connection, query: &Query<'_>, offline: bool) -> rusqlite::Result<Hits> {
    let sql = HitsSql::read(connection, query, offline)?;
    let mut statement = connection.prepare(&sql.ordered("h.*", "h.*"))?;
    let mut rows = statement.query(params_from_iter(sql.ordered_params()))?;
    let mut hits = Vec::new();
    let mut hit_rows = Vec::new();
    let mut indexes = HashMap::new();
    while let Some(row) = rows.next()? {
        let file_name: String = row.get("file_name")?;
        let unreadable: bool = row.get("unreadable")?;
        let (capture, numbers) = if unreadable {
            (None, [None; 4])
        } else {
            (
                row.get("capture_time")?,
                [
                    row.get("focal_length")?,
                    row.get("aperture")?,
                    row.get("exposure_time")?,
                    row.get("iso")?,
                ],
            )
        };
        let values = values_with_numbers(&file_name, capture, numbers);
        let id: i64 = row.get("id")?;
        if query.limit.is_none() {
            indexes.insert(id, hits.len());
        }
        hit_rows.push(HitRow {
            id,
            volume_id: row.get("volume_id")?,
            missing: row.get("missing")?,
            unreadable,
        });
        let volume_key = row.get("volume_key")?;
        hits.push(Hit {
            connected: query.connected.contains(&volume_key),
            volume_key,
            folder: row.get("path")?,
            file_name,
            stars: row.get("stars")?,
            label: row.get("label")?,
            orientation: row.get("orientation")?,
            xmp_capture_time: row.get("xmp_capture_time")?,
            position: row
                .get::<_, Option<f64>>("latitude")?
                .zip(row.get("longitude")?),
            unreadable,
            values,
            links: Vec::new(),
        });
    }

    if query.limit.is_some() {
        let mut statement = connection.prepare(VALUES_BY_ID)?;
        for (hit_row, hit) in hit_rows.iter().zip(&mut hits) {
            if hit_row.unreadable {
                continue;
            }
            read_text_values(&mut statement, hit_row.id, &mut hit.values)?;
        }
    } else {
        let hits_cte = &sql.hits_cte;
        let mut statement = connection.prepare(&format!(
            "{hits_cte}
         SELECT v.image_id, v.field, v.text FROM hits AS h
         JOIN image_values AS v ON v.image_id = h.id
         WHERE h.unreadable = 0 AND v.field <> 'file_name'
         ORDER BY v.image_id, v.field, v.position"
        ))?;
        let mut rows = statement.query(params_from_iter(&sql.params))?;
        let mut pending = None;
        let mut merge = |id, name: &str, texts| {
            if let Some((field, _)) = TEXT_FIELDS.iter().find(|(_, key)| *key == name)
                && let Some(hit) = indexes.get(&id).and_then(|index| hits.get_mut(*index))
            {
                set_texts(&mut hit.values, *field, texts);
            }
        };
        while let Some(row) = rows.next()? {
            let key = (row.get::<_, i64>(0)?, row.get::<_, String>(1)?);
            if pending
                .as_ref()
                .is_some_and(|(previous, _)| *previous != key)
                && let Some(((id, name), texts)) = pending.take()
            {
                merge(id, &name, texts);
            }
            let (_, texts) = pending.get_or_insert_with(|| (key, Vec::new()));
            texts.push(row.get(2)?);
        }
        if let Some(((id, name), texts)) = pending {
            merge(id, &name, texts);
        }
    }
    read_hit_links(connection, &hit_rows, &mut hits)?;
    Ok(Hits {
        hits,
        total: sql.total,
        not_connected: sql.not_connected,
        missing: sql.missing,
    })
}

/// Merges an image's text values, read with a `VALUES_BY_ID` statement, into `values`.
fn read_text_values(
    statement: &mut rusqlite::Statement<'_>,
    id: i64,
    values: &mut ImageValues,
) -> rusqlite::Result<()> {
    let mut rows = statement.query([id])?;
    let mut pending: Option<(String, Vec<String>)> = None;
    let mut merge = |name: &str, texts| {
        if let Some((field, _)) = TEXT_FIELDS.iter().find(|(_, key)| *key == name) {
            set_texts(values, *field, texts);
        }
    };
    while let Some(row) = rows.next()? {
        let name: String = row.get(0)?;
        if pending
            .as_ref()
            .is_some_and(|(previous, _)| *previous != name)
            && let Some((previous, texts)) = pending.take()
        {
            merge(&previous, texts);
        }
        let (_, texts) = pending.get_or_insert_with(|| (name, Vec::new()));
        texts.push(row.get(1)?);
    }
    if let Some((name, texts)) = pending {
        merge(&name, texts);
    }
    Ok(())
}

// The hit list's columns, read by index in `read_hit_list`.
const HIT_LIST_COLUMNS: &str = "h.id, h.folder_id, h.volume_id, h.volume_key, h.path, \
     h.file_name, h.missing, h.unreadable, h.stars, h.latitude, h.longitude";

// The writer and schema backfill store the trimmed, lowercased file name. For ASCII,
// SQLite can compute that key directly. Use the stored key for Unicode normalization.
const COMPACT_NAME_KEY: &str = "CASE WHEN length(h.file_name) = length(CAST(h.file_name AS BLOB))
          THEN NULLIF(lower(trim(h.file_name, char(9, 10, 11, 12, 13, 32))), '')
          ELSE (SELECT normalized FROM image_values WHERE image_id = h.id
                AND field = 'file_name' AND position = 0) END";

/// Streams matching rows for both the counts and the list. A text search drives the
/// join by rowid so SQLite can read the search results once, directly from FTS.
pub(crate) fn uncut_hit_list_sql(query: &Query<'_>) -> (String, Vec<SqlValue>) {
    let connected = if query.connected.is_empty() {
        "0".to_owned()
    } else {
        format!("v.volume_key IN ({})", placeholders(query.connected.len()))
    };
    let mut conditions = Conditions {
        clauses: Vec::new(),
        params: query
            .connected
            .iter()
            .cloned()
            .map(SqlValue::Text)
            .collect(),
    };
    conditions.push_scope(query.scope);
    let search = conditions.push_filter(query.filter, true);
    conditions.push_rating(query.rating);
    let source = if search {
        "search CROSS JOIN images AS i ON i.id = search.rowid"
    } else {
        "images AS i"
    };
    let filter = if conditions.clauses.is_empty() {
        "1".into()
    } else {
        conditions.clauses.join(" AND ")
    };
    let order = order_by(query.sort, query.descending, COMPACT_NAME_KEY);
    let sql = format!(
        "WITH hits AS (
            SELECT i.*, v.volume_key, f.path, f.volume_id, {connected} AS connected
            FROM {source} {FOLDER_JOINS} WHERE {filter}
         )
         SELECT {HIT_LIST_COLUMNS}, h.connected FROM hits AS h ORDER BY {order}"
    );
    (sql, conditions.params)
}

enum ListError {
    Sqlite(rusqlite::Error),
    /// More than `u32::MAX` hits or folders.
    TooLarge,
}

impl From<rusqlite::Error> for ListError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

fn list_index(len: usize) -> Result<u32, ListError> {
    u32::try_from(len).map_err(|_| ListError::TooLarge)
}

fn read_hit_list(
    connection: &Connection,
    query: &Query<'_>,
    offline: bool,
) -> Result<HitList, ListError> {
    let offline = offline && !matches!(query.scope, Scope::Missing | Scope::Unreadable);
    let uncut = query.limit.is_none() && (offline || !query.connected.is_empty());
    let (sql, params, capacity, mut list) = if uncut {
        let (sql, params) = uncut_hit_list_sql(query);
        (sql, params, 0, HitList::default())
    } else {
        let sql = HitsSql::read(connection, query, offline)?;
        let count = sql
            .cut
            .and_then(|cut| u64::try_from(cut).ok())
            .unwrap_or(sql.total);
        let capacity = usize::try_from(count).unwrap_or(0);
        let list = HitList {
            hits: Vec::with_capacity(capacity),
            total: sql.total,
            not_connected: sql.not_connected,
            missing: sql.missing,
            ..HitList::default()
        };
        (
            sql.ordered(HIT_LIST_COLUMNS, HIT_LIST_COLUMNS),
            sql.ordered_params(),
            capacity,
            list,
        )
    };
    let mut ids = Vec::with_capacity(capacity);
    let mut volume_indexes = HashMap::<i64, u32>::new();
    let mut folder_indexes = HashMap::<i64, u32>::new();
    let mut statement = connection.prepare(&sql)?;
    let mut rows = statement.query(params_from_iter(params))?;
    while let Some(row) = rows.next()? {
        let missing: bool = row.get(6)?;
        if uncut {
            let connected: bool = row.get(11)?;
            let eligible = !missing || query.scope == Scope::Missing;
            list.not_connected += u64::from(!connected && eligible);
            list.missing += u64::from(connected && !eligible);
            if !eligible || !(connected || offline) {
                continue;
            }
            list.total += 1;
        }
        let folder_id: i64 = row.get(1)?;
        let folder = if let Some(&folder) = folder_indexes.get(&folder_id) {
            folder
        } else {
            let volume_id: i64 = row.get(2)?;
            let volume = if let Some(&volume) = volume_indexes.get(&volume_id) {
                volume
            } else {
                let volume = list_index(list.volumes.len())?;
                let volume_key: String = row.get(3)?;
                list.volumes.push(HitVolume {
                    connected: query.connected.contains(&volume_key),
                    volume_key,
                });
                volume_indexes.insert(volume_id, volume);
                volume
            };
            let folder = list_index(list.folders.len())?;
            list.folders.push(HitFolder {
                volume,
                path: row.get(4)?,
            });
            folder_indexes.insert(folder_id, folder);
            folder
        };
        list_index(list.hits.len())?;
        let stars: Option<i8> = row.get(8)?;
        list.hits.push(HitEntry {
            folder,
            file_name: row.get(5)?,
            flags: HitFlags::new(missing, row.get(7)?, stars == Some(-1)),
            position: row.get::<_, Option<f64>>(9)?.zip(row.get(10)?),
        });
        ids.push(row.get::<_, i64>(0)?);
    }
    drop(rows);
    list.volumes.shrink_to_fit();
    list.folders.shrink_to_fit();
    list.hits.shrink_to_fit();
    list.links = read_hit_list_links(connection, &ids)?;
    Ok(list)
}

pub(crate) const HIT_LIST_LINKS: &str =
    "SELECT e.image_id, f.volume_id, f.path, e.position, e.program, e.edit_file,
            e.edit_mtime, e.export_file, e.export_mtime
     FROM editor_links AS e CROSS JOIN images AS i ON i.id = e.image_id
     CROSS JOIN folders AS f ON f.id = i.folder_id
     WHERE i.missing = 0
     ORDER BY e.image_id, e.position";

/// Walks the links in their primary key order and keeps those belonging to the list.
fn read_hit_list_links(
    connection: &Connection,
    ids: &[i64],
) -> rusqlite::Result<Vec<(u32, Vec<HitLink>)>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(HIT_LIST_LINKS)?;
    let mut rows = statement.query([])?;
    let mut exports = connection.prepare(EXPORT_BY_PATH)?;
    // Built at the first link: most hit lists have none.
    let mut indexes: Option<HashMap<i64, u32>> = None;
    let mut links: Vec<(u32, Vec<HitLink>)> = Vec::new();
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let indexes = indexes.get_or_insert_with(|| {
            ids.iter()
                .enumerate()
                .filter_map(|(index, &id)| Some((id, u32::try_from(index).ok()?)))
                .collect()
        });
        // Only ids in the ordered list have an entry.
        let Some(&index) = indexes.get(&id) else {
            continue;
        };
        let volume_id: i64 = row.get(1)?;
        let folder: String = row.get(2)?;
        let link = EditorLink {
            position: row.get(3)?,
            program: row.get(4)?,
            edit_file: row.get(5)?,
            edit_mtime_ns: row.get(6)?,
            export_file: row.get(7)?,
            export_mtime_ns: row.get(8)?,
        };
        let export_preserved = read_export_preserved(&mut exports, volume_id, &folder, &link)?;
        let hit_link = HitLink {
            link,
            export_preserved,
        };
        match links.last_mut() {
            Some((last, hit_links)) if *last == index => hit_links.push(hit_link),
            _ => links.push((index, vec![hit_link])),
        }
    }
    links.sort_unstable_by_key(|(index, _)| *index);
    Ok(links)
}

/// The stored `preserved_name` of a link's export, read with an `EXPORT_BY_PATH` statement,
/// as `HitLink::export_preserved` describes it.
fn read_export_preserved(
    exports: &mut rusqlite::Statement<'_>,
    volume_id: i64,
    folder: &str,
    link: &EditorLink,
) -> rusqlite::Result<Option<String>> {
    let Some(export_file) = &link.export_file else {
        return Ok(None);
    };
    let (folder, file_name) = export_location(folder, export_file);
    Ok(exports
        .query_row(params![volume_id, folder, file_name], |row| {
            if row.get::<_, bool>(1)? {
                Ok(None)
            } else {
                row.get(0)
            }
        })
        .optional()?
        .flatten())
}

pub(crate) const DETAILS_BY_PATH: &str = "SELECT i.id, i.file_name, i.stars, i.label,
            i.orientation, i.xmp_capture_time, i.unreadable, i.missing, i.capture_time,
            i.focal_length, i.aperture, i.exposure_time, i.iso
     FROM volumes AS v JOIN folders AS f ON f.volume_id = v.id
     JOIN images AS i ON i.folder_id = f.id
     WHERE v.volume_key = ? AND f.path = ? AND i.file_name = ?";

fn read_hit_details(
    connection: &Connection,
    keys: &[HitKey],
) -> rusqlite::Result<Vec<Option<HitDetails>>> {
    let mut details = connection.prepare(DETAILS_BY_PATH)?;
    let mut texts = connection.prepare(VALUES_BY_ID)?;
    let mut result = Vec::with_capacity(keys.len());
    for key in keys {
        let found = details
            .query_row(params![key.volume_key, key.folder, key.file_name], |row| {
                let id: i64 = row.get(0)?;
                let file_name: String = row.get(1)?;
                let unreadable: bool = row.get(6)?;
                let (capture, numbers) = if unreadable {
                    (None, [None; 4])
                } else {
                    (
                        row.get(8)?,
                        [row.get(9)?, row.get(10)?, row.get(11)?, row.get(12)?],
                    )
                };
                Ok((
                    id,
                    HitDetails {
                        stars: row.get(2)?,
                        label: row.get(3)?,
                        orientation: row.get(4)?,
                        xmp_capture_time: row.get(5)?,
                        unreadable,
                        missing: row.get(7)?,
                        values: values_with_numbers(&file_name, capture, numbers),
                    },
                ))
            })
            .optional()?;
        result.push(match found {
            Some((id, mut hit)) => {
                if !hit.unreadable {
                    read_text_values(&mut texts, id, &mut hit.values)?;
                }
                Some(hit)
            }
            None => None,
        });
    }
    Ok(result)
}

fn read_hit_links(
    connection: &Connection,
    hit_rows: &[HitRow],
    hits: &mut [Hit],
) -> rusqlite::Result<()> {
    let mut links = connection.prepare(LINKS_BY_ID)?;
    let mut exports = connection.prepare(EXPORT_BY_PATH)?;
    for (hit_row, hit) in hit_rows.iter().zip(hits) {
        if hit_row.missing {
            continue;
        }
        let links = links.query_map([hit_row.id], |row| {
            Ok(EditorLink {
                position: row.get(0)?,
                program: row.get(1)?,
                edit_file: row.get(2)?,
                edit_mtime_ns: row.get(3)?,
                export_file: row.get(4)?,
                export_mtime_ns: row.get(5)?,
            })
        })?;
        for link in links {
            let link = link?;
            let export_preserved =
                read_export_preserved(&mut exports, hit_row.volume_id, &hit.folder, &link)?;
            hit.links.push(HitLink {
                link,
                export_preserved,
            });
        }
    }
    Ok(())
}

fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

#[derive(Default)]
struct Conditions {
    clauses: Vec<String>,
    params: Vec<SqlValue>,
}

impl Conditions {
    fn push_scope(&mut self, scope: Scope<'_>) {
        let clause = match scope {
            Scope::Search => return,
            Scope::Smart(rules) => return self.push_sets(from_ref(rules)),
            Scope::SmartGroup(sets) => return self.push_sets(sets),
            Scope::Folder { volume_key, folder } => {
                self.params.extend(
                    [volume_key, folder, folder, folder, folder]
                        .map(|value| SqlValue::Text(value.to_owned())),
                );
                // `path_under_root` uses its root four times, as plain `?` in this order.
                self.clauses
                    .push(format!("v.volume_key = ? AND {}", path_under_root("?")));
                return;
            }
            Scope::LastImport => "i.id IN (SELECT image_id FROM last_import)",
            Scope::Undated => UNDATED,
            Scope::Missing => MISSING,
            Scope::Unreadable => UNREADABLE,
        };
        self.clauses.push(clause.into());
    }

    /// One clause that holds for an image that at least one of the sets finds.
    fn push_sets(&mut self, sets: &[RuleSet]) {
        let predicates: Vec<_> = sets.iter().map(|rules| self.set_predicate(rules)).collect();
        self.clauses.push(if predicates.is_empty() {
            "0".into()
        } else {
            format!("({})", predicates.join(" OR "))
        });
    }

    /// The set's own predicate. Its parameters are added, so it must be used in this order.
    fn set_predicate(&mut self, rules: &RuleSet) -> String {
        let mut predicates = Vec::new();
        for rule in rules.rules() {
            let mut part = Conditions::default();
            match rule {
                Rule::Row(row) => part.push_row(row),
                Rule::Rating(stars, condition) => part.push_rating(&rating_filter::Filter {
                    stars: *stars,
                    condition: *condition,
                    ..Default::default()
                }),
                Rule::Label(label) => part.push_rating(&rating_filter::Filter {
                    label: *label,
                    ..Default::default()
                }),
                Rule::Folder { volume_key, folder } => {
                    part.push_scope(Scope::Folder { volume_key, folder })
                }
                Rule::AnyText(text) => {
                    // Keep the search inside this rule even when the tab joins its own search.
                    part.push_search(text, false);
                }
            }
            predicates.push(format!("({})", part.clauses.join(" AND ")));
            self.params.extend(part.params);
        }
        match rules.mode() {
            Match::All => format!("({})", predicates.join(" AND ")),
            Match::Any => format!("({})", predicates.join(" OR ")),
            // A NULL comparison is also a non-match.
            Match::None => format!("(({}) IS NOT TRUE)", predicates.join(" OR ")),
        }
    }

    fn push_filter(&mut self, filter: &Filter, join_search: bool) -> bool {
        let has_search = self.push_search(filter.search(), join_search);
        for row in filter.rows() {
            self.push_row(row);
        }
        has_search
    }

    fn push_search(&mut self, text: &str, join_search: bool) -> bool {
        let (search, params) = search_condition(text);
        let has_search = !search.is_empty();
        if has_search {
            self.clauses.push(if join_search {
                search
            } else {
                format!("i.id IN (SELECT rowid FROM search WHERE {search})")
            });
            self.params.extend(params.into_iter().map(SqlValue::Text));
            // An unreadable record may still carry metadata from a direct catalog write.
            for word in text.split_whitespace() {
                self.clauses.push(
                    "(i.unreadable = 0 OR EXISTS (SELECT 1 FROM image_values AS v
                       WHERE v.image_id = i.id AND v.field = 'file_name'
                         AND instr(v.normalized, ?) > 0))"
                        .into(),
                );
                self.params.push(SqlValue::Text(normalized_text(word)));
            }
        }
        has_search
    }

    fn push_row(&mut self, row: &Row) {
        let condition = row.condition();
        if let Some((field, name)) = TEXT_FIELDS.iter().find(|(field, _)| *field == row.field()) {
            let predicate = match condition {
                Condition::Contains(text) => {
                    self.params.push(SqlValue::Text(normalized_text(text)));
                    " AND instr(v.normalized, ?) > 0".into()
                }
                Condition::Is(text) | Condition::IsNot(text) => {
                    self.params.push(SqlValue::Text(normalized_text(text)));
                    " AND v.normalized = ?".into()
                }
                Condition::OneOf(texts) => {
                    let start = self.params.len();
                    self.params.extend(
                        texts
                            .iter()
                            .map(|text| normalized_text(text))
                            .filter(|text| !text.is_empty())
                            .map(SqlValue::Text),
                    );
                    format!(
                        " AND v.normalized IN ({})",
                        placeholders(self.params.len() - start)
                    )
                }
                Condition::HasNo => String::new(),
                _ => return, // Row::new validates the field and condition.
            };
            let readable = if *field == Field::FileName {
                ""
            } else {
                " AND i.unreadable = 0"
            };
            let negate = if matches!(condition, Condition::IsNot(_) | Condition::HasNo) {
                "NOT "
            } else {
                ""
            };
            self.clauses.push(format!(
                "{negate}EXISTS (SELECT 1 FROM image_values AS v
                 WHERE v.image_id = i.id AND v.field = '{name}'{readable}{predicate})"
            ));
        } else {
            let column = match row.field() {
                Field::FocalLength => "i.focal_length",
                Field::Aperture => "i.aperture",
                Field::ExposureTime => "i.exposure_time",
                Field::Iso => "i.iso",
                // ImageValues compares dates after conversion to f64.
                Field::CaptureDate => "CAST(i.capture_time AS REAL)",
                _ => return,
            };
            let comparison = match *condition {
                Condition::AtLeast(bound) => {
                    self.params.push(SqlValue::Real(bound));
                    ">= ?"
                }
                Condition::AtMost(bound) => {
                    self.params.push(SqlValue::Real(bound));
                    "<= ?"
                }
                Condition::Between(a, b) => {
                    self.params.extend([SqlValue::Real(a), SqlValue::Real(b)]);
                    "BETWEEN ? AND ?"
                }
                _ => return,
            };
            self.clauses
                .push(format!("(i.unreadable = 0 AND {column} {comparison})"));
        }
    }

    fn push_rating(&mut self, rating: &rating_filter::Filter) {
        let stars = match rating.stars {
            StarFilter::All => "1",
            StarFilter::Stars(n) => {
                self.params
                    .push(SqlValue::Integer(i64::from(n.clamp(1, 5))));
                match rating.condition {
                    StarCondition::AtLeast => "i.stars >= ?",
                    StarCondition::Exactly => "i.stars = ?",
                    StarCondition::AtMost => "(i.stars IS NULL OR i.stars BETWEEN 0 AND ?)",
                }
            }
            StarFilter::Unrated => "i.stars IS NULL",
            StarFilter::Rejected => "i.stars = -1",
            StarFilter::NotRejected => "(i.stars IS NULL OR i.stars <> -1)",
        };
        if rating.stars != StarFilter::All {
            self.clauses.push(stars.into());
        }
        if !rating.label.is_all() {
            let mut labels = Vec::new();
            let start = self.params.len();
            for choice in LABEL_CHOICES {
                if rating.label.contains(choice) {
                    match choice {
                        LabelChoice::NoLabel => labels.push("i.label IS NULL".into()),
                        LabelChoice::Label(label) => self.params.push(SqlValue::Text(label.into())),
                    }
                }
            }
            let count = self.params.len() - start;
            if count > 0 {
                labels.push(format!("i.label IN ({})", placeholders(count)));
            }
            self.clauses.push(format!("({})", labels.join(" OR ")));
        }
    }
}

fn order_by(sort: SortBy, descending: bool, normalized_name: &str) -> String {
    let direction = if descending { "DESC" } else { "ASC" };
    let primary = match sort {
        SortBy::Name => format!("{normalized_name} {direction}"),
        // SQLite already sorts NULL last for DESC, which also lets it use the capture index.
        SortBy::Capture if descending => "h.capture_time DESC".into(),
        SortBy::Capture => "h.capture_time IS NULL, h.capture_time ASC".into(),
        SortBy::Modified => format!("h.mtime {direction}"),
        SortBy::Type => format!(
            "CASE WHEN instr(h.file_name, '.') > 0 THEN
               lower(substr(h.file_name, length(rtrim(h.file_name, replace(h.file_name, '.', ''))) + 1))
             ELSE '' END {direction}"
        ),
        SortBy::Rating => format!(
            "(h.stars IS NULL AND h.label IS NULL), coalesce(h.stars, 0) {direction},
             CASE h.label WHEN 'Red' THEN 6 WHEN 'Yellow' THEN 5 WHEN 'Green' THEN 4
                          WHEN 'Blue' THEN 3 WHEN 'Purple' THEN 2
                          ELSE (h.label IS NOT NULL) END {direction}"
        ),
    };
    let ties = if sort == SortBy::Type {
        format!("{normalized_name} ASC, h.path COLLATE BINARY")
    } else {
        format!("h.path COLLATE BINARY, {normalized_name} ASC")
    };
    format!("{primary}, {ties}, h.file_name COLLATE BINARY, h.volume_key")
}
