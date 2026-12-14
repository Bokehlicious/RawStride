//! Metadata used to index one catalog image (ADR 0030 K-Q29 and K-Q30).
//!
//! The position follows the metadata read's order: primary XMP GPS, the first entry of
//! Location Created, then the camera's Exif GPS (ADR 0007 §6.7).

use std::path::PathBuf;

use crate::iim::Fallback;
use crate::read::MetadataRead;
use crate::value::{LangAlt, Value};
use crate::{Error, ExifTool, FilterValues, FolderValues, Rating, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogValues {
    pub rating: Rating,
    pub orientation: Option<u16>,
    pub xmp_capture_time: Option<String>,
    pub preserved_name: Option<String>,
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
        let reads = self.read_catalog_metadata(images, Fallback::default())?;
        Ok(reads
            .into_iter()
            .map(|(path, read)| {
                let values = read.map(|read| CatalogValues::from_read(&path, &read, &folder));
                (path, values)
            })
            .collect())
    }
}

impl CatalogValues {
    fn from_read(path: &std::path::Path, read: &MetadataRead, folder: &FolderValues) -> Self {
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
            preserved_name: folder.preserved_names.get(path).cloned(),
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
            position: read.reconciled.metadata.position().and_then(|position| {
                Some((
                    position.latitude.parse().ok()?,
                    position.longitude.parse().ok()?,
                ))
            }),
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
