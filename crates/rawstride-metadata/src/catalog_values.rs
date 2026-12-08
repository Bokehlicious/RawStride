//! Metadata used to index one catalog image (ADR 0030 K-Q29 and K-Q30).

use std::path::PathBuf;

use serde_json::{Map, Value as Json};

use crate::iim::Fallback;
use crate::read::{MetadataObjects, exif_fields};
use crate::reconcile::{FileKind, camera_position};
use crate::value::{LangAlt, Value};
use crate::{Error, ExifTool, FilterValues, FolderValues, Rating, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogValues {
    pub rating: Rating,
    pub orientation: Option<u16>,
    pub xmp_capture_time: Option<String>,
    pub title: LanguageTexts,
    pub description: LanguageTexts,
    pub copyright_notice: LanguageTexts,
    pub headline: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub location: Option<String>,
    pub keywords: Vec<String>,
    pub person_shown: Vec<String>,
    pub creators: Vec<String>,
    /// Latitude and longitude in signed decimal degrees.
    pub position: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LanguageTexts {
    pub shown: Option<String>,
    pub others: Vec<String>,
}

impl ExifTool {
    /// Reads the catalog metadata of images in one folder, in input order. A failed batch is
    /// reported separately from an unreadable image.
    pub fn read_catalog_values(
        &mut self,
        images: &[PathBuf],
    ) -> Result<Vec<(PathBuf, Result<CatalogValues>)>> {
        if let Some(first) = images.first()
            && images.iter().any(|path| path.parent() != first.parent())
        {
            return Err(Error::Unsupported(
                "catalog metadata can only be read from one folder at a time".into(),
            ));
        }
        let folder = self.read_folder_values(images)?;
        let fallback = Fallback::default();
        let reads = self.read_metadata_objects_many(images, fallback)?;
        Ok(reads
            .into_iter()
            .map(|(path, read)| {
                let values =
                    read.map(|objects| CatalogValues::from_read(&path, objects, &folder, fallback));
                (path, values)
            })
            .collect())
    }
}

impl CatalogValues {
    fn from_read(
        path: &std::path::Path,
        objects: MetadataObjects,
        folder: &FolderValues,
        fallback: Fallback,
    ) -> Self {
        let read = &objects.metadata.0;
        let filter = FilterValues::from_metadata(read);
        let language_texts = |id, texts: Vec<String>| match read
            .reconciled
            .metadata
            .get(id)
            .map(|property| &property.value)
        {
            Some(Value::LangAlt(alt)) => alternate_texts(alt, texts),
            _ => LanguageTexts {
                shown: texts.into_iter().next(),
                others: Vec::new(),
            },
        };
        Self {
            rating: folder.ratings.get(path).cloned().unwrap_or_default(),
            orientation: folder.orientations.get(path).copied(),
            xmp_capture_time: folder.capture_times.get(path).cloned(),
            title: language_texts("dc:title", filter.title),
            description: language_texts("dc:description", filter.description),
            copyright_notice: language_texts("dc:rights", filter.copyright_notice),
            headline: filter.headline.into_iter().next(),
            city: filter.city.into_iter().next(),
            country: filter.country.into_iter().next(),
            location: filter.location.into_iter().next(),
            keywords: filter.keywords,
            person_shown: filter.person_shown,
            creators: filter.creator,
            position: position(&objects, fallback),
        }
    }
}

fn alternate_texts(alt: &LangAlt, mut texts: Vec<String>) -> LanguageTexts {
    let shown_index = alt
        .entries()
        .iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .position(|(language, _)| language.eq_ignore_ascii_case("x-default"))
        .unwrap_or(0);
    let shown = (shown_index < texts.len()).then(|| texts.remove(shown_index));
    LanguageTexts {
        shown,
        others: texts,
    }
}

fn position(objects: &MetadataObjects, fallback: Fallback) -> Option<(f64, f64)> {
    let xmp = match objects.kind {
        FileKind::Raw => objects.sidecar.as_ref(),
        FileKind::Dng | FileKind::Jpeg | FileKind::Tiff => Some(&objects.file),
    };
    xmp.and_then(|object| coordinates(object, "XMP-exif:GPSLatitude", "XMP-exif:GPSLongitude"))
        .or_else(|| {
            let camera = camera_position(&exif_fields(&objects.file, fallback))?.ok()?;
            Some((camera.latitude_degrees, camera.longitude_degrees))
        })
        .or_else(|| {
            let entries = xmp?.get("XMP-iptcExt:LocationCreated")?.as_array()?;
            entries
                .iter()
                .filter_map(Json::as_object)
                .find_map(|entry| coordinates(entry, "GPSLatitude", "GPSLongitude"))
        })
}

fn coordinates(object: &Map<String, Json>, lat: &str, lon: &str) -> Option<(f64, f64)> {
    let latitude = object.get(lat)?.as_str()?.trim().parse::<f64>().ok()?;
    let longitude = object.get(lon)?.as_str()?.trim().parse::<f64>().ok()?;
    ((-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude))
        .then_some((latitude, longitude))
}
