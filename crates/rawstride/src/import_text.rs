//! The texts of the import (ADR 0010, T116, rule 13): the dialog, its preview and progress, the
//! finished import with the template's notices, and the messages of the import worker. The
//! drawing code in `main.rs` holds none of them.

use crate::editor::{
    EditorText, WriteReason, editor_text, notice_text, variable_error_text, write_reason_text,
};
use crate::{ImportDone, ItemAction, Preview, PreviewLine};
use rawstride_core::format_bytes;
use rawstride_metadata::edit::EditError;
use rawstride_metadata::safe_write::Meanwhile;
use rawstride_metadata::template_file::TemplateFileError;
use rawstride_metadata::variables::VariableError;
use rawstride_metadata::write_plan::WriteNotice;
use rawstride_metadata::{MIN_EXIFTOOL_VERSION, ToolVersion};
use std::path::Path;

/// A fixed text of the import dialog and of the import's messages (moved from `main.rs`,
/// `import_dialog.rs` and `import_worker.rs`, T116).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportText {
    /// The dialog's title.
    Title,
    /// The source folder's label.
    Source,
    /// The destination folder's label.
    Destination,
    /// The backup check box.
    Backup,
    /// The button that opens a folder dialog.
    Choose,
    /// The folder dialog's title for the source.
    ChooseSource,
    /// The folder dialog's title for the destination.
    ChooseDestination,
    /// The folder dialog's title for the backup.
    ChooseBackup,
    /// The folder template's label.
    FolderTemplate,
    /// The file-name template's label.
    NameTemplate,
    /// The job's label.
    Job,
    /// The first sequence number's label.
    FirstNumber,
    /// The list of the templates' variables.
    Variables,
    /// The check box that ejects the card after the import.
    Eject,
    /// The preview's label.
    Preview,
    /// The button that scans the source again.
    Rescan,
    /// Shown while the preview is made.
    Previewing,
    /// The progress bar's text before the first progress.
    Importing,
    /// The button that cancels a running import.
    Cancel,
    /// The button that hides the dialog while the import runs.
    Hide,
    /// The button that starts a new import after one finished.
    NewImport,
    /// The button that closes the dialog.
    Close,
    /// The button that starts the import.
    Start,
    /// The start button when nothing is copied and the run only adds the files at the
    /// destination already to the card's register (T166).
    MarkCard,
    /// The import worker's queue is full.
    QueueFull,
    /// The import worker has stopped (a request could not be sent).
    WorkerStopped,
    /// The preview or the import ended because the worker stopped (`import_dialog.rs`).
    StoppedMessage,
    /// The card was not ejected because the import was not complete.
    EjectSkipped,
    /// The check box that copies new images only (T158).
    Incremental,
    /// The source has no drive, so it has no ingest register (T158).
    NoRegisterRoot,
    /// Every image of the source was imported earlier (T158).
    AllImportedEarlier,
    /// The label of the metadata template's row (ADR 0017 U13, part U13c, T295).
    MetadataTemplate,
    /// The button that opens the template window with the chosen template (T295).
    EditTemplate,
    /// The button that chooses no template, and the row's text without one (T295).
    NoTemplate,
    /// The open dialog's title for the metadata template (T295).
    ChooseTemplate,
    /// Shown while the metadata template is read at Start (T295).
    ReadingTemplate,
    /// The metadata template row's text when the template window's form was handed to this import
    /// without a template file (ADR 0017 U13-Q21, T298).
    NotSavedThisImport,
}

/// The text of `text`.
pub fn import_text(text: ImportText) -> &'static str {
    match text {
        ImportText::Title => "Import",
        ImportText::Source => "Source",
        ImportText::Destination => "Destination",
        ImportText::Backup => "Backup",
        ImportText::Choose => "Choose…",
        ImportText::ChooseSource => "Choose Source",
        ImportText::ChooseDestination => "Choose Destination",
        ImportText::ChooseBackup => "Choose Backup Destination",
        ImportText::FolderTemplate => "Folder Template",
        ImportText::NameTemplate => "File Name Template",
        ImportText::Job => "Job",
        ImportText::FirstNumber => "First Number",
        ImportText::Variables => {
            "Variables: {year} {year2} {month} {day} {hour} {minute} {second} \
             {date} {time} {make} {model} {name} {seq} {seq:4} {job}"
        }
        ImportText::Eject => {
            "Eject the card when the import is done (nothing is deleted from the card)"
        }
        ImportText::Preview => "Preview",
        ImportText::Rescan => "Search Again",
        ImportText::Previewing => "Previewing …",
        ImportText::Importing => "Importing …",
        ImportText::Cancel => "Cancel",
        ImportText::Hide => "Hide",
        ImportText::NewImport => "New Import",
        ImportText::Close => "Close",
        ImportText::Start => "Start Import",
        ImportText::MarkCard => "Mark Card as Imported",
        ImportText::QueueFull => "The import queue is full.",
        ImportText::WorkerStopped => "Import has stopped.",
        ImportText::StoppedMessage => "The import stopped before it was finished.",
        ImportText::EjectSkipped => "The card was not ejected because the import was not complete.",
        ImportText::Incremental => {
            "Copy new images only (skip what was imported from this card before)"
        }
        ImportText::NoRegisterRoot => {
            "The source is not a drive, so earlier imports cannot be recognised; every image is \
             copied."
        }
        ImportText::AllImportedEarlier => {
            "Every image in the source was imported earlier; there is nothing new to copy."
        }
        ImportText::MetadataTemplate => "Metadata Template:",
        ImportText::EditTemplate => "Edit…",
        ImportText::NoTemplate => "None",
        ImportText::ChooseTemplate => "Choose Metadata Template",
        ImportText::ReadingTemplate => "Reading the metadata template…",
        ImportText::NotSavedThisImport => "Not saved (this import only)",
    }
}

/// The metadata template row's text when the template window's form was handed to this import
/// with the template file `file` (its name) chosen; the file itself is unchanged (ADR 0017
/// U13-Q21, T298).
pub fn template_changed_for_import_text(file: &str) -> String {
    format!("{file} (changed for this import)")
}

/// The submit error when the import's metadata template file `file` (its name) is not there at
/// Start (ADR 0017 U13-Q6, T295).
pub fn template_not_found_text(file: &str) -> String {
    format!("The metadata template {file} was not found. Choose another or None.")
}

/// The submit error when the metadata template `file` cannot be sent to the template reader, which
/// has stopped (T295).
pub fn template_reader_stopped_text(file: &str) -> String {
    format!("The metadata template {file} could not be read: the template reader has stopped.")
}

/// The submit error when the metadata template `file` could not be read at Start; the reason is
/// the error's text as it is (it may name the file again) (T295).
pub fn template_read_error_text(file: &str, error: &TemplateFileError) -> String {
    format!("The metadata template {file} could not be read: {error}")
}

/// The submit error when the metadata template `file` read at Start has no field (T295).
pub fn template_empty_text(file: &str) -> String {
    format!("The metadata template {file} has no field to write.")
}

/// The submit error when a variable of the metadata template `file` is unknown or not closed
/// (`TemplateFile::check_variables`, ADR 0017 U13-Q9, T295), with the metadata window's text of
/// the error.
pub fn template_variables_text(file: &str, error: &VariableError) -> String {
    format!(
        "The metadata template {file} cannot be used: {reason}",
        reason = variable_error_text(error)
    )
}

/// The status-line text of an import that runs hidden: the files copied of all.
pub fn hidden_progress_text(files_done: usize, files_total: usize) -> String {
    format!("Importing {files_done} / {files_total}")
}

/// The status-line text of a hidden import that has finished or was cancelled.
pub fn hidden_done_text(copied: usize, cancelled: bool) -> String {
    match (cancelled, copied) {
        (true, 1) => "Import cancelled: 1 file".to_owned(),
        (true, _) => format!("Import cancelled: {copied} files"),
        (false, 1) => "Import done: 1 file".to_owned(),
        (false, _) => format!("Import done: {copied} files"),
    }
}

/// The line of a finished import that tells how many files an earlier import took and were left
/// out (T158).
pub fn earlier_done_text(n: usize) -> String {
    match n {
        1 => "1 file imported earlier was left out.".to_owned(),
        _ => format!("{n} files imported earlier were left out."),
    }
}

/// The error of a folder template that cannot be parsed.
pub fn folder_template_error_text(error: &str) -> String {
    format!("Folder Template: {error}")
}

/// The error of a file-name template that cannot be parsed.
pub fn name_template_error_text(error: &str) -> String {
    format!("File Name Template: {error}")
}

/// The error when the source cannot be scanned.
pub fn scan_error_text(source: &Path, error: &str) -> String {
    format!("Could not read {}: {error}", source.display())
}

/// The line listed for the import's metadata template when the started ExifTool is older than
/// [`MIN_EXIFTOOL_VERSION`]; nothing is written (ADR 0007 §11, D9, T101).
pub fn exiftool_too_old_text(file: &str, version: ToolVersion) -> String {
    format!("{file}: ExifTool {version} is too old (at least {MIN_EXIFTOOL_VERSION} is needed)")
}

/// The line listed for the import's metadata template when no ExifTool is at hand to write it.
pub fn exiftool_unavailable_text(file: &str) -> String {
    format!("{file}: ExifTool is not available")
}

/// The line of a finished import for one notice of the template's write to `file` (ADR 0017
/// U13-Q19): the file's name and the notice's text.
pub fn template_notice_text(file: &str, notice: &WriteNotice) -> String {
    format!("{file}: {notice}", notice = notice_text(notice))
}

/// Why the template could not be written to an image, for the line that names it: the reason as
/// everywhere when another program saved or removed the sidecar meanwhile (ADR 0032 Q-E37), else
/// the error's own text.
pub fn template_failure_reason(error: &EditError) -> String {
    let meanwhile = match error {
        EditError::Write(error) => error.meanwhile,
        _ => None,
    };
    match meanwhile {
        Some(Meanwhile::Changed) => write_reason_text(&WriteReason::ChangedMeanwhile),
        Some(Meanwhile::Removed) => write_reason_text(&WriteReason::RemovedMeanwhile),
        None => error.to_string(),
    }
}

/// The line for a written template that kept another program's version of `file`'s sidecar as the
/// file `kept` (ADR 0032 Q-E32).
pub fn template_version_kept_text(file: &str, kept: &str) -> String {
    editor_text(&EditorText::VersionKeptOf {
        file: file.to_string(),
        kept: kept.to_string(),
    })
}

/// The most notices of the template's writes listed in a finished import's lines.
const MAX_NOTICE_LINES: usize = 10;

/// The most IPTC errors listed in a finished import's lines; the rest are counted in one line.
const MAX_IPTC_LINES: usize = 10;

/// Returns the preview summary as in the Tauri app.
pub fn preview_summary(p: &Preview) -> String {
    if p.shots == 0 && p.earlier > 0 {
        return import_text(ImportText::AllImportedEarlier).to_string();
    }
    if p.shots == 0 {
        return "No images were found in the source.".to_string();
    }
    let bytes = format_bytes(p.bytes_to_copy);
    let mut parts = vec![
        match p.shots {
            1 => "1 image".to_string(),
            shots => format!("{shots} images"),
        },
        match p.files_to_copy {
            1 => format!("1 file to copy ({bytes})"),
            files => format!("{files} files to copy ({bytes})"),
        },
    ];
    match p.present {
        0 => {}
        1 => parts.push("1 already exists".to_string()),
        present => parts.push(format!("{present} already exist")),
    }
    match p.earlier {
        0 => {}
        1 => parts.push("1 file imported earlier".to_string()),
        earlier => parts.push(format!("{earlier} files imported earlier")),
    }
    if p.renamed > 0 {
        parts.push(format!("{} renamed because of a name conflict", p.renamed));
    }
    if p.no_exif > 0 {
        parts.push(format!(
            "{} without an EXIF date (the file date is used)",
            p.no_exif
        ));
    }
    parts.join(" · ")
}

/// Returns one line for the preview plan.
pub fn preview_line(line: &PreviewLine) -> String {
    let mut text = format!("{}  →  {}", line.source_name, line.rel);
    match line.action {
        ItemAction::Renamed => text.push_str("  (name conflict)"),
        ItemAction::Present => text.push_str("  (already exists)"),
        ItemAction::BackupOnly => text.push_str("  (backup only)"),
        ItemAction::Copy => {}
    }
    text
}

/// Returns the "and {n} more" line if applicable.
pub fn more_lines(p: &Preview) -> Option<String> {
    if p.items_total > p.lines.len() {
        Some(format!("… and {} more", p.items_total - p.lines.len()))
    } else {
        None
    }
}

/// Returns the progress text during an import.
pub fn progress_text(p: &rawstride_ingest::Progress) -> String {
    format!(
        "Copying and verifying {} / {} · {} of {} · {}",
        p.files_done,
        p.files_total,
        format_bytes(p.bytes_done),
        format_bytes(p.bytes_total),
        p.current
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default()
    )
}

/// Returns the progress text while ejecting the source card.
pub fn ejecting_progress_text(source: &Path) -> String {
    format!("Ejecting {} …", source.display())
}

#[derive(Debug)]
pub struct DoneLine {
    pub text: String,
    pub error: bool,
}

/// Returns the summary lines for a finished import.
pub fn done_lines(done: &ImportDone) -> Vec<DoneLine> {
    if let Some(error) = &done.error {
        return vec![DoneLine {
            text: error.clone(),
            error: true,
        }];
    }

    let mut lines = Vec::new();
    let seconds = done.elapsed.as_secs_f64();
    let speed = if seconds > 0.0 {
        // Rounded, as `toFixed(0)` in the Tauri dialog.
        format!(" · {:.0} MB/s", done.bytes as f64 / 1_000_000.0 / seconds)
    } else {
        "".to_string()
    };
    let bytes = format_bytes(done.bytes);
    let copied = done.copied;
    let mut summary = match (done.cancelled, copied) {
        (true, 1) => {
            format!("Cancelled: 1 file copied and verified ({bytes} in {seconds:.1} s{speed})")
        }
        (true, _) => {
            format!(
                "Cancelled: {copied} files copied and verified ({bytes} in {seconds:.1} s{speed})"
            )
        }
        (false, 1) => {
            format!("Done: 1 file copied and verified ({bytes} in {seconds:.1} s{speed})")
        }
        (false, _) => {
            format!("Done: {copied} files copied and verified ({bytes} in {seconds:.1} s{speed})")
        }
    };
    if done.present > 0 {
        summary.push_str(&format!(", {} already existed", done.present));
    }
    summary.push('.');
    lines.push(DoneLine {
        text: summary,
        error: false,
    });
    if done.earlier > 0 {
        lines.push(DoneLine {
            text: earlier_done_text(done.earlier),
            error: false,
        });
    }

    for (i, failure) in done.failed.iter().enumerate() {
        if i >= 20 {
            lines.push(DoneLine {
                text: format!("… and {} more", done.failed.len() - 20),
                error: true,
            });
            break;
        }
        lines.push(DoneLine {
            text: format!("Failed: {failure}"),
            error: true,
        });
    }

    for error in done.iptc_errors.iter().take(MAX_IPTC_LINES) {
        lines.push(DoneLine {
            text: format!("IPTC: {error}"),
            error: true,
        });
    }
    if done.iptc_errors.len() > MAX_IPTC_LINES {
        lines.push(DoneLine {
            text: format!("… and {} more", done.iptc_errors.len() - MAX_IPTC_LINES),
            error: true,
        });
    }

    // What was not saved stands before what was kept.
    let line = |error: bool| move |text: String| DoneLine { text, error };
    let some_of = |all: &[String]| {
        let more = all.len().saturating_sub(MAX_NOTICE_LINES);
        let more = (more > 0).then(|| format!("… and {more} more"));
        let some = all.iter().take(MAX_NOTICE_LINES).cloned();
        some.chain(more).collect::<Vec<_>>()
    };
    lines.extend(some_of(&done.note.unsaved).into_iter().map(line(true)));
    lines.extend(done.left_count.iter().cloned().map(line(true)));

    // Every one: each names a file that holds another program's metadata.
    for kept in &done.kept_versions {
        lines.push(DoneLine {
            text: kept.clone(),
            error: false,
        });
    }

    lines.extend(some_of(&done.note.other).into_iter().map(line(false)));

    for notice in done.template_notices.iter().take(MAX_NOTICE_LINES) {
        lines.push(DoneLine {
            text: notice.clone(),
            error: false,
        });
    }
    if done.template_notices.len() > MAX_NOTICE_LINES {
        lines.push(DoneLine {
            text: format!(
                "… and {} more",
                done.template_notices.len() - MAX_NOTICE_LINES
            ),
            error: false,
        });
    }

    if let Some(register_error) = &done.register_error {
        lines.push(DoneLine {
            text: register_error.clone(),
            error: true,
        });
    }

    if let Some(eject) = &done.eject {
        lines.push(DoneLine {
            text: eject.clone(),
            error: false,
        });
    }

    if done.folders.len() > 1 {
        let folder_texts: Vec<String> = done
            .folders
            .iter()
            .map(|(name, count)| format!("{name} ({count})"))
            .collect();
        lines.push(DoneLine {
            text: format!("Folders: {}", folder_texts.join(", ")),
            error: false,
        });
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;

    /// Every kept version is listed, however many the import has.
    #[test]
    fn every_kept_version_is_a_line_of_the_finished_import() {
        let kept: Vec<String> = (0..25)
            .map(|index| template_version_kept_text(&format!("{index}.ARW"), "x.pwbak-1.xmp"))
            .collect();
        assert_eq!(
            kept[3],
            "3.ARW: saved, but another program changed the file at the same moment; its version \
             is kept as x.pwbak-1.xmp"
        );
        let done = ImportDone {
            iptc_errors: vec!["a.ARW: error".to_string()],
            kept_versions: kept.clone(),
            template_notices: vec!["b.ARW: notice".to_string()],
            ..ImportDone::default()
        };
        let lines: Vec<String> = done_lines(&done)
            .into_iter()
            .map(|line| line.text)
            .collect();
        assert_eq!(lines[1], "IPTC: a.ARW: error");
        assert_eq!(lines[2..27], kept);
        assert_eq!(lines[27], "b.ARW: notice");
    }

    /// What was not saved is an error and comes first, with its number; each list is short, and a
    /// line says how many more there are (T730).
    #[test]
    fn the_finished_import_has_the_lines_of_the_notes() {
        let line = |text: &str, count: usize| -> Vec<String> {
            (0..count).map(|n| format!("{n}.ARW: {text}")).collect()
        };
        let lines_of = |unsaved: usize, other: usize, left_count: Option<&str>| {
            let done = ImportDone {
                note: Box::new(crate::NoteLines {
                    unsaved: line("left", unsaved),
                    other: line("a detail", other),
                }),
                left_count: left_count.map(str::to_owned),
                kept_versions: vec!["a version".into()],
                template_notices: vec!["a notice".into()],
                ..ImportDone::default()
            };
            let lines = done_lines(&done).into_iter().skip(1);
            lines
                .map(|line| (line.text, line.error))
                .collect::<Vec<_>>()
        };
        let own = |text: &str, error| (text.to_owned(), error);
        assert_eq!(
            lines_of(2, 1, Some("the number")),
            [
                own("0.ARW: left", true),
                own("1.ARW: left", true),
                own("the number", true),
                own("a version", false),
                own("0.ARW: a detail", false),
                own("a notice", false),
            ]
        );
        let long = lines_of(11, 12, Some("the number"));
        assert_eq!(long.len(), 11 + 2 + 11 + 1);
        assert_eq!(long[9], own("9.ARW: left", true));
        assert!(long[10].0.contains(" 1 ") && long[10].1, "{:?}", long[10]);
        assert_eq!(long[11], own("the number", true));
        assert!(long[23].0.contains(" 2 ") && !long[23].1, "{:?}", long[23]);
        assert_eq!(lines_of(10, 0, None).len(), 12);
    }

    fn empty_preview() -> Preview {
        Preview {
            shots: 0,
            files_to_copy: 0,
            bytes_to_copy: 0,
            present: 0,
            renamed: 0,
            no_exif: 0,
            items_total: 0,
            lines: Vec::new(),
            earlier: 0,
            register_note: None,
        }
    }

    #[test]
    fn summary_with_zero_shots() {
        let p = Preview {
            shots: 0,
            ..empty_preview()
        };
        assert_eq!(preview_summary(&p), "No images were found in the source.");
    }

    #[test]
    fn summary_with_everything() {
        let p = Preview {
            shots: 10,
            files_to_copy: 15,
            bytes_to_copy: 1_048_576,
            present: 5,
            renamed: 2,
            no_exif: 3,
            ..empty_preview()
        };
        assert_eq!(
            preview_summary(&p),
            "10 images · 15 files to copy (1.0 MB) · 5 already exist · 2 renamed because of a name conflict · 3 without an EXIF date (the file date is used)"
        );
    }

    /// Singular and plural of the counted texts (T117).
    #[test]
    fn counted_texts_have_singular_and_plural() {
        let one = Preview {
            shots: 1,
            files_to_copy: 1,
            bytes_to_copy: 1024,
            present: 1,
            renamed: 1,
            no_exif: 1,
            ..empty_preview()
        };
        assert_eq!(
            preview_summary(&one),
            "1 image · 1 file to copy (1.0 KB) · 1 already exists · 1 renamed because of a name \
             conflict · 1 without an EXIF date (the file date is used)"
        );
        let two = Preview {
            shots: 2,
            files_to_copy: 2,
            bytes_to_copy: 1024,
            present: 2,
            ..empty_preview()
        };
        assert_eq!(
            preview_summary(&two),
            "2 images · 2 files to copy (1.0 KB) · 2 already exist"
        );
        assert_eq!(hidden_done_text(1, false), "Import done: 1 file");
        assert_eq!(hidden_done_text(2, false), "Import done: 2 files");
        assert_eq!(hidden_done_text(1, true), "Import cancelled: 1 file");
        assert_eq!(hidden_done_text(2, true), "Import cancelled: 2 files");
        let done = |copied, cancelled| {
            done_lines(&ImportDone {
                copied,
                cancelled,
                ..ImportDone::default()
            })[0]
                .text
                .clone()
        };
        assert_eq!(
            done(1, false),
            "Done: 1 file copied and verified (0 B in 0.0 s)."
        );
        assert_eq!(
            done(2, false),
            "Done: 2 files copied and verified (0 B in 0.0 s)."
        );
        assert_eq!(
            done(1, true),
            "Cancelled: 1 file copied and verified (0 B in 0.0 s)."
        );
        assert_eq!(
            done(2, true),
            "Cancelled: 2 files copied and verified (0 B in 0.0 s)."
        );
    }

    #[test]
    fn lines_and_more_lines() {
        let line = PreviewLine {
            source_name: "A.ARW".to_string(),
            rel: "folder/A.ARW".to_string(),
            action: ItemAction::Renamed,
        };
        assert_eq!(
            preview_line(&line),
            "A.ARW  →  folder/A.ARW  (name conflict)"
        );
        assert_eq!(
            preview_line(&PreviewLine {
                action: ItemAction::Present,
                ..line.clone()
            }),
            "A.ARW  →  folder/A.ARW  (already exists)"
        );
        assert_eq!(
            preview_line(&PreviewLine {
                action: ItemAction::BackupOnly,
                ..line.clone()
            }),
            "A.ARW  →  folder/A.ARW  (backup only)"
        );
        assert_eq!(
            preview_line(&PreviewLine {
                action: ItemAction::Copy,
                ..line.clone()
            }),
            "A.ARW  →  folder/A.ARW"
        );

        let p = Preview {
            items_total: 25,
            lines: vec![line; 20],
            ..empty_preview()
        };
        assert_eq!(more_lines(&p), Some("… and 5 more".to_string()));
        assert_eq!(more_lines(&empty_preview()), None);
    }

    #[test]
    fn progress() {
        let p = rawstride_ingest::Progress {
            files_done: 5,
            files_total: 10,
            bytes_done: 512 * 1024,
            bytes_total: 1024 * 1024,
            current: PathBuf::from("source/image.ARW"),
        };
        assert_eq!(
            progress_text(&p),
            "Copying and verifying 5 / 10 · 512.0 KB of 1.0 MB · image.ARW"
        );
        assert_eq!(
            progress_text(&rawstride_ingest::Progress::default()),
            "Copying and verifying 0 / 0 · 0 B of 0 B · "
        );
    }

    #[test]
    fn ejecting_progress_includes_the_source_path() {
        assert_eq!(
            ejecting_progress_text(Path::new(r"E:\DCIM")),
            "Ejecting E:\\DCIM …"
        );
    }

    #[test]
    fn done_success_with_one_folder() {
        let done = ImportDone {
            copied: 10,
            bytes: 10_000_000,
            elapsed: Duration::from_secs(2),
            folders: vec![("C:/Foto/2026".to_string(), 10)],
            ..ImportDone::default()
        };
        let lines = done_lines(&done);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0].text,
            "Done: 10 files copied and verified (9.5 MB in 2.0 s · 5 MB/s)."
        );
        assert!(!lines[0].error);
    }

    #[test]
    fn done_success_with_zero_values_has_no_speed_or_folder_line() {
        let lines = done_lines(&ImportDone::default());
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0].text,
            "Done: 0 files copied and verified (0 B in 0.0 s)."
        );
        assert!(!lines[0].error);
    }

    #[test]
    fn done_cancelled_with_failures_and_folders() {
        let done = ImportDone {
            copied: 1,
            present: 2,
            bytes: 1_000_000,
            elapsed: Duration::from_secs(1),
            cancelled: true,
            failed: (0..25).map(|i| format!("img{i}.jpg")).collect(),
            folders: vec![("F1".to_string(), 1), ("F2".to_string(), 1)],
            ..ImportDone::default()
        };
        let lines = done_lines(&done);
        assert_eq!(
            lines[0].text,
            "Cancelled: 1 file copied and verified (976.6 KB in 1.0 s · 1 MB/s), 2 already existed."
        );
        assert_eq!(lines[1].text, "Failed: img0.jpg");
        assert!(lines[1].error);
        assert_eq!(lines[21].text, "… and 5 more");
        assert_eq!(lines[22].text, "Folders: F1 (1), F2 (1)");
    }

    #[test]
    fn done_speed_is_rounded_like_the_tauri_dialog() {
        let done = ImportDone {
            copied: 1,
            bytes: 4_600_000,
            elapsed: Duration::from_secs(1),
            ..ImportDone::default()
        };
        assert_eq!(
            done_lines(&done)[0].text,
            "Done: 1 file copied and verified (4.4 MB in 1.0 s · 5 MB/s)."
        );
    }

    #[test]
    fn done_with_error() {
        let done = ImportDone {
            error: Some("Disk full".to_string()),
            ..ImportDone::default()
        };
        let lines = done_lines(&done);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Disk full");
        assert!(lines[0].error);
    }

    #[test]
    fn done_includes_eject_message_after_iptc_errors_as_a_normal_line() {
        let done = ImportDone {
            iptc_errors: vec!["A001.ARW: metadata error".to_string()],
            eject: Some("E: has been ejected and can be removed.".to_string()),
            ..ImportDone::default()
        };

        let lines = done_lines(&done);

        assert_eq!(lines[1].text, "IPTC: A001.ARW: metadata error");
        assert!(lines[1].error);
        assert_eq!(lines[2].text, "E: has been ejected and can be removed.");
        assert!(!lines[2].error);
    }

    #[test]
    fn done_includes_at_most_ten_iptc_errors_after_copy_failures() {
        let done = ImportDone {
            failed: vec!["copy failure".to_string()],
            iptc_errors: (0..12)
                .map(|index| format!("image{index}.ARW: error"))
                .collect(),
            ..ImportDone::default()
        };
        let lines = done_lines(&done);

        assert_eq!(lines[1].text, "Failed: copy failure");
        assert!(lines[1].error);
        // T294 review: the two left out are counted in one error line after the ten.
        assert_eq!(lines.len(), 13);
        assert_eq!(lines[2].text, "IPTC: image0.ARW: error");
        assert_eq!(lines[11].text, "IPTC: image9.ARW: error");
        assert_eq!(lines[12].text, "… and 2 more");
        assert!(lines[2..].iter().all(|line| line.error));
    }

    /// T294 review: exactly ten IPTC errors are all listed, with no count line.
    #[test]
    fn done_lines_count_no_iptc_errors_when_ten_are_listed() {
        let done = ImportDone {
            iptc_errors: (0..10)
                .map(|index| format!("image{index}.ARW: error"))
                .collect(),
            ..ImportDone::default()
        };
        let lines = done_lines(&done);

        assert_eq!(lines.len(), 11);
        assert_eq!(lines[10].text, "IPTC: image9.ARW: error");
    }

    /// T294 (U13-Q19): the line of one notice of the template's write.
    #[test]
    fn template_notice_text_names_the_file_and_the_notice() {
        assert_eq!(
            template_notice_text(
                "A001.jpg",
                &WriteNotice::Truncated {
                    property: "photoshop:Headline".to_string()
                }
            ),
            "A001.jpg: Headline was truncated in IIM; XMP has the whole text"
        );
        assert_eq!(
            template_notice_text("A002.jpg", &WriteNotice::IimConvertedToUtf8),
            "A002.jpg: The IIM texts were rewritten as UTF-8"
        );
    }

    /// T294: the template's notices come after the `IPTC:` lines, as normal lines with no prefix.
    #[test]
    fn done_lines_show_the_template_notices_after_the_iptc_lines() {
        let done = ImportDone {
            iptc_errors: vec!["A001.ARW: metadata error".to_string()],
            template_notices: (0..3)
                .map(|index| format!("image{index}.jpg: notice"))
                .collect(),
            eject: Some("E: has been ejected and can be removed.".to_string()),
            ..ImportDone::default()
        };
        let lines = done_lines(&done);
        assert_eq!(lines[1].text, "IPTC: A001.ARW: metadata error");
        assert!(lines[1].error);
        assert_eq!(
            lines[2..5]
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            [
                "image0.jpg: notice",
                "image1.jpg: notice",
                "image2.jpg: notice"
            ]
        );
        assert!(lines[2..5].iter().all(|line| !line.error));
        assert_eq!(lines[5].text, "E: has been ejected and can be removed.");
        assert_eq!(lines.len(), 6);
    }

    /// T294: at most ten notices are listed, then one normal line with the count of the rest.
    #[test]
    fn done_lines_show_at_most_ten_template_notices() {
        let done = ImportDone {
            template_notices: (0..12)
                .map(|index| format!("image{index}.jpg: notice"))
                .collect(),
            ..ImportDone::default()
        };
        let lines = done_lines(&done);
        assert_eq!(lines.len(), 12);
        assert_eq!(lines[1].text, "image0.jpg: notice");
        assert_eq!(lines[10].text, "image9.jpg: notice");
        assert_eq!(lines[11].text, "… and 2 more");
        assert!(lines[1..].iter().all(|line| !line.error));
    }

    /// One example of each text moved here by T116, as it was before.
    #[test]
    fn every_moved_import_text_keeps_its_wording() {
        let texts = [
            (ImportText::Title, "Import"),
            (ImportText::Source, "Source"),
            (ImportText::Destination, "Destination"),
            (ImportText::Backup, "Backup"),
            (ImportText::Choose, "Choose…"),
            (ImportText::ChooseSource, "Choose Source"),
            (ImportText::ChooseDestination, "Choose Destination"),
            (ImportText::ChooseBackup, "Choose Backup Destination"),
            (ImportText::FolderTemplate, "Folder Template"),
            (ImportText::NameTemplate, "File Name Template"),
            (ImportText::Job, "Job"),
            (ImportText::FirstNumber, "First Number"),
            (
                ImportText::Variables,
                "Variables: {year} {year2} {month} {day} {hour} {minute} {second} {date} {time} \
                 {make} {model} {name} {seq} {seq:4} {job}",
            ),
            (
                ImportText::Eject,
                "Eject the card when the import is done (nothing is deleted from the card)",
            ),
            (ImportText::Preview, "Preview"),
            (ImportText::Rescan, "Search Again"),
            (ImportText::Previewing, "Previewing …"),
            (ImportText::Importing, "Importing …"),
            (ImportText::Cancel, "Cancel"),
            (ImportText::Hide, "Hide"),
            (ImportText::NewImport, "New Import"),
            (ImportText::Close, "Close"),
            (ImportText::Start, "Start Import"),
            (ImportText::QueueFull, "The import queue is full."),
            (ImportText::WorkerStopped, "Import has stopped."),
            (
                ImportText::StoppedMessage,
                "The import stopped before it was finished.",
            ),
            (
                ImportText::EjectSkipped,
                "The card was not ejected because the import was not complete.",
            ),
        ];
        for (text, expected) in texts {
            assert_eq!(import_text(text), expected, "{text:?}");
        }
        assert_eq!(hidden_progress_text(0, 0), "Importing 0 / 0");
        assert_eq!(hidden_progress_text(3, 12), "Importing 3 / 12");
        assert_eq!(hidden_done_text(5, false), "Import done: 5 files");
        assert_eq!(hidden_done_text(5, true), "Import cancelled: 5 files");
        assert_eq!(
            folder_template_error_text("ogiltig"),
            "Folder Template: ogiltig"
        );
        assert_eq!(
            name_template_error_text("ogiltig"),
            "File Name Template: ogiltig"
        );
        assert_eq!(
            scan_error_text(Path::new("E:/DCIM"), "nekad"),
            "Could not read E:/DCIM: nekad"
        );
        assert_eq!(
            exiftool_too_old_text(
                "A001.jpg",
                ToolVersion {
                    major: 12,
                    minor: 40
                }
            ),
            "A001.jpg: ExifTool 12.40 is too old (at least 13.64 is needed)"
        );
        assert_eq!(
            exiftool_unavailable_text("A001.jpg"),
            "A001.jpg: ExifTool is not available"
        );
    }

    // ---------- the metadata template's row and messages (ADR 0017 U13, part U13c, T295) ----------

    #[test]
    fn the_template_row_texts_are_exact() {
        let texts = [
            (ImportText::MetadataTemplate, "Metadata Template:"),
            (ImportText::Choose, "Choose…"),
            (ImportText::EditTemplate, "Edit…"),
            (ImportText::NoTemplate, "None"),
            (ImportText::ChooseTemplate, "Choose Metadata Template"),
            (
                ImportText::ReadingTemplate,
                "Reading the metadata template…",
            ),
        ];
        for (text, expected) in texts {
            assert_eq!(import_text(text), expected, "{text:?}");
        }
    }

    #[test]
    fn the_template_row_texts_of_an_edit_for_this_import_are_exact() {
        assert_eq!(
            template_changed_for_import_text("News.xmp"),
            "News.xmp (changed for this import)"
        );
        assert_eq!(
            import_text(ImportText::NotSavedThisImport),
            "Not saved (this import only)"
        );
    }

    #[test]
    fn the_template_messages_are_exact() {
        assert_eq!(
            template_not_found_text("News.xmp"),
            "The metadata template News.xmp was not found. Choose another or None."
        );
        assert_eq!(
            template_reader_stopped_text("News.xmp"),
            "The metadata template News.xmp could not be read: the template reader has stopped."
        );
        assert_eq!(
            template_read_error_text(
                "News.xmp",
                &TemplateFileError::NotXmp {
                    path: PathBuf::from(r"C:\t\News.xmp"),
                    file_type: "TXT".to_string(),
                }
            ),
            r"The metadata template News.xmp could not be read: C:\t\News.xmp is not an XMP file (TXT)"
        );
        assert_eq!(
            template_empty_text("News.xmp"),
            "The metadata template News.xmp has no field to write."
        );
        assert_eq!(
            template_variables_text("News.xmp", &VariableError::Unknown("job".to_string())),
            "The metadata template News.xmp cannot be used: {job} is not a variable. Variables: \
             {date} {year} {month} {day} {time} {make} {model} {name} {folder}. Write {{ or }} \
             for a brace."
        );
        assert_eq!(
            template_variables_text("News.xmp", &VariableError::UnexpectedClose),
            "The metadata template News.xmp cannot be used: A } is not opened. Write }} for a \
             brace."
        );
    }

    // ---------- copy new images only (T158) ----------

    #[test]
    fn the_incremental_texts_keep_their_wording() {
        assert_eq!(
            import_text(ImportText::Incremental),
            "Copy new images only (skip what was imported from this card before)"
        );
        assert_eq!(
            import_text(ImportText::NoRegisterRoot),
            "The source is not a drive, so earlier imports cannot be recognised; every image is \
             copied."
        );
        assert_eq!(
            import_text(ImportText::AllImportedEarlier),
            "Every image in the source was imported earlier; there is nothing new to copy."
        );
        assert_eq!(import_text(ImportText::MarkCard), "Mark Card as Imported");
        assert_eq!(
            earlier_done_text(1),
            "1 file imported earlier was left out."
        );
        assert_eq!(
            earlier_done_text(3),
            "3 files imported earlier were left out."
        );
    }

    #[test]
    fn summary_counts_the_files_imported_earlier() {
        let one = Preview {
            shots: 2,
            files_to_copy: 2,
            bytes_to_copy: 1024,
            present: 1,
            earlier: 1,
            ..empty_preview()
        };
        assert_eq!(
            preview_summary(&one),
            "2 images · 2 files to copy (1.0 KB) · 1 already exists · 1 file imported earlier"
        );
        let many = Preview {
            shots: 2,
            files_to_copy: 2,
            bytes_to_copy: 1024,
            earlier: 4,
            ..empty_preview()
        };
        assert_eq!(
            preview_summary(&many),
            "2 images · 2 files to copy (1.0 KB) · 4 files imported earlier"
        );
    }

    #[test]
    fn summary_when_every_image_was_imported_earlier() {
        let p = Preview {
            shots: 0,
            earlier: 3,
            ..empty_preview()
        };
        assert_eq!(
            preview_summary(&p),
            "Every image in the source was imported earlier; there is nothing new to copy."
        );
    }

    #[test]
    fn done_lines_tell_the_files_left_out_right_after_the_summary() {
        for (earlier, text) in [
            (1, "1 file imported earlier was left out."),
            (5, "5 files imported earlier were left out."),
        ] {
            let lines = done_lines(&ImportDone {
                failed: vec!["copy failure".to_string()],
                earlier,
                ..ImportDone::default()
            });
            assert_eq!(lines[1].text, text);
            assert!(!lines[1].error);
            assert_eq!(lines[2].text, "Failed: copy failure");
        }
        assert_eq!(done_lines(&ImportDone::default()).len(), 1);
    }

    #[test]
    fn done_lines_put_the_register_error_right_before_the_eject_line() {
        let done = ImportDone {
            iptc_errors: vec!["A001.ARW: metadata error".to_string()],
            register_error: Some("The card could not be marked as imported: denied.".to_string()),
            eject: Some("E: has been ejected and can be removed.".to_string()),
            ..ImportDone::default()
        };
        let lines = done_lines(&done);
        assert_eq!(lines[1].text, "IPTC: A001.ARW: metadata error");
        assert_eq!(
            lines[2].text,
            "The card could not be marked as imported: denied."
        );
        assert!(lines[2].error);
        assert_eq!(lines[3].text, "E: has been ejected and can be removed.");
        assert!(!lines[3].error);
        assert_eq!(lines.len(), 4);
    }
}
