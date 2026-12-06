//! Catalog messages for the Tasks list and Settings.

use rawstride_catalog::CatalogError;

pub fn catalog_error_text(error: &CatalogError) -> String {
    match error {
        CatalogError::NewerSchema { .. } => {
            "The catalog was made by a newer version of RawStride. Use that version; this one leaves the catalog untouched.".into()
        }
        CatalogError::Damaged(message) => {
            let message = message.trim_end_matches('.');
            format!("The catalog file is damaged and cannot be used: {message}.")
        }
        CatalogError::NotACatalog => {
            "The catalog file is not a RawStride catalog and cannot be used.".into()
        }
        CatalogError::MigrationFailed { message, .. } => {
            let message = message.trim_end_matches('.');
            format!("The catalog could not be updated to this version of RawStride: {message}.")
        }
        CatalogError::OlderSchema { .. } => {
            "The catalog was made by an older version of RawStride and is updated when the catalog is turned on.".into()
        }
        CatalogError::InUse => "The catalog is in use by another RawStride window.".into(),
        error => {
            let detail = error.to_string();
            let detail = detail.trim_end_matches('.');
            format!("The catalog could not be opened: {detail}.")
        }
    }
}

pub fn catalog_write_error_text(error: &CatalogError) -> String {
    let detail = error.to_string();
    let detail = detail.trim_end_matches('.');
    format!("The catalog could not be updated: {detail}.")
}

pub fn catalog_no_folder_text() -> String {
    "The catalog cannot be used: the program's data folder was not found.".into()
}
