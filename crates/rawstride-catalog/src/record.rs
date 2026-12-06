/// An image and its metadata. Its folder path is relative to the volume root.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRecord {
    pub volume_key: String,
    pub folder: String,
    pub file_name: String,
    pub size: i64,
    pub mtime_ns: i64,
    pub file_type: Option<String>,
    pub stars: Option<i8>,
    pub label: Option<String>,
    pub capture_time: Option<i64>,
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
}

/// One change in a catalog write batch.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // The batch API takes image records by value.
pub enum Change {
    Upsert(ImageRecord),
    Remove {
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

/// Counts from one committed batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteReport {
    /// Counts every upsert, including repeated updates of the same image.
    pub upserted: usize,
    /// Counts only image rows that were deleted.
    pub removed: usize,
    /// Counts only catalog folder rows that were deleted.
    pub roots_removed: usize,
}
