/// An image and its metadata. Its folder path is relative to the volume root.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRecord {
    pub volume_key: String,
    pub folder: String,
    pub file_name: String,
    pub size: i64,
    pub mtime_ns: i64,
    pub sidecar_size: Option<i64>,
    pub sidecar_mtime_ns: Option<i64>,
    pub unreadable: bool,
    pub file_type: Option<String>,
    pub stars: Option<i8>,
    pub label: Option<String>,
    pub capture_time: Option<i64>,
    /// XMP exif:DateTimeOriginal's local time in Exif form (`YYYY:MM:DD HH:MM:SS`, no zone or
    /// fraction), as the metadata cache keeps it, if available.
    pub xmp_capture_time: Option<String>,
    /// XMP tiff:Orientation, if available.
    pub orientation: Option<u16>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub focal_length: Option<f64>,
    pub aperture: Option<f64>,
    pub exposure_time: Option<f64>,
    pub iso: Option<f64>,
    pub title: Option<String>,
    pub headline: Option<String>,
    pub description: Option<String>,
    pub copyright_notice: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub location: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub keywords: Vec<String>,
    pub person_shown: Vec<String>,
    pub creators: Vec<String>,
    pub other_languages: Vec<(LanguageField, String)>,
}

impl ImageRecord {
    /// Clears invalid ratings, orientations and positions, returning the names of the fields cleared.
    pub fn clear_invalid(&mut self) -> Vec<&'static str> {
        let mut cleared = Vec::new();
        if self.stars.is_some_and(|stars| !matches!(stars, -1 | 1..=5)) {
            self.stars = None;
            cleared.push("stars");
        }
        if self.orientation.is_some_and(|turn| !matches!(turn, 1..=8)) {
            self.orientation = None;
            cleared.push("orientation");
        }
        let valid_position = match (self.latitude, self.longitude) {
            (None, None) => true,
            (Some(latitude), Some(longitude)) => {
                (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude)
            }
            _ => false,
        };
        if !valid_position {
            if self.latitude.take().is_some() {
                cleared.push("latitude");
            }
            if self.longitude.take().is_some() {
                cleared.push("longitude");
            }
        }
        cleared
    }

    pub(crate) fn language_texts(&self, field: LanguageField) -> impl Iterator<Item = &str> {
        self.other_languages
            .iter()
            .filter(move |(language_field, text)| {
                *language_field == field && !text.trim().is_empty()
            })
            .map(|(_, text)| text.as_str())
    }
}

/// A metadata field with alternate language values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageField {
    Title,
    Description,
    CopyrightNotice,
}

impl LanguageField {
    pub(crate) const ALL: [Self; 3] = [Self::Title, Self::Description, Self::CopyrightNotice];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Description => "description",
            Self::CopyrightNotice => "copyright_notice",
        }
    }
}

/// One change in a catalog write batch.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // The batch API takes image records by value.
pub enum Change {
    Upsert(ImageRecord),
    /// Stores the preserved file name read from an image. An empty name means absent.
    SetPreservedName {
        volume_key: String,
        folder: String,
        file_name: String,
        name: String,
    },
    /// Replaces all editor links for an image.
    SetLinks {
        volume_key: String,
        folder: String,
        file_name: String,
        links: Vec<EditorLink>,
    },
    /// Stores the profiles used to count links for a catalog folder.
    SetRootProfiles {
        volume_key: String,
        path: String,
        profiles: String,
    },
    SetThumbnail {
        volume_key: String,
        folder: String,
        file_name: String,
        size: i64,
        mtime: i64,
        orientation: Option<u16>,
        jpeg: Option<Vec<u8>>,
    },
    Remove {
        volume_key: String,
        folder: String,
        file_name: String,
    },
    RemoveMissing {
        volume_key: String,
        folder: String,
        file_name: String,
    },
    SetMissing {
        volume_key: String,
        folder: String,
        file_name: String,
        missing: bool,
    },
    BeginImport {
        number: i64,
    },
    AddToLastImport {
        number: i64,
        volume_key: String,
        folder: String,
        file_name: String,
    },
    AddRoot {
        volume_key: String,
        label: Option<String>,
        letter: Option<char>,
        path: String,
    },
    RemoveRoot {
        volume_key: String,
        path: String,
    },
    /// Forgets a folder deleted on disk, including any catalog roots in it.
    RemoveFolder {
        volume_key: String,
        path: String,
    },
    /// Moves catalog rows between paths relative to the same volume's root.
    MoveFolder {
        volume_key: String,
        from: String,
        to: String,
    },
    /// Follows a same-volume move already made on disk. If the destination
    /// cannot take the rows, only a subtree without catalog roots may be dropped.
    FollowFolderMove {
        volume_key: String,
        from: String,
        to: String,
    },
    MoveVolume {
        from: String,
        to: String,
        label: Option<String>,
        letter: Option<char>,
    },
    SeeVolume {
        volume_key: String,
        label: Option<String>,
        letter: Option<char>,
    },
}

/// A catalog folder and the last known details of its volume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootRow {
    pub volume_key: String,
    pub label: Option<String>,
    pub last_letter: Option<char>,
    pub last_seen: Option<i64>,
    pub path: String,
}

/// A stored image's file stamps and indexing state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredStamp {
    pub folder: String,
    pub file_name: String,
    pub size: i64,
    pub mtime_ns: i64,
    pub sidecar_size: Option<i64>,
    pub sidecar_mtime_ns: Option<i64>,
    pub missing: bool,
    pub unreadable: bool,
}

/// Files an editor profile found beside an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorLink {
    pub position: u16,
    pub program: String,
    pub edit_file: Option<String>,
    pub edit_mtime_ns: Option<i64>,
    pub export_file: Option<String>,
    pub export_mtime_ns: Option<i64>,
}

/// One image's stored editor links in position order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredLinks {
    pub folder: String,
    pub file_name: String,
    pub links: Vec<EditorLink>,
}

/// Image counts under one catalog folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCounts {
    pub volume_key: String,
    pub path: String,
    pub images: u64,
    pub missing: u64,
    pub unreadable: u64,
}

/// Catalog contents for the library, including images on disconnected volumes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySummary {
    pub folders: Vec<(String, String)>,
    pub months: Vec<(i32, u8)>,
    pub undated: bool,
    pub missing: u64,
    pub unreadable: u64,
}

/// Counts from one committed batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteReport {
    /// Counts every upsert, including repeated updates of the same image.
    pub upserted: usize,
    /// Counts only image rows that were deleted.
    pub removed: usize,
    /// Counts only catalog folder rows that were deleted.
    pub roots_removed: usize,
    /// Counts only rows whose missing flag changed through SetMissing.
    pub missing_changed: usize,
}
