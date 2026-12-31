//! The metadata backend and its factory (ADR 0032 Q-E2, Q-E21).
//!
//! One instance is one process of the backend. The worker, each pool thread and the import
//! own one each. ExifTool is today's only backend.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::edit::{Edit, EditError, EditOptions, EditReport};
use crate::exiftool::ProcessInterrupt;
use crate::iim::Fallback;
use crate::journal::Journal;
use crate::read::MetadataRead;
use crate::safe_write::{ImageCheck, WriteReport};
use crate::template_file::TemplateFile;
use crate::{
    CameraData, CaptureTimeChange, CaptureTimeReport, CatalogValues, Error, ExifTool, FocusPoint,
    FolderValues, RatingChange, Result, TimeAndPosition, ToolVersion, WriteNote, exiftool_program,
};

/// The metadata operations used by the worker, the write pool and the import.
pub trait MetadataBackend: Send {
    /// Corresponds to [`ExifTool::version`].
    fn version(&mut self) -> Result<ToolVersion>;
    /// Corresponds to [`ExifTool::is_broken`].
    fn is_broken(&self) -> bool;
    /// Corresponds to [`ExifTool::read_folder_values`].
    fn read_folder_values(&mut self, images: &[PathBuf]) -> Result<FolderValues>;
    /// Reads the values of `image` again after a write, as [`ExifTool::read_values_again`].
    fn read_values_again(&mut self, image: &Path) -> Result<FolderValues> {
        self.read_folder_values(&[image.to_path_buf()])
    }
    /// Reads the metadata used by the catalog.
    fn read_catalog_values(
        &mut self,
        _images: &[PathBuf],
    ) -> Result<Vec<(PathBuf, Result<CatalogValues>)>> {
        Err(Error::Unsupported("not supported by this backend".into()))
    }
    /// Corresponds to [`ExifTool::read_metadata`].
    fn read_metadata(&mut self, image: &Path, fallback: Fallback) -> Result<MetadataRead>;
    /// Corresponds to [`ExifTool::read_metadata_many`].
    fn read_metadata_many(
        &mut self,
        images: &[PathBuf],
        fallback: Fallback,
    ) -> Vec<(PathBuf, Result<MetadataRead>)>;
    /// Corresponds to [`ExifTool::read_times_and_positions`].
    fn read_times_and_positions(
        &mut self,
        _images: &[PathBuf],
        _fallback: Fallback,
    ) -> Result<Vec<(PathBuf, Result<TimeAndPosition>)>> {
        Err(Error::Unsupported("not supported by this backend".into()))
    }
    /// Corresponds to [`ExifTool::read_focus_point`].
    fn read_focus_point(&mut self, image: &Path) -> Result<Option<FocusPoint>>;
    /// Corresponds to [`ExifTool::read_camera_data`].
    fn read_camera_data(&mut self, image: &Path) -> Result<CameraData>;
    /// Corresponds to [`ExifTool::write_rating_safely`].
    fn write_rating_safely(
        &mut self,
        image: &Path,
        change: &RatingChange,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<WriteReport, EditError>;
    /// Corresponds to [`ExifTool::write_orientation_safely`].
    fn write_orientation_safely(
        &mut self,
        image: &Path,
        orientation: u16,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<WriteReport, EditError>;
    /// Corresponds to [`ExifTool::write_capture_time_safely`].
    fn write_capture_time_safely(
        &mut self,
        image: &Path,
        change: &CaptureTimeChange,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<CaptureTimeReport, EditError>;
    /// Corresponds to [`ExifTool::write_edits_safely`].
    fn write_edits_safely(
        &mut self,
        image: &Path,
        edits: &[Edit],
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<EditReport, EditError>;
    /// Corresponds to [`ExifTool::apply_template_file_safely`].
    fn apply_template_file_safely(
        &mut self,
        image: &Path,
        template: &TemplateFile,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<EditReport, EditError>;
    /// Whether the last write started over because another program changed the image's sidecar
    /// meanwhile (ADR 0032 Q-E25), whatever came of it then. Asked once after each write: the next
    /// write's answer does not carry it.
    fn take_started_over(&mut self) -> bool {
        false
    }
    /// How the last write was made, and what became of the details that RawStride does not know in
    /// the sidecar (ADR 0032 Q-E24, Q-E33, Q-E40); `None` when nothing was written because it
    /// failed. Asked once after each write, also one that failed: the next write's answer does not
    /// carry it.
    fn take_write_note(&mut self) -> Option<WriteNote> {
        None
    }
}

/// Creates independent instances of a metadata backend.
pub trait BackendFactory: Send + Sync {
    /// Starts one instance (today one ExifTool process).
    fn start(&self) -> Result<Box<dyn MetadataBackend>>;

    #[cfg(test)]
    fn fails_pool_start(&self) -> Result<()> {
        Ok(())
    }
}

/// Starts ExifTool with the selected program and leading arguments.
#[derive(Clone, Debug)]
pub struct ExifToolFactory {
    program: String,
    pre_args: Vec<String>,
    low_priority: bool,
    interrupt: Option<Arc<ProcessInterrupt>>,
}

impl ExifToolFactory {
    /// Uses an explicit program and leading arguments, as in [`ExifTool::start_with`].
    pub fn new(program: &str, pre_args: &[&str]) -> Self {
        Self {
            program: program.to_owned(),
            pre_args: pre_args.iter().map(|arg| (*arg).to_owned()).collect(),
            low_priority: false,
            interrupt: None,
        }
    }

    /// Uses the program selected by [`exiftool_program`], as in [`ExifTool::start`].
    pub fn shipped() -> Self {
        Self {
            program: exiftool_program(),
            pre_args: Vec::new(),
            low_priority: false,
            interrupt: None,
        }
    }

    /// Runs the ExifTool process at below-normal CPU priority on Windows.
    pub fn low_priority(mut self) -> Self {
        self.low_priority = true;
        self
    }

    pub(crate) fn interruptible(mut self, interrupt: Arc<ProcessInterrupt>) -> Self {
        self.interrupt = Some(interrupt);
        self
    }
}

impl BackendFactory for ExifToolFactory {
    fn start(&self) -> Result<Box<dyn MetadataBackend>> {
        let pre_args: Vec<_> = self.pre_args.iter().map(String::as_str).collect();
        let tool = if let Some(interrupt) = &self.interrupt {
            interrupt.start(&self.program, &pre_args, self.low_priority)?
        } else {
            ExifTool::start_with_priority(&self.program, &pre_args, self.low_priority)?
        };
        Ok(Box::new(tool))
    }

    #[cfg(test)]
    fn fails_pool_start(&self) -> Result<()> {
        let pre_args: Vec<_> = self.pre_args.iter().map(String::as_str).collect();
        crate::write_pool::tests::fail_start_if_asked(&pre_args)
    }
}

impl MetadataBackend for ExifTool {
    fn version(&mut self) -> Result<ToolVersion> {
        ExifTool::version(self)
    }

    fn is_broken(&self) -> bool {
        ExifTool::is_broken(self)
    }

    fn read_folder_values(&mut self, images: &[PathBuf]) -> Result<FolderValues> {
        ExifTool::read_folder_values(self, images)
    }

    fn read_values_again(&mut self, image: &Path) -> Result<FolderValues> {
        ExifTool::read_values_again(self, image)
    }

    fn read_catalog_values(
        &mut self,
        images: &[PathBuf],
    ) -> Result<Vec<(PathBuf, Result<CatalogValues>)>> {
        ExifTool::read_catalog_values(self, images)
    }

    fn read_metadata(&mut self, image: &Path, fallback: Fallback) -> Result<MetadataRead> {
        ExifTool::read_metadata(self, image, fallback)
    }

    fn read_metadata_many(
        &mut self,
        images: &[PathBuf],
        fallback: Fallback,
    ) -> Vec<(PathBuf, Result<MetadataRead>)> {
        ExifTool::read_metadata_many(self, images, fallback)
    }

    fn read_times_and_positions(
        &mut self,
        images: &[PathBuf],
        fallback: Fallback,
    ) -> Result<Vec<(PathBuf, Result<TimeAndPosition>)>> {
        ExifTool::read_times_and_positions(self, images, fallback)
    }

    fn read_focus_point(&mut self, image: &Path) -> Result<Option<FocusPoint>> {
        ExifTool::read_focus_point(self, image)
    }

    fn read_camera_data(&mut self, image: &Path) -> Result<CameraData> {
        ExifTool::read_camera_data(self, image)
    }

    fn write_rating_safely(
        &mut self,
        image: &Path,
        change: &RatingChange,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<WriteReport, EditError> {
        ExifTool::write_rating_safely(self, image, change, options, checks, journal)
    }

    fn write_orientation_safely(
        &mut self,
        image: &Path,
        orientation: u16,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<WriteReport, EditError> {
        ExifTool::write_orientation_safely(self, image, orientation, options, checks, journal)
    }

    fn write_capture_time_safely(
        &mut self,
        image: &Path,
        change: &CaptureTimeChange,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<CaptureTimeReport, EditError> {
        ExifTool::write_capture_time_safely(self, image, change, options, checks, journal)
    }

    fn write_edits_safely(
        &mut self,
        image: &Path,
        edits: &[Edit],
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<EditReport, EditError> {
        ExifTool::write_edits_safely(self, image, edits, options, checks, journal)
    }

    fn apply_template_file_safely(
        &mut self,
        image: &Path,
        template: &TemplateFile,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> std::result::Result<EditReport, EditError> {
        ExifTool::apply_template_file_safely(self, image, template, options, checks, journal)
    }

    fn take_started_over(&mut self) -> bool {
        ExifTool::take_started_over(self)
    }

    fn take_write_note(&mut self) -> Option<WriteNote> {
        ExifTool::take_write_note(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fake_exiftool;

    #[test]
    fn exiftool_factory_starts_a_backend() {
        let (program, args) = fake_exiftool("version=13.64");
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        let mut backend = ExifToolFactory::new(&program, &args).start().unwrap();

        assert_eq!(
            backend.version().unwrap(),
            ToolVersion {
                major: 13,
                minor: 64
            }
        );
        assert!(!backend.is_broken());
    }

    #[test]
    fn exiftool_factory_returns_the_start_error() {
        let program = std::env::temp_dir().join(format!(
            "rawstride-metadata-backend-missing-exiftool-{}",
            crate::fileops::unique_number()
        ));
        let program = program.to_str().unwrap();
        let Err(Error::ExifTool(message)) = ExifToolFactory::new(program, &[]).start() else {
            panic!("expected an ExifTool start error");
        };
        assert!(message.contains("could not start"), "{message}");
        assert!(message.contains(program), "{message}");
    }
}
