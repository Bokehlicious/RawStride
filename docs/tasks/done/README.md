# Finished tasks

Reviewed and committed. Kept for history; a new task does not need them. The task text is as it
was when the task was done, so "this file", "below" and "the Log" in T1–T115 mean the old
`docs/agent-tasks.md` (split into this folder on 2026-11-13); its Log table is
[log-2026-11-08-to-2026-11-13.md](log-2026-11-08-to-2026-11-13.md).

| Task | Title |
|---|---|
| [T1](T001-fix-the-five-existing-clippy-warnings.md) | Fix the five existing clippy warnings |
| [T2](T002-pw-loupe-use-the-workspace-dependency-for-pw.md) | pw-loupe: use the workspace dependency for pw-metadata |
| [T3](T003-pw-loupe-typed-metadata-state-instead-of.md) | pw-loupe: typed metadata state instead of comparing display text |
| [T4](T004-ingest-summary-only-count-files-that-were.md) | Ingest summary: only count files that were copied or already present |
| [T5](T005-card-eject-in-pw-ingest-safer-powershell-call.md) | Card eject in pw-ingest: safer PowerShell call and a real wait |
| [T6](T006-real-file-tests-part-1-pw-metadata-pw-ingest-pw.md) | Real-file tests, part 1 (pw-metadata, pw-ingest, pw-libjpeg): never pass silently |
| [T7](T007-format-the-files-that-cargo-fmt-check-reports.md) | Format the files that `cargo fmt --check` reports |
| [T8](T008-move-reusable-ingest-helpers-from-src-tauri-to.md) | Move reusable ingest helpers from src-tauri to pw-ingest |
| [T9](T009-eject-polish-readable-exit-status-fast-timeout.md) | Eject polish: readable exit status, fast timeout test, no dead code off Windows |
| [T10](T010-card-eject-try-again-when-windows-is-still-busy.md) | Card eject: try again when Windows is still busy after the import |
| [T11](T011-card-eject-keep-powershell-running-until-the.md) | Card eject: keep PowerShell running until the card is gone |
| [T12](T012-real-file-tests-part-2-pw-raw-pw-viewcore.md) | Real-file tests, part 2 (pw-raw, pw-viewcore) |
| [T13](T013-real-file-tests-part-3-pw-libraw.md) | Real-file tests, part 3 (pw-libraw) |
| [T14](T014-real-file-tests-part-4-pw-rawview-with-libraw.md) | Real-file tests, part 4 (pw-rawview with LibRaw) |
| [T15](T015-a-script-that-runs-the-checks-and-writes-a.md) | A script that runs the checks and writes a readable report |
| [T16](T016-developer-setup-document-what-the-tests-need.md) | Developer setup: document what the tests need |
| [T17](T017-test-inventory.md) | Test inventory |
| [T18](T018-pw-ingest-split-paths-rs-and-restore-the.md) | pw-ingest: split `paths.rs` and restore the explanations |
| [T19](T019-pw-viewcore-run-the-not-a-raw-file-test-in.md) | pw-viewcore: run the "not a RAW file" test in every test run |
| [T20](T020-adr-0010-m1-move-card-detection-and-request.md) | ADR 0010 M1: move card detection and request validation to pw-ingest |
| [T21](T021-adr-0010-m2-folder-tabs-in-pw-loupe.md) | ADR 0010 M2: folder tabs in pw-loupe |
| [T22](T022-pw-ingest-tidy-the-import-api-before-the-egui.md) | pw-ingest: tidy the import API before the egui dialog uses it |
| [T23](T023-adr-0011-k1-thumbnail-extraction-in-pw.md) | ADR 0011 K1: thumbnail extraction in pw-thumbcache |
| [T24](T024-adr-0011-k2-thumbnail-worker-and-in-memory-cache.md) | ADR 0011 K2: thumbnail worker and in-memory cache |
| [T25](T025-adr-0011-k3-grid-model-in-pw-loupe.md) | ADR 0011 K3: grid model in pw-loupe |
| [T26](T026-adr-0011-k4a-pw-thumbcache-skip-duplicate.md) | ADR 0011 K4a: pw-thumbcache — skip duplicate requests, export the image type |
| [T27](T027-adr-0011-k4b-thumbnail-bookkeeping-for-the-grid.md) | ADR 0011 K4b: thumbnail bookkeeping for the grid (plain Rust) |
| [T28](T028-adr-0011-k4c-draw-the-contact-sheet.md) | ADR 0011 K4c: draw the contact sheet |
| [T29](T029-adr-0011-k4d-switch-between-grid-and-loupe-size.md) | ADR 0011 K4d: switch between grid and loupe, size control |
| [T30](T030-adr-0010-m4a-import-form-and-preview-summary.md) | ADR 0010 M4a: import form and preview summary (plain Rust) |
| [T31](T031-adr-0010-m4b-import-worker-background-thread.md) | ADR 0010 M4b: import worker (background thread) |
| [T32](T032-adr-0010-m4c-import-dialog-state-machine-plain.md) | ADR 0010 M4c: import dialog state machine (plain Rust) |
| [T33](T033-adr-0010-m4d-validate-the-import-form-on-the.md) | ADR 0010 M4d: validate the import form on the worker thread (G2) |
| [T34](T034-adr-0010-m5a-card-detection-on-the-worker.md) | ADR 0010 M5a: card detection on the worker, dialog keys and texts (plain Rust) |
| [T35](T035-adr-0010-m5b-draw-the-import-dialog-editing-and.md) | ADR 0010 M5b: draw the import dialog (editing and preview) |
| [T36](T036-adr-0010-m5c-run-the-import-and-open-the-result.md) | ADR 0010 M5c: run the import and open the result in a new tab |
| [T37](T037-adr-0010-m7a-backup-destination.md) | ADR 0010 M7a: backup destination |
| [T38](T038-adr-0010-m7b-job-name-and-first-running-number.md) | ADR 0010 M7b: job name and first running number |
| [T39](T039-adr-0010-m7c-iptc-template-on-the-new-copies.md) | ADR 0010 M7c: IPTC template on the new copies |
| [T40](T040-adr-0010-m7d-eject-the-card-after-the-import.md) | ADR 0010 M7d: eject the card after the import |
| [T41](T041-adr-0013-b1-rating-keys-applying-a-key-rating.md) | ADR 0013 B1: rating keys, applying a key, rating texts (plain Rust) |
| [T42](T042-adr-0013-b2-rating-store-and-write-queue-plain.md) | ADR 0013 B2: rating store and write queue (plain Rust) |
| [T43](T043-adr-0013-b3-rating-keys-and-display-in-the-grid.md) | ADR 0013 B3: rating keys and display in the grid and the loupe |
| [T44](T044-adr-0013-b4-finish-pending-rating-writes-on-exit.md) | ADR 0013 B4: finish pending rating writes on exit |
| [T45](T045-adr-0013-b2-follow-up-send-the-folder-read.md) | ADR 0013 B2 follow-up: send the folder read again when the metadata queue is full |
| [T46](T046-adr-0013-5-rounded-inset-label-bar-in-the-grid.md) | ADR 0013 §5: rounded, inset label bar in the grid and the loupe badge |
| [T47](T047-pw-loupe-does-not-start-since-t44-embed-the.md) | pw-loupe does not start since T44: embed the Common Controls 6 manifest |
| [T48](T048-pw-metadata-a-write-that-exiftool-refused-is.md) | pw-metadata: a write that ExifTool refused is reported as saved |
| [T49](T049-swedish-message-when-a-rating-cannot-be-saved.md) | Swedish message when a rating cannot be saved |
| [T50](T050-adr-0013-b6-documentation-after-milestone-4.md) | ADR 0013 B6: documentation after milestone 4 |
| [T51](T051-adr-0014-f1-the-filter-model-and-the-filter-of.md) | ADR 0014 F1: the filter model and the filter of a tab (plain Rust) |
| [T52](T052-adr-0014-f2-multi-selection-model-shift-in-the.md) | ADR 0014 F2: multi-selection model, Shift in the grid key map (plain Rust) |
| [T53](T053-adr-0014-f3-one-rating-key-on-several-images.md) | ADR 0014 F3: one rating key on several images, and the batch failure text (plain Rust) |
| [T54](T054-adr-0014-f4-pw-viewcore-keeps-its-caches-when.md) | ADR 0014 F4: pw-viewcore keeps its caches when the file list changes |
| [T55](T055-adr-0014-f5a-browse-logic-of-a-tab-under-a.md) | ADR 0014 F5a: browse logic of a tab under a filter (plain Rust) |
| [T56](T056-adr-0014-f5b-draw-the-filter-and-the-marking-in.md) | ADR 0014 F5b: draw the filter and the marking in the grid, wire clicks and keys |
| [T57](T057-adr-0014-f6-the-loupe-steps-and-prefetches.md) | ADR 0014 F6: the loupe steps and prefetches within the filter |
| [T58](T058-adr-0014-f8-documentation-after-milestone-5.md) | ADR 0014 F8: documentation after milestone 5 |
| [T59](T059-adr-0014-amendment-1-2-2-a-rating-removes-an.md) | ADR 0014 amendment 1, §2.2: a rating removes an image that stops matching at once |
| [T60](T060-adr-0014-amendment-1-2-1-the-star-condition.md) | ADR 0014 amendment 1, §2.1: the star condition ≥, =, ≤ |
| [T61](T061-adr-0014-amendment-2-filter-on-several-labels.md) | ADR 0014 amendment 2: filter on several labels at once |
| [T62](T062-adr-0009-amendment-1-a-held-step-key-in-the.md) | ADR 0009 amendment 1: a held step key in the loupe waits for the shown image |
| [T63](T063-adr-0015-d1-new-crate-pw-tiff-with-the-tiff.md) | ADR 0015 D1: new crate `pw-tiff` with the TIFF decoder from the Tauri app |
| [T64](T064-adr-0015-d2-the-loupe-core-opens-tiff-files.md) | ADR 0015 D2: the loupe core opens TIFF files |
| [T65](T065-adr-0015-d3-thumbnails-of-tiff-files.md) | ADR 0015 D3: thumbnails of TIFF files |
| [T66](T066-adr-0015-d4-rawstride-lists-tiff-files-and.md) | ADR 0015 D4: RawStride lists TIFF files and names them in the status line |
| [T67](T067-adr-0015-d6-d7-documentation-after-milestone-6.md) | ADR 0015 D6–D7: documentation after milestone 6 |
| [T68](T068-adr-0016-c1-new-crate-pw-colour-for-colour.md) | ADR 0016 C1: new crate `pw-colour` for colour conversion |
| [T69](T069-adr-0016-c2-rawstride-reads-the-monitor-profile.md) | ADR 0016 C2: RawStride reads the monitor profile at start and names it in the window title |
| [T70](T070-adr-0016-c3-tiff-pw-tiff-reads-the-embedded-icc.md) | ADR 0016 C3 (TIFF): `pw-tiff` reads the embedded ICC profile and converts 16-bit data before the reduction |
| [T71](T071-adr-0016-c3-jpeg-pw-libjpeg-returns-the-icc.md) | ADR 0016 C3 (JPEG): `pw-libjpeg` returns the ICC profile, `pw-raw` the Exif colour space |
| [T72](T072-adr-0016-c4-the-loupe-and-the-thumbnails.md) | ADR 0016 C4: the loupe and the thumbnails convert to the monitor profile |
| [T73](T073-adr-0016-5-the-loupe-says-when-an-embedded.md) | ADR 0016 §5: the loupe says when an embedded colour profile cannot be used |
| [T74](T074-adr-0016-c6-documentation-after-milestone-7.md) | ADR 0016 C6: documentation after milestone 7 (colour management) |
| [T75](T075-adr-0009-s6-acceptance-measurement-of-rawstride.md) | ADR 0009 S6: acceptance measurement of RawStride and a results report |
| [T76](T076-adr-0007-i1-the-iptc-property-table-generated.md) | ADR 0007 I1: the IPTC property table, generated from the TechReference |
| [T77](T077-adr-0007-i2-dates-and-times-truncated-dates-no.md) | ADR 0007 I2: dates and times — truncated dates, no invented time zone |
| [T78](T078-adr-0007-i3-the-value-model-values-origins-lang.md) | ADR 0007 I3: the value model — values, origins, Lang Alt, changes |
| [T79](T079-adr-0007-i4-iim-text-rules-blank-values-byte.md) | ADR 0007 I4: IIM text rules — blank values, byte limits, prefixes, character encodings |
| [T80](T080-adr-0007-i5a-the-iim-block-datasets-decoding.md) | ADR 0007 I5a: the IIM block — datasets, decoding, values |
| [T81](T081-adr-0007-i5b-reconciliation-iim-xmp-by-checksum.md) | ADR 0007 I5b: reconciliation — IIM/XMP by checksum, Exif/XMP, Creator, `Cleared` |
| [T82](T082-adr-0007-i6-the-reader-exiftool-output-into.md) | ADR 0007 I6: the reader — ExifTool output into readings, sidecar rules |
| [T83](T083-adr-0007-i7-the-write-plan-xmp-iim-exif-overlap.md) | ADR 0007 I7: the write plan — XMP, IIM, Exif overlap fields, conflicts |
| [T84](T084-adr-0007-i8a-the-file-snapshot-and-the.md) | ADR 0007 I8a: the file snapshot and the verification of a written copy |
| [T85](T085-adr-0007-i8b-windows-file-operations-and-the.md) | ADR 0007 I8b: Windows file operations and the write journal |
| [T86](T086-adr-0007-i8c-the-safe-write-transaction.md) | ADR 0007 I8c: the safe write transaction |
| [T87](T087-adr-0007-i9a-ratings-and-labels-through-the.md) | ADR 0007 I9a: ratings and labels through the write plan and the safe write |
| [T88](T088-adr-0007-i9b-the-ingest-template-with-the-modes.md) | ADR 0007 I9b: the ingest template with the modes Keep, Replace, Append, Prefix and Clear |
| [T89](T089-adr-0007-i9c-the-view-core-closes-the-raw.md) | ADR 0007 I9c: the view core closes the RAW sessions of a file before it is written |
| [T90](T090-adr-0007-i9d-the-real-image-check-previews-with.md) | ADR 0007 I9d: the real image check — previews with `pw-raw`, the DNG opened with LibRaw |
| [T91](T091-adr-0007-i9e-rawstride-writes-ratings-and-the.md) | ADR 0007 I9e: RawStride writes ratings and the ingest template safely |
| [T92](T092-adr-0007-i9f-a-current-iim-checksum-in-tiff-and.md) | ADR 0007 I9f: a current IIM checksum in TIFF and DNG |
| [T93](T093-adr-0007-i9g-the-iim-checksum-stays-current.md) | ADR 0007 I9g: the IIM checksum stays current when no XMP is left |
| [T94](T094-adr-0007-i10a-the-exiftool-version-is-checked.md) | ADR 0007 I10a: the ExifTool version is checked when the metadata worker starts |
| [T95](T095-adr-0007-i10b-the-reader-looks-up-the-two.md) | ADR 0007 I10b: the reader looks up the two sidecar names instead of listing the folder |
| [T96](T096-adr-0007-i10c-validation-warnings-for-edited.md) | ADR 0007 I10c: validation warnings for edited metadata (§11) |
| [T97](T097-adr-0007-i10d-edits-of-single-properties.md) | ADR 0007 I10d: edits of single properties written safely, with the write notices |
| [T98](T098-adr-0007-i10e-the-metadata-worker-reads-all.md) | ADR 0007 I10e: the metadata worker reads all metadata, writes edits and takes new settings |
| [T99](T099-adr-0007-i10f-rawstride-s-settings-file-create.md) | ADR 0007 I10f: RawStride's settings file (create IIM, fallback encoding) |
| [T100](T100-adr-0007-i10g-the-import-dialog-chooses-the.md) | ADR 0007 I10g: the import dialog chooses the mode of each template field, and asks before a Clear |
| [T101](T101-adr-0007-i10h-rawstride-tells-the-user-at-start.md) | ADR 0007 I10h: RawStride tells the user at start when ExifTool is missing or too old |
| [T102](T102-adr-0007-i10i-the-texts-of-the-info-panel.md) | ADR 0007 I10i: the texts of the info panel (values, conflicts, notices) |
| [T103](T103-adr-0007-i10j-the-info-panel-in-rawstride.md) | ADR 0007 I10j: the info panel in RawStride |
| [T104](T104-adr-0007-i10k-the-editor-s-form-with-its-fields.md) | ADR 0007 I10k: the editor's form with its fields, conflict choices, edits and warnings |
| [T105](T105-adr-0007-i10l-the-editor-window-in-rawstride.md) | ADR 0007 I10l: the editor window in RawStride, saved through the worker |
| [T106](T106-adr-0007-i10m-the-settings-window-create-iim.md) | ADR 0007 I10m: the settings window (create IIM, fallback encoding) |
| [T107](T107-adr-0007-i10n-one-metadata-window-locked-to-its.md) | ADR 0007 I10n: one metadata window locked to its image (D16) |
| [T108](T108-adr-0007-i10o-keywords-and-creator-on-one-line.md) | ADR 0007 I10o: keywords and creator on one line, the reason of a refused write (owner's check of T107) |
| [T109](T109-adr-0017-u1-the-shell-menu-bar-command-bar.md) | ADR 0017 U1: the shell – menu bar, command bar, status bar, side columns, themes |
| [T110](T110-adr-0017-u2-the-inspector-info-exif-summary-and.md) | ADR 0017 U2: the inspector – Info (Exif summary) and Metadata, `I`, sections remembered |
| [T111](T111-adr-0017-u3-the-preview-as-a-full-screen-mode.md) | ADR 0017 U3: the preview as a full-screen mode, its right column and the filmstrip |
| [T112](T112-adr-0017-u12-first-part-previous-next-and-spara.md) | ADR 0017 U12, first part: previous/next and "spara och nästa" in the metadata window |
| [T113](T113-adr-0007-4-2-the-camera-s-rating-0-inside-a-raw.md) | ADR 0007 §4.2: the camera's rating 0 inside a RAW file counts as no rating |
| [T114](T114-names-yrkestitel-and-kontaktuppgifter-no-origin.md) | Names "Yrkestitel" and "Kontaktuppgifter", no origin line under read-only values |
| [T115](T115-latency-ps1-read-the-screen-with-dxgi-desktop.md) | `latency.ps1`: read the screen with DXGI Desktop Duplication, so the full-screen preview can be measured |
| [T116](T116-move-the-loupes-ui-texts-into-text-modules.md) | Move pw-loupe's remaining UI texts into text modules |
| [T117](T117-translate-the-loupes-ui-texts-to-english.md) | Translate pw-loupe's UI texts to English |
| [T118](T118-english-messages-in-the-lower-crates.md) | English messages in the lower crates |
| [T119](T119-same-folder-one-tab.md) | The same folder opens in one tab, however its path is written |
| [T121](T121-one-check-for-swedish-letters-and-test-names.md) | One check for Swedish letters; test names that say English |
| [T122](T122-robust-free-space-test.md) | A free-space test that does not fail by chance |
| [T123](T123-metadata-window-every-simple-field.md) | ADR 0017 U10, first part: every simple field of the metadata window, in sections |
| [T124](T124-rating-and-label-in-the-metadata-window.md) | ADR 0017 U10c: Rating and Label in the metadata window |
| [T125](T125-copy-and-paste-all-fields.md) | ADR 0017 U12b: Copy and paste all fields between images |
| [T126](T126-apply-to-all-marked.md) | ADR 0017 U12c: Apply to all marked |
| [T127](T127-level-c-real-file-tests.md) | ADR 0007 I12: real-file tests with the level-C samples |
| [T128](T128-licence-section-plus-choice-lists.md) | ADR 0017 U10d with ADR 0007 I11: the Licence (PLUS) section with fixed choice lists |
| [T129](T129-iim-value-over-the-limit-is-no-conflict.md) | ADR 0007 §5.1: an IIM value equal to the whole XMP text is no conflict |
| [T130](T130-hide-empty-structure-fields.md) | Empty structure fields are not shown as values |
| [T131](T131-metadata-window-centred-on-image-area.md) | The metadata window opens in the middle of the image area |
| [T132](T132-keep-the-sidecar-name.md) | A write keeps the sidecar's name as it is on disk |
| [T133](T133-milestone-8-documentation.md) | ADR 0007 I13: documentation after milestone 8 |
| [T134](T134-hierarchical-keywords-and-deprecated-iim-kept.md) | ADR 0007 §12: hierarchical keywords and deprecated IIM datasets kept after a write |
| [T135](T135-library-folders-favourites-recent.md) | ADR 0017 U4: the Library: folder tree, favourites and recent folders |
| [T136](T136-locations-as-lists-of-structures.md) | ADR 0017 U11a, first part: Location Created and Location Shown in the metadata window |
| [T137](T137-cargo-audit-in-the-check.md) | `cargo audit` in the check script |
| [T138](T138-sort-order.md) | ADR 0017 U14: sort order in the command bar and the contact sheet |
| [T139](T139-genre-and-plus-structures.md) | ADR 0017 U11a, second part: Genre and the PLUS structures in the metadata window |
| [T120](T120-exiftool-from-the-program-folder.md) | ExifTool from the program folder first |
| [T140](T140-tasks-area.md) | ADR 0017 U5: the Tasks area: import progress, stop, pending writes and errors |
| [T141](T141-recent-and-own-values.md) | ADR 0017 U12a: recent values and the user's own values per field in the metadata window |
| [T142](T142-histogram-and-exposure-statistics.md) | ADR 0017 U7, first part: the RAW histogram and exposure statistics |
| [T143](T143-persons-artwork-products-contributors.md) | ADR 0017 U11, last part: persons with details, artwork, products, contributors and the other structures |
| [T144](T144-inspector-histogram.md) | ADR 0017 U7, the inspector's Histogram: statistics of its own, and the 100 % view first |
| [T145](T145-histogram-kept-after-own-writes.md) | ADR 0017 U7, the inspector's Histogram kept after RawStride's own metadata writes |
| [T146](T146-clipping-map-of-raw-data.md) | ADR 0017 U7b: the clipping map of the RAW data |
| [T147](T147-clipping-map-in-the-view-core.md) | ADR 0017 U7b: the clipping map in the view core |
| [T148](T148-clipping-overlay-in-the-preview.md) | ADR 0017 U7b: the clipping keys, menu items and section |
| [T149](T149-clipping-marks-drawn-on-the-image.md) | ADR 0017 U7b: the clipping marks drawn on the image |
| [T150](T150-locked-view-in-the-view-core.md) | ADR 0017 U6: a view set from outside in the view core |
| [T151](T151-compare-model.md) | ADR 0017 U6: the compare model, its settings and texts |
| [T152](T152-second-view-core.md) | ADR 0017 U6: the second view core, and the image area drawn by one function |
| [T153](T153-compare-in-the-preview.md) | ADR 0017 U6: two images in the preview |
| [T154](T154-locked-zoom-in-compare.md) | ADR 0017 U6: locked zoom and position in the compare |
| [T155](T155-arrows-in-the-proportional-font.md) | The arrows drawn as boxes: Hack as the last font of normal text |
| [T156](T156-eject-a-usb-fixed-drive.md) | Eject a card reader that Windows sees as a fixed USB disk |
| [T157](T157-incremental-ingest-register.md) | Incremental ingest: the register on the card (pw-ingest) |
| [T162](T162-fat32-daylight-saving-shift.md) | A FAT32 card read one hour off after a change of the clocks (pw-ingest) |
| [T159](T159-raf-reader-in-pw-raw.md) | Fujifilm RAF in pw-raw: previews, size and Exif |
| [T158](T158-incremental-ingest-in-the-dialog.md) | Incremental ingest in the import dialog (pw-loupe) |
| [T160](T160-raf-listed-everywhere.md) | Fujifilm RAF listed: viewer, import and sidecar |
| [T164](T164-same-names-in-favourites-and-recent.md) | Folders with the same name told apart in Favourites and Recent (pw-loupe) |
| [T163](T163-open-every-imported-folder.md) | After an import, every folder that got images opens in its own tab (pw-loupe) |
| [T161](T161-import-dialog-finds-new-cards.md) | The import dialog finds a card inserted while it is open |
| [T165](T165-compare-after-a-step-that-did-not-happen.md) | The compare after a step that did not happen (pw-loupe) |
| [T166](T166-mark-a-card-already-imported.md) | Mark a card whose images are at the destination already (pw-loupe) |
| [T167](T167-focus-map-in-the-view-core.md) | ADR 0017 U9a, first part: the focus map in the view core (pw-viewcore) |
| [T168](T168-focus-marking-key-and-drawing.md) | ADR 0017 U9a, second part: the focus marking key, menu item and drawing (pw-loupe) |
| [T169](T169-move-an-image-with-its-companions.md) | ADR 0017 U9b, first part: moving an image with its companion files (pw-metadata) |
| [T170](T170-move-request-in-the-metadata-worker.md) | ADR 0017 U9b, second part: the move as a request to the metadata worker (pw-metadata) |
| [T171](T171-move-settings.md) | ADR 0017 U9b, third part: the two move settings (pw-loupe) |
| [T172](T172-move-rules-and-undo-list.md) | ADR 0017 U9b, fourth part: the move rules, the undo list, the tab's list and the texts (pw-loupe) |
| [T173](T173-move-events-in-the-metadata-cache.md) | ADR 0017 U9b, fifth part: the move requests and answers in the shell's metadata part (pw-loupe) |
| [T174](T174-move-keys-menu-and-undo.md) | ADR 0017 U9b, last part: the keys, the menu items, the moves and the undo in the shell (pw-loupe) |
| [T175](T175-other-products-named-by-the-clean-room-rule.md) | Other products named only as the clean-room rule allows (docs) |
| [T176](T176-focus-map-time-on-real-files.md) | ADR 0017 U9a: the focus map's time, and whether it slows stepping and Z (pw-viewcore tests) |
| [T177](T177-release-before-a-move-without-the-write-stamp.md) | ADR 0017 U9b: the release before a move notes no write stamp (pw-metadata, pw-imagecheck, pw-loupe) |
| [T178](T178-move-waits-for-the-write-answer.md) | ADR 0017 U9b: a move waits for its rating write's answer, and an image is not moved twice (pw-loupe) |
| [T179](T179-add-and-remove-list-entries-in-an-edit.md) | ADR 0017 U12d: an edit that adds and removes entries of a list (pw-metadata) |
| [T180](T180-apply-to-marked-adds-and-removes-list-entries.md) | ADR 0017 U12d: "Apply to {n} Marked" adds and removes list entries (pw-loupe) |
| [T181](T181-nothing-saved-text-on-a-field-error.md) | The metadata window's status line says when nothing was saved because of a field error (pw-loupe) |
| [T182](T182-x-trans-statistics-gaps.md) | RAW statistics on X-Trans: channel shares, renders and a file cut short (pw-libraw tests) |
| [T183](T183-tabs-on-rejected-and-picked-and-undo-while-moving.md) | ADR 0017 U9b: a tab open on `_rejected` or `_picked` follows a move and an undo; Ctrl+Z while a move runs says so (pw-loupe) |
| [T184](T184-release-for-move-a-required-method.md) | `ImageCheck::release_for_move` a required method (pw-metadata, pw-imagecheck) |
| [T185](T185-delete-group-to-recycle-bin.md) | ADR 0018 B1: an image's files to the Recycle Bin, with the drive and the files checked first (pw-metadata) |
| [T186](T186-delete-requests-in-the-metadata-worker.md) | ADR 0018 B2: preparing and deleting an image as requests to the metadata worker (pw-metadata) |
| [T187](T187-delete-rules-and-texts.md) | ADR 0018 B3, first part: the delete's plan, batch and texts in the shell (pw-loupe) |
| [T188](T188-delete-requests-and-answers-in-the-metadata-cache.md) | ADR 0018 B3, second part: the delete requests and answers in the shell's metadata part (pw-loupe) |
| [T189](T189-delete-key-menu-window-and-wiring.md) | ADR 0018 B4: the Delete key, the menu item, the confirmation window and the deletes in the shell (pw-loupe) |
| [T190](T190-delete-rejected-images.md) | ADR 0018 B5: "Delete Rejected Images" in the active tab's folder (pw-loupe) |
| [T191](T191-remove-the-unused-cleared-path.md) | ADR 0007 Q2 (revision 19): the unused `Cleared` path removed (pw-metadata, pw-loupe) |
| [T192](T192-exif-imageeditor-and-contributor.md) | ADR 0007 §6.6: Exif ImageEditor ↔ the Contributor whose role is content editor (pw-metadata) |
| [T193](T193-lists-with-qualifiers-not-written.md) | ADR 0007 §8: a list whose items have qualifiers is shown with a notice and never written (pw-metadata, pw-loupe) |
| [T194](T194-batch-line-for-a-qualified-list.md) | ADR 0007 §8: the batch names a list with qualifiers that was not written in another image (pw-loupe) |
| [T195](T195-scene-subject-and-genre-codes-checked.md) | ADR 0007 §11: Scene Code, Subject Code and Genre checked against IPTC NewsCodes, warnings only (pw-metadata, pw-loupe) |
| [T196](T196-camera-gps-fills-location-created.md) | ADR 0007 §6.7: camera GPS fills the coordinates of Location Created, never written (pw-metadata) |
| [T197](T197-region-render-on-raf.md) | ADR 0027 W0: the region render on RAF, an X-Trans region processed in a wider box (pw-libraw, C++ shim) |
| [T198](T198-batch-lines-for-every-notice.md) | ADR 0017 U12d-Q10: the batch names every write notice of the other images, the match over the notices without a `_` arm (pw-loupe) |
| [T199](T199-checksum-notice-names-both-reasons.md) | ADR 0007 §8: the notice that no new IIM checksum was written gives a reason that holds for an unresolved conflict and a held list with qualifiers (pw-loupe) |
| [T200](T200-external-program-list.md) | ADR 0019 E1: the list of external programs in `settings.txt` and its section "External Programs" in the Settings window (pw-loupe) |
| [T201](T201-open-in-program-plan-wait-and-texts.md) | ADR 0019 E2, first part: the command line's length, the plan (start, ask, too long), the wait for the images' writes, the start of the program and the texts of "Open in {name}" (pw-loupe) |
| [T202](T202-open-in-program-menu-key-and-wiring.md) | ADR 0019 E2, second part: Image ▸ "Open in {name}" per program or "Open in Another Program…", Ctrl+E, the question above 100 images, the wait for the images' writes and the start in the shell (pw-loupe) |
| [T203](T203-show-in-explorer.md) | ADR 0019 E3: Image ▸ "Show in File Explorer" for the current image, and the owner's hand check of E2 and E3 (pw-loupe) |
| [T204](T204-written-file-gets-the-write-time.md) | ADR 0007 §9.4 (Q14): a file the safe write writes, sidecar or image, keeps the time of the write as its modification time (pw-metadata) |
| [T206](T206-import-recognises-by-creation-time.md) | ADR 0005 choice 2: the import gives a copy the card's time as its creation time and recognises an earlier DNG/JPEG/TIFF by its modification or creation time (pw-ingest) |
| [T205](T205-rating-percentages-and-flat-hierarchical-keywords.md) | ADR 0007 §6.3 and §8 (Q16, Q15): existing Exif Rating/RatingPercent and `xmp:RatingPercent` follow a rating change and are removed on a reject; a flat `lr:hierarchicalSubject` follows the keywords (pw-metadata) |
| [T207](T207-retire-the-tauri-app.md) | Retire the Tauri app: remove `src-tauri` and `ui/` from the workspace (the workspace, pw-loupe, pw-viewcore) |
| [T208](T208-remove-the-tauri-app-scripts.md) | Remove the scripts in `tools/` that build or run the Tauri app (tools) |
| [T209](T209-texts-that-name-the-tauri-app.md) | Comments and documents that still name the Tauri app as if it existed (pw-loupe, pw-metadata, pw-tiff, pw-libraw, docs) |
| [T210](T210-remove-pw-rawview.md) | Remove `pw-rawview`, the Tauri app's RAW job engine (the workspace) |
| [T211](T211-remove-the-in-place-write-calls.md) | Remove the in-place write calls `ExifTool::write_rating` and `write_iptc` (pw-metadata) |
| [T212](T212-accept-the-hiddendata-write-warning.md) | Accept the write warning "Error reading HiddenData" by name (DxO exports of Sony RAWs) |
| [T213](T213-ignore-local-tool-folders.md) | Local tool folders ignored by `.gitignore` (public-release plan R1) |
| [T214](T214-repository-address-and-the-name-in-vcpkg-json.md) | The repository's address in `Cargo.toml` and RawStride in `vcpkg.json` (public-release plan R2) |
| [T215](T215-personal-data-check-in-check-ps1.md) | A personal-data step in `check.ps1` (public-release plan R11) |
| [T216](T216-remove-the-m2-scripts.md) | The one-off `tools/m2-*.cmd` scripts removed (public-release plan R5) |
| [T217](T217-made-up-name-in-the-metadata-test-data.md) | A made-up name in `pw-metadata`'s test data (public-release plan R6) |
| [T218](T218-rename-the-binary-to-rawstride.md) | The program file renamed from `pw-loupe.exe` to `rawstride.exe` (public-release plan R10) |
| [T219](T219-private-values-out-of-test-code.md) | Private values out of the test code (public-release plan R7) |
| [T220](T220-ci-workflow.md) | A CI workflow on GitHub Actions, `.github/workflows/ci.yml` (public-release plan C1) |
| [T221](T221-image-context-menu.md) | ADR 0019 E4: a right-click menu on images in the contact sheet and the preview |
| [T222](T222-ci-on-every-push.md) | CI on every push and the vcpkg cache saved only when it grew, `.github/workflows/ci.yml` (public-release plan P3) |
| [T223](T223-recycle-test-on-any-drive.md) | A Recycle Bin test that does not depend on the working folder's drive (CI's first push run) |
| [T224](T224-prototype-lock-files-out.md) | The Tauri prototypes' lock files out of the repository (five Dependabot alerts on `glib`) |
| [T225](T225-about-window.md) | ADR 0031 RL1: the "About RawStride" window in a Help menu (version, commit, the licence notice) |
| [T226](T226-exe-version-and-icon.md) | ADR 0031 RL2: a version resource and an icon in rawstride.exe, and the window's icon |
| [T227](T227-third-party-notices.md) | ADR 0031 RL3: THIRD-PARTY-NOTICES.txt, generated by tools/third-party-notices.ps1 with cargo-about |
| [T228](T228-portable-zip.md) | ADR 0031 RL4: the portable zip, made by tools/package-dist.ps1, and docs/distribution.md rewritten |
| [T229](T229-release-workflow.md) | ADR 0031 RL6: CHANGELOG.md, tools/release-build.ps1 and the release workflow on v* tags |
| [T230](T230-read-xmp-orientation.md) | ADR 0024 O1a: the batch read also reads `XMP-tiff:Orientation` (pw-metadata) |
| [T231](T231-orientation-per-file.md) | ADR 0024 O1b: the view core and the thumbnails take an orientation per file |
| [T232](T232-shell-uses-xmp-orientation.md) | ADR 0024 O1c: the shell gives the read orientations to the view and the thumbnails |
| [T233](T233-write-orientation.md) | ADR 0024 O2: writing the orientation through the safe write (pw-metadata) |
| [T234](T234-level-c-tests-follow-the-samples.md) | The level-C tests follow the samples as they are now, and the samples are read-only |
| [T235](T235-turn-keeps-the-zoomed-point.md) | ADR 0024 O3a: a turn keeps the same image point in the centre (pw-viewcore) |
| [T236](T236-orientation-store.md) | ADR 0024 O3b: the shell's store of turns and its write queue (pw-loupe, logic only) |
| [T237](T237-rotate-keys-and-menu.md) | ADR 0024 O3c: Rotate Left and Rotate Right in the shell (keys, menu, writes, rollback) |
| [T238](T238-accept-the-hiddendataoffset-fix-warning.md) | Accept the write warning "Fixed incorrect HiddenDataOffset" by name (Sony ILCE-1 JPEGs) |
| [T239](T239-writing-rotations-line.md) | A separate Tasks line "Writing rotations: {n}" (pw-loupe) |
| [T240](T240-relist-a-tab-and-place-new-files.md) | ADR 0026 F1a: list a tab again, place new files in the sort, keep the contact sheet still (pw-loupe, logic) |
| [T241](T241-reload-folder-command-and-texts.md) | ADR 0026 F1b: "Reload Folder" command, key and texts; reads forgotten on a reload (pw-loupe) |
| [T242](T242-reload-folder-in-the-shell.md) | ADR 0026 F1c: "Reload Folder" (F5) in the shell; tabs listed again after a move or an undo with the placement (pw-loupe) |
| [T243](T243-label-after-rating-in-the-menus.md) | The Label submenu right after the Rating submenu, in the Image menu and the right-click menu (pw-loupe) |
| [T244](T244-metadata-window-steps-between-the-marked.md) | ADR 0017 U15a: the metadata window steps only between the marked images (pw-loupe) |
| [T245](T245-buttons-on-a-thumbnail.md) | ADR 0017 U15b: four buttons on a thumbnail in the contact sheet (pw-loupe) |
| [T246](T246-larger-buttons-on-a-thumbnail.md) | ADR 0017 U15: the buttons on a thumbnail are 28 points (pw-loupe) |
| [T247](T247-folder-watcher.md) | ADR 0026 F2a: the folder watcher, one thread with `ReadDirectoryChangesW` (pw-loupe) |
| [T248](T248-folder-watcher-in-the-shell.md) | ADR 0026 F2b: the folder watcher follows the tabs and ends before an eject (pw-loupe) |
| [T249](T249-folder-follow-building-blocks.md) | ADR 0026 F3a: a listing that fails on an entry error, the watch's start, the status texts (pw-loupe) |
| [T250](T250-reading-only-new-files.md) | ADR 0026 F3b: the ratings of only the new files, files waiting for their rating, Reload Folder reads the embedded turns again (pw-loupe) |
| [T251](T251-tabs-follow-the-disk.md) | ADR 0026 F3c: the tabs follow their folders on disk (pw-loupe) |
| [T252](T252-reload-folder-starts-the-watch-anew.md) | ADR 0026 F3d: Reload Folder starts the folder's watch anew (pw-loupe) |
| [T253](T253-thumbnail-worker-forgets-a-file.md) | ADR 0026 F3e: the thumbnail worker forgets one file's thumbnails (pw-thumbcache) |
| [T254](T254-thumbnails-of-written-files-made-anew.md) | ADR 0026 F3e: the thumbnail of a file still being written is made anew (pw-loupe) |
| [T255](T255-own-writes-keep-the-thumbnail.md) | ADR 0026 F3f: RawStride's own write of an added file does not make its thumbnail anew (pw-loupe) |
| [T256](T256-generation-change-keeps-the-cache.md) | ADR 0026 F4a: a generation change that keeps the thumbnail cache (pw-thumbcache) |
| [T257](T257-thumbnails-carried-when-files-change.md) | ADR 0026 F4a: the contact sheet keeps its thumbnails when the active tab's files change (pw-loupe) |
| [T258](T258-template-per-shot-and-placed-events.md) | ADR 0026 F4: the import writes the template per shot and says which images it has put in place (pw-loupe import worker) |
| [T259](T259-import-tabs-logic.md) | ADR 0026 F4: what the import's tabs need to know (pw-loupe logic) |
| [T260](T260-tabs-fill-while-importing.md) | ADR 0026 F4: the destination tabs open on the first image and fill while importing (pw-loupe shell) |
| [T262](T262-newer-folder-tab-active-when-it-opens.md) | ADR 0026 F4: a later destination folder's tab becomes active when it opens, if the user has not moved (pw-loupe) |
| [T261](T261-metadata-write-timing.md) | The safe write's time per step, measured in a release build (pw-imagecheck example) |
| [T263](T263-final-read-image-data-hash-only.md) | ADR 0007 §9.6 Q17: the final read after the replace asks for `ImageDataHash` alone (pw-metadata) |
| [T264](T264-dng-image-check-timing.md) | ADR 0007 §9.6 Q19: the DNG image check timed step by step, and which check refuses a damaged copy (pw-imagecheck example) |
| [T265](T265-digest-pass-and-tiff-restart-recheck.md) | ADR 0007 §9.6 Q19: do the reasons for the digest pass and the TIFF restart still hold? (pw-metadata example) |
| [T266](T266-metadata-worker-several-exiftool-processes.md) | ADR 0007 §9.6 Q18: a pool of ExifTool write processes, used by the metadata worker (pw-metadata) |
| [T269](T269-digest-pass-and-tiff-restart-with-exiftool-13-64.md) | ADR 0007 §9.6 Q19: the digest pass and the TIFF restart with ExifTool 13.64 (measurement) |
| [T267](T267-batch-write-timing-by-process-count.md) | ADR 0007 §9.6 Q18: a batch write timed with 1, 2 and 4 ExifTool processes (pw-imagecheck example) |
| [T268](T268-app-and-import-use-several-exiftool-processes.md) | ADR 0007 §9.6 Q18: the app's writes and the import's template use the owner's number of ExifTool processes (pw-loupe) |
| [T270](T270-ship-and-pin-exiftool-13-64.md) | ADR 0007 §9.7 Q20: ship and pin ExifTool 13.64 (CI, packaging, notices, documents) |
| [T271](T271-exiftool-13-64-the-lowest-version.md) | ADR 0007 §9.7 Q20: ExifTool 13.64 is the lowest version the app writes with (pw-metadata, pw-loupe) |
| [T272](T272-drop-digest-pass-and-tiff-restart.md) | ADR 0007 §9.7 Q21 and Q22: the digest pass and the TIFF restart dropped, the copy's checksum checked (pw-metadata) |
| [T273](T273-dng-damage-kinds-measured.md) | ADR 0007 §9.7 Q23: which checks refuse other kinds of DNG damage? (pw-imagecheck example) |
| [T274](T274-d8-allowance-dropped.md) | ADR 0007 §9.7 point 5: D8's allowance dropped, one more validation warning always refused (pw-metadata) |
| [T275](T275-dng-image-check-only-without-hash.md) | ADR 0007 §9.7 point 4 (Q23): LibRaw checks a DNG copy only when the original has no image data hash (pw-metadata, pw-imagecheck) |
| [T276](T276-import-preview-list-kept-while-editing.md) | The import dialog's preview list stays while the form is edited: no new preview for the IPTC template or Eject, the last list kept dimmed until the next (pw-loupe) |
| [T277](T277-metadata-window-layout-model.md) | The metadata window's layout: which sections and items, in which order (model) (pw-loupe) |
| [T278](T278-metadata-window-layout-shell.md) | The metadata window drawn by the layout, and the Settings window's pages (pw-loupe) |
| [T279](T279-key-map-model.md) | The key map: actions, default keys, lookup per view and `keys.txt` (model) (pw-loupe) |
| [T280](T280-shell-asks-key-map.md) | The shell asks the key map, and the menus and texts show its keys (pw-loupe) |
| [T282](T282-code-of-conduct-and-pr-template.md) | A code of conduct and a pull request template (docs, `.github/`) |
| [T281](T281-keyboard-shortcuts-page.md) | The Settings page Keyboard Shortcuts and the companion suffixes' field (pw-loupe) |
| [T283](T283-larger-settings-window.md) | A larger Settings window, in the middle of the program's window (pw-loupe) |
| [T284](T284-template-file-model.md) | The template file's model: checked fields, the + box, Location Created's sub-fields (pw-metadata) |
| [T285](T285-template-file-read-write.md) | Reading and saving a template file with ExifTool (pw-metadata) |
| [T286](T286-keyboard-shortcuts-table.md) | The page Keyboard Shortcuts as a table of three columns, the Action column's width saved (pw-loupe) |
| [T287](T287-variables-model.md) | The variables of a metadata text: reading and filling them (pw-metadata) |
| [T288](T288-variables-when-written.md) | Variables filled when an image is written; applying a template file (pw-metadata) |
| [T289](T289-variables-in-metadata-window.md) | The metadata window checks the variables before Save (pw-loupe) |
| [T290](T290-batch-failures-in-error-colour.md) | The failed images of "Apply to {n} Marked" shown in the error colour (pw-loupe) |
| [T291](T291-template-form-model.md) | The template window's form in plain Rust (pw-loupe) |
| [T292](T292-template-file-thread.md) | Reading and saving template files on a thread of their own (pw-loupe, pw-metadata re-export) |
| [T293](T293-template-window.md) | The template window (pw-loupe) |
| [T294](T294-import-applies-template-file.md) | The import writes a template file instead of its six fields (pw-loupe) |
| [T296](T296-remove-ingest-template-modes.md) | The ingest template's modes removed from pw-metadata (pw-metadata) |
| [T295](T295-import-template-row.md) | The import dialog's Metadata Template row (pw-loupe) |
| [T297](T297-choose-opens-template-window.md) | Choose… in the import dialog also opens the template window (pw-loupe) |
| [T298](T298-template-for-this-import-only.md) | Template changes for one import only (pw-loupe) |
| [T299](T299-worker-applies-template-file.md) | The metadata worker applies a template file (pw-metadata) |
| [T300](T300-window-form-and-template-file.md) | The metadata window's form to and from a template file (pw-loupe) |
| [T302](T302-template-batch.md) | A batch that applies a template file to many images (pw-loupe) |
| [T301](T301-window-load-and-save-template.md) | Load Template… and Save as Template… in the metadata window (pw-loupe) |
| [T303](T303-apply-template-submenu.md) | The right-click menu's Apply Template submenu (pw-loupe) |
| [T304](T304-metadata-window-two-columns.md) | The metadata window in two columns (pw-loupe) |
| [T305](T305-msi-package.md) | ADR 0031 RL9: the MSI, made by `tools/package-msi.ps1` (tools) |
| [T306](T306-msi-in-release.md) | ADR 0031 RL9: the MSI in the release build and workflow (tools, CI, docs) |
| [T307](T307-pw-resample-lanczos.md) | ADR 0027 W1: the crate pw-resample, a Lanczos-3 reduction in linear light (pw-resample) |
| [T308](T308-conversion-after-reduction.md) | ADR 0027 W1: the conversion to the monitor profile moved after the reduction (pw-viewcore) |
| [T311](T311-pw-resample-threads.md) | ADR 0027 W1: pw-resample's output rows split over threads (pw-resample) |
| [T309](T309-lanczos-in-the-view.md) | ADR 0027 W1: the Lanczos filter in the view, the half-size view reduced, the gestures (pw-viewcore, pw-render) |
| [T310](T310-regular-releases.md) | ADR 0031 RL10: 0.x versions as regular releases in the release workflow (CI, docs) |
| [T312](T312-fine-view-timing.md) | ADR 0027 W2: the timing of a fine view on real files (pw-viewcore tests) |
| [T313](T313-fine-view-in-the-core.md) | ADR 0027 W2: fine details in the view core (pw-viewcore, pw-render) |
| [T314](T314-fine-details-key-and-mark.md) | ADR 0027 W2: the key, the menu item and the mark of fine details (pw-loupe) |
| [T315](T315-sharpening-function.md) | ADR 0027 W3: the sharpening function and its timing (pw-viewcore) |
| [T319](T319-sharpening-speed.md) | ADR 0027 W3: the sharpening's two blur passes made faster (pw-viewcore) |
| [T316](T316-sharpening-in-the-core.md) | ADR 0027 W3: sharpening in the view core (pw-viewcore) |
| [T317](T317-sharpening-settings-page.md) | ADR 0027 W3: the Settings page Preview and the sharpening values (pw-loupe) |
| [T318](T318-sharpening-key-mark-reset.md) | ADR 0027 W3: the key, the menu item and the mark of sharpening, and the reset (pw-loupe) |
| [T320](T320-sharpening-defaults.md) | ADR 0027 W3: sharpening's defaults 80 %, 0.8 px and 2 (pw-viewcore, pw-loupe) |
| [T321](T321-sharpening-at-every-zoom.md) | ADR 0027 W3: sharpening at 100 % and above (pw-viewcore, pw-loupe) |
| [T322](T322-only-the-scaled-view-between-50-and-100.md) | ADR 0027: only the exact scaled view between 50 % and 100 % (pw-viewcore) |
| [T323](T323-sharpening-button.md) | ADR 0027 W3: the button "USM" in the preview's title line (pw-loupe) |
| [T324](T324-prefetch-at-the-shown-scale.md) | ADR 0027: the neighbours prefetched at the shown scale between 50 % and 100 % (pw-viewcore) |
| [T325](T325-pan-view-between-50-and-100.md) | ADR 0027: a pan view between 50 % and 100 % (pw-viewcore) |
| [T326](T326-pan-view-only-after-a-drag.md) | ADR 0027: the pan view only after a drag (pw-viewcore) |
| [T327](T327-libraw-render-that-can-be-stopped.md) | ADR 0027 W5-Q1: a LibRaw render that can be stopped, and its timing (pw-libraw) |
| [T328](T328-view-core-stops-unwanted-renders.md) | ADR 0027 W5-Q1: the view core stops a render that is no longer wanted (pw-viewcore) |
| [T329](T329-pan-view-after-standing-still.md) | ADR 0027: the pan view also once the view has stood still (pw-viewcore) |
| [T330](T330-filter-model-in-plain-rust.md) | ADR 0022 S1: the filter model in plain Rust (pw-loupe; done by Codex) |
| [T331](T331-libraw-exposure-per-render.md) | ADR 0027 W5: the exposure per LibRaw render and the camera's brightness (pw-libraw) |
| [T332](T332-exposure-and-shadows-in-the-render.md) | ADR 0027 W5: the exposure and the shadows in the view core's render (pw-viewcore) |
| [T333](T333-exposure-and-shadows-in-the-state.md) | ADR 0027 W5: the exposure and the shadows in the view core's state (pw-viewcore) |
| [T334](T334-shadows-amount-settings-page.md) | ADR 0027 W5: the shadows' amount on the Settings page Preview (pw-loupe; done by Codex) |
| [T335](T335-exposure-keys-menu-marks.md) | ADR 0027 W5: the keys, the menu and the marks of the exposure and the shadows (pw-loupe; done by Codex) |
| [T336](T336-filter-values-batch-read.md) | ADR 0022 S2a: the filter's IPTC values, read for many images at once (pw-metadata; done by Codex) |
| [T337](T337-filter-values-in-the-tabs.md) | ADR 0022 S2b: the filter's values kept per tab and read when needed (pw-loupe) |
| [T338](T338-camera-brightness-sign.md) | ADR 0027 W5: the camera's brightness with its sign turned (pw-viewcore, pw-loupe; done by Codex) |
| [T339](T339-exposure-buttons.md) | ADR 0027 W5: the buttons −, A and + for the exposure (pw-loupe) |
| [T340](T340-auto-exposure-at-start.md) | ADR 0027 W5: the setting Auto exposure at start (pw-loupe) |
| [T341](T341-search-in-the-refilter.md) | ADR 0022 S3a: the search in the refilter, the reads and the status line (pw-loupe; done by Codex) |
| [T342](T342-search-box-and-ctrl-f.md) | ADR 0022 S3b: the search box and Ctrl+F (pw-loupe; done by Codex) |
| [T343](T343-filter-window-model.md) | ADR 0022 S4a: the "Filter…" window's model, parsing and texts (pw-loupe; done by Codex) |
| [T344](T344-filter-window-in-the-shell.md) | ADR 0022 S4b: the "Filter…" window, its button, menu item and key (pw-loupe; done by Codex) |
| [T345](T345-value-lists-read-the-folder.md) | ADR 0022 S4c: the value lists read the whole folder (pw-loupe; done by Codex) |
| [T346](T346-channel-view-in-the-core.md) | ADR 0027 W4: the channel view's function, its timing and the channel in the view core (pw-viewcore) |
| [T347](T347-channel-view-keys-menu-mark.md) | ADR 0027 W4: the keys, the menu and the mark of the channel view (pw-loupe) |
| [T348](T348-libraw-white-balance-per-render.md) | ADR 0027 W6: the white balance per LibRaw render, the means under a RAW area and the file's presets (pw-libraw) |
| [T354](T354-faster-channel-means.md) | ADR 0027 W6: the RAW channel means made faster (pw-libraw) |
| [T349](T349-white-balance-in-the-render-path.md) | ADR 0027 W6: the white balance in the view core's render path (pw-viewcore) |
| [T350](T350-white-balance-in-the-state.md) | ADR 0027 W6: the white balance's mode in the view core's state (pw-viewcore) |
| [T351](T351-white-balance-keys-menu-marks.md) | ADR 0027 W6: the key, the menu and the mark of the white balance (pw-loupe) |
| [T352](T352-click-on-gray-in-the-state.md) | ADR 0027 W6: the click on gray in the view core's state (pw-viewcore) |
| [T353](T353-pick-gray-keys-and-mode.md) | ADR 0027 W6: Pick Gray, the key, the menu item, the pick mode and its click (pw-loupe) |
| [T355](T355-libraw-levels-for-the-marks.md) | ADR 0027 W7: the clipping and deep-shadow levels in the shim and `pw-libraw` |
| [T356](T356-levels-and-focus-threshold-in-the-view-core.md) | ADR 0027 W7: the levels and the focus threshold in the view core |
| [T357](T357-levels-settings-and-texts.md) | ADR 0027 W7: the levels and the focus threshold as settings, and the histogram's texts |
| [T358](T358-mark-colours.md) | ADR 0027 W7: the colours of the clipping marks and the focus marking |
| [T359](T359-ev-histogram.md) | ADR 0027 W7: the histogram's EV scale |
| [T360](T360-settings-window-layout.md) | ADR 0017 U16: the Settings window in cards, two columns and a page menu |
| [T362](T362-inter-font.md) | ADR 0017 U16: the font Inter for normal text |
| [T361](T361-library-bands-and-rows.md) | ADR 0017 U17: the library's section bands and tree rows |
| [T363](T363-favorites-recent-menu-right-bands.md) | ADR 0017 U17-Q8–U17-Q10: Favorites, Recent's menu and the bands on the right |
| [T364](T364-metadata-window-bands.md) | ADR 0017 U17-Q10: the metadata window's section bands |
| [T365](T365-sony-focus-point-read.md) | ADR 0027 W9a: the Sony focus point read on the metadata worker |
| [T366](T366-whole-image-uv-in-frame.md) | ADR 0027 W9a: the whole image's texture coordinates in the view core's frame |
| [T367](T367-focus-point-key-menu-setting-colour.md) | ADR 0027 W9a: the focus point's key, menu item, setting and colour |
| [T368](T368-focus-point-drawing.md) | ADR 0027 W9a: the focus point drawn |
| [T369](T369-all-camera-data-read.md) | ADR 0023 A1: every tag of one file read on the metadata worker |
| [T370](T370-camera-data-cache-and-texts.md) | ADR 0023 A2a: the All Camera Data reads, their cache and texts |
| [T371](T371-all-camera-data-section.md) | ADR 0023 A2b: the All Camera Data section in the inspector and the preview |
| [T372](T372-info-exposure-compensation-image-size.md) | ADR 0023 A3: Exposure Compensation and Image Size in Info |
| [T373](T373-pw-raw-body-serial-number.md) | ADR 0020 C1a: `pw-raw` reads the body serial number |
| [T374](T374-serial-number-info-and-filter.md) | ADR 0020 C1b: Serial Number in Info and in the filter's Camera |
| [T375](T375-pw-metadata-xmp-capture-time.md) | ADR 0020 C2a: `pw-metadata` reads the XMP capture time |
| [T376](T376-shell-sort-and-filter-xmp-capture-time.md) | ADR 0020 C2b: the sort and the filter take the XMP capture time |
| [T377](T377-info-corrected-capture-time.md) | ADR 0020 C2c: Info shows the corrected capture time |
| [T379](T379-pw-raw-ifd0-capture-time.md) | ADR 0020 C3a: `pw-raw` reads the capture time in IFD0 |
| [T380](T380-pw-metadata-capture-time-groundwork.md) | ADR 0020 C3b: IFD0's capture time, shifting a time, the Xiaomi JPEG warning |
| [T381](T381-pw-metadata-writes-the-capture-time.md) | ADR 0020 C3c: `pw-metadata` writes the corrected capture time |
| [T382](T382-worker-writes-the-capture-time.md) | ADR 0020 C3d: the metadata worker writes the capture time |
| [T383](T383-check-records-the-tested-state.md) | `check.ps1` records which code the tests ran on |
| [T384](T384-capture-shift-logic.md) | ADR 0020 C4a: the capture-time shift's plain logic in the shell |
| [T385](T385-capture-shift-texts.md) | ADR 0020 C4b: the capture-time shift's texts and glossary |
| [T386](T386-capture-shift-batch.md) | ADR 0020 C5: the capture-time batch in the metadata cache |
| [T387](T387-capture-shift-kept-times.md) | ADR 0020 C5: the shell's kept times after a capture-time write |
| [T388](T388-capture-shift-window.md) | ADR 0020 C5: the Adjust Capture Time window and its menu item |
| [T389](T389-capture-shift-summary.md) | ADR 0020 C5: the capture-time batch's status line, summary and Try Again |
| [T390](T390-capture-answers-other-tab.md) | ADR 0020 C5: the capture-time answers for images of another tab |
| [T391](T391-info-after-capture-write.md) | ADR 0020 C5: Info reads the file again after a capture-time write |
| [T392](T392-capture-batch-queue.md) | ADR 0020 C5: the capture-time batch leaves room in the worker's queue |
| [T378](T378-style-lab-debug-window.md) | ADR 0017 U18: the Style Lab, a window in the debug build only |
| [T395](T395-u19-palette-borders-spacing-bands.md) | ADR 0017 U19 (a): the palette, soft borders, corners, spacing and the bands' weight |
| [T396](T396-u19-contact-sheet-cells.md) | ADR 0017 U19 (b): the contact sheet's cells, their frames and the cell under the pointer |
| [T399](T399-u19-menu-frame-under-pointer.md) | ADR 0017 U19: the frame of a menu's check boxes under the pointer |
| [T400](T400-u19-labels-centred-in-rows.md) | ADR 0017 U19: labels centred beside a field or a button |
| [T397](T397-u19-inspector-label-value-rows.md) | ADR 0017 U19 (c): the inspector's label and value on one row |
| [T398](T398-u19-library-icons.md) | ADR 0017 U19 (d): icons for folders and drives in the library |
| [T393](T393-examples-leftovers.md) | Three leftovers in the measuring examples |
| [T401](T401-map-of-pw-loupe.md) | A map of `pw-loupe` (an analysis) |
| [T402](T402-map-of-windows-code.md) | A map of the Windows-specific code (an analysis) |
| [T394](T394-tiff-drag-stutter-analysis.md) | Why TIFF files stutter when dragged between 50 % and 100 % (an analysis) |
| [T403](T403-pan-view-of-the-whole-image.md) | A pan view of the whole image when it fits in twice the visible region |
| [T404](T404-survey-of-exiftool-calls.md) | A survey of every ExifTool call (an analysis) |
| [T405](T405-rawler-licence-and-dependencies.md) | rawler: its licence, its dependencies and what it offers (an analysis) |
| [T406](T406-raw-engine-bench-tool.md) | A tool that measures rawler against LibRaw |
| [T407](T407-raw-engine-measurement.md) | The measurement of rawler against LibRaw on the owner's files (an analysis) |
| [T408](T408-raw-engine-bench-list-file.md) | `run.ps1` takes its files from a list file, so a path may hold a comma |
| [T409](T409-editor-profile-patterns.md) | Editor profiles: the name pattern and the profile as data |
| [T410](T410-editor-profile-in-settings.md) | Editor profiles: kept on the program's line in `settings.txt` |
| [T411](T411-profile-field-texts.md) | Editor profiles: the Settings fields' texts, checks and Save rule |
| [T412](T412-profile-section-in-settings.md) | Editor profiles: the profile section in the Settings window |
| [T413](T413-editor-file-matching.md) | Editor profiles: the folder's names, the matching and the age rule |
| [T414](T414-watcher-counts-edit-files.md) | Editor profiles: the folder watcher counts the edit files |
| [T415](T415-edit-marks-on-thumbnails.md) | Editor profiles: the edit marks on the thumbnails |
| [T416](T416-inspector-edits-section.md) | Editor profiles: the inspector's section Edits |
| [T417](T417-export-link-rules.md) | Editor profiles: the export's confirmation and which exports are hidden |
| [T418](T418-read-preserved-file-name.md) | Editor profiles: reading the export's `xmpMM:PreservedFileName` |
| [T419](T419-show-export-commands.md) | Editor profiles: the commands Show Exports as Own Images and Show Export (Shift+R) |
| [T420](T420-exports-under-their-original.md) | Editor profiles: exports under their original, and the marks confirmed |
| [T421](T421-show-export-in-the-preview.md) | Editor profiles: Show Export in the preview |
| [T422](T422-preview-follows-a-new-export.md) | Editor profiles: the preview with Show Export follows a new export |
| [T423](T423-view-core-renders-changed-files-anew.md) | Editor profiles: the view core renders changed files anew |
| [T424](T424-preview-follows-a-rewritten-export.md) | Editor profiles: the preview follows an export written again under the same name |
| [T425](T425-golden-files-for-the-metadata-seam.md) | ADR 0032 H1a: golden files for the metadata seam |
| [T426](T426-the-metadata-backend-trait.md) | ADR 0032 H1b: the `MetadataBackend` trait |
| [T427](T427-the-write-pool-over-the-backend.md) | ADR 0032 H1c: the write pool over the backend |
| [T428](T428-the-metadata-worker-over-the-backend.md) | ADR 0032 H1d: the metadata worker over the backend |
| [T429](T429-the-import-over-the-backend.md) | ADR 0032 H1e: the import over the backend |
| [T430](T430-the-shell-chooses-the-backend.md) | ADR 0032 H1f: the shell chooses the backend in one place |
| [T431](T431-the-update-check-without-a-window.md) | ADR 0031 UC1: the check for a new version, without a window |
| [T432](T432-the-update-check-in-the-program.md) | ADR 0031 UC2: the check for a new version in the program |
| [T433](T433-rename-the-crates-to-rawstride.md) | Rename the crates from `pw-*` to RawStride's name (ADR 0012 decision 6) |
| [T434](T434-the-literal-check-reads-every-file.md) | ADR 0034 Q-Z10 step 0: the text-literal check reads every file of the program |
| [T435](T435-read-an-editor-crop.md) | Read an editor crop |
| [T436](T436-show-the-editor-crop.md) | Show the editor crop |
| [T437](T437-a-tolerance-for-the-crop-limits.md) | A tolerance for the editor crop's limits |
| [T438](T438-statistics-engine-test-timing.md) | The statistics engine test no longer depends on timing |
| [T439](T439-fit-view-engine-test-timing.md) | The sharpened fit view engine test no longer depends on timing |
| [T440](T440-fine-details-engine-test-timing.md) | The fine details engine test no longer depends on timing |
| [T441](T441-orf-and-cr2-previews.md) | ORF and CR2 previews in `rawstride-raw` |
| [T442](T442-libraw-tests-take-orf-and-cr2.md) | The LibRaw tests take ORF and CR2 files |
| [T443](T443-filter-timing-test-folder.md) | The filter timing test falls back to `PW_TESTDATA` |
| [T444](T444-orf-raw-not-called-damaged.md) | A complete ORF is not called damaged |
| [T445](T445-preview-commands-in-the-right-click-view-menu.md) | The preview's commands in the right-click menu's View, not in the menu bar |
| [T446](T446-camera-brightness-from-jpeg-core.md) | The camera's brightness from the embedded JPEG: the view core |
| [T447](T447-camera-brightness-from-jpeg-texts.md) | The camera's brightness from the embedded JPEG: the hover texts |
| [T448](T448-a-shorter-ignored-run.md) | A shorter ignored run: no timings, no Recycle Bin, an optimised test profile |
| [T449](T449-marks-wait-with-camera-brightness.md) | The clipping marks and the focus point come late with the camera's brightness on (no fault: accepted as decided) |
| [T450](T450-a-short-wait-for-a-locked-file.md) | A short wait before a locked file is refused |
| [T451](T451-catalog-schema-and-migrations.md) | Catalog: the dependency, the schema and the migrations (ADR 0030 K1a) |
| [T452](T452-catalog-writer-and-readers.md) | Catalog: the writer thread and the readers (ADR 0030 K1b) |
| [T453](T453-catalog-search-table.md) | Catalog: the search table and the shared text normalisation (ADR 0030 K1c) |
| [T454](T454-catalog-measurement.md) | Catalog: size and search time with 250,000 made-up images (ADR 0030 K1d) |
| [T455](T455-catalog-volumes-roots-and-lock.md) | Catalog: volumes, catalog folders and the lock file (ADR 0030 K2a) |
| [T456](T456-catalog-disk-keys.md) | Catalog: a disk's key and a catalog folder's place (ADR 0030 K2b) |
| [T457](T457-catalog-in-the-shell.md) | Catalog: turned on and off in the shell, and its errors (ADR 0030 K2c) |
| [T459](T459-catalog-folder-spelling.md) | Catalog: a catalog folder stored with the disk's own spelling (ADR 0030 K2) |
| [T458](T458-catalog-settings-page.md) | Catalog: the Settings page Catalog (ADR 0030 K2d) |
| [T460](T460-catalog-schema-2.md) | Catalog: schema 2 for sidecars, languages, missing and unreadable images (ADR 0030 K3a) |
| [T461](T461-catalog-values-read.md) | Metadata: the catalog's read and a low-priority read worker (ADR 0030 K3b) |
| [T462](T462-catalog-listing-and-plan.md) | Catalog: listing a catalog folder and the change plan (ADR 0030 K3c) |
| [T463](T463-catalog-index.md) | Catalog: the index that reads and writes, with pause and stop (ADR 0030 K3d) |
| [T464](T464-catalog-index-in-the-window.md) | Catalog: the index in the window, the Catalog menu, the Tasks row and the counts (ADR 0030 K3e) |
| [T465](T465-catalog-import.md) | Catalog: an import into a catalog folder adds its images (ADR 0030 K3f) |
| [T466](T466-catalog-index-gives-way.md) | Catalog: the index gives way on the window's disk (ADR 0030 K3, K-Q43) |
| [T467](T467-catalog-quiet-work.md) | Catalog: the index's quiet work, for reads after a write (ADR 0030 K4a) |
| [T468](T468-catalog-after-write.md) | Catalog: RawStride's own writes, moves and deletes reach the catalog (ADR 0030 K4b) |
| [T469](T469-catalog-folder-check.md) | Catalog: an open folder changed from outside is checked at once (ADR 0030 K4c) |
| [T470](T470-catalog-window-tests-hold-the-run.md) | Catalog window tests: a counted run that cannot end during the test |
| [T471](T471-filter-model-in-core.md) | Catalog search: the filter model moves to `rawstride-core` (ADR 0030 K5a) |
| [T472](T472-catalog-schema-3.md) | Catalog: schema 3, the filter's texts kept normalised and the turn kept (ADR 0030 K5b) |
| [T473](T473-catalog-reads-the-turn.md) | Catalog: the index keeps each image's XMP turn and XMP capture time (ADR 0030 K5c) |
| [T474](T474-catalog-query.md) | Catalog: a tab's filter and sort as one query, with the common test cases (ADR 0030 K5d) |
| [T475](T475-catalog-tab-model.md) | Catalog search: the catalog tab's model (ADR 0030 K5e) |
| [T476](T476-catalog-tab-search.md) | Catalog search: the query thread and the catalog tab's texts (ADR 0030 K5f) |
| [T477](T477-catalog-tab-at-work.md) | Catalog search: each image's folder in a catalog tab, and Go to Folder (ADR 0030 K5h) |
| [T480](T480-catalog-tab-in-the-window.md) | Catalog search: Search the Catalog opens a catalog tab that searches as you type (ADR 0030 K5g) |
| [T481](T481-catalog-tab-moves-and-writes.md) | Catalog search: moves, deletes and writes in a catalog tab (ADR 0030 K5i) |
| [T478](T478-catalog-value-lists.md) | Catalog search: value lists over the whole catalog, and a box that narrows a long list (ADR 0030 K5j) |
| [T479](T479-catalog-tab-measurement.md) | Catalog search: time and memory with 250,000 hits, and schema 3's migration time (ADR 0030 K5k) |
| [T482](T482-catalog-query-limit.md) | Catalog search: a limit on the query's hits, and the total found (ADR 0030 K-Q59) |
| [T483](T483-catalog-tab-hit-cap.md) | Catalog search: at most 10,000 hits in a catalog tab, and the status line's count (ADR 0030 K-Q59) |
| [T487](T487-catalog-query-values-by-id.md) | Catalog search: a limited query reads its hits' values by id, not by sorting again (ADR 0030 K-Q59) |
| [T484](T484-catalog-value-counts-in-rust.md) | Catalog search: the value lists of "Filter…" counted in Rust, 14.0 s and 1.05 s on 250,000 images (ADR 0030 K-Q60) |
| [T488](T488-catalog-value-counts-in-image-order.md) | Catalog search: the value lists of "Filter…" read in image order, 0.83 s and 0.33 s on 250,000 images (ADR 0030 K-Q60) |
| [T485](T485-faster-schema-3-migration.md) | Catalog: a faster schema 3 migration, 25.8 s on 250,000 images (ADR 0030 K5) |
| [T486](T486-catalog-opens-off-the-window-thread.md) | Catalog: opened off the window thread at start, so a migration does not hold the window (ADR 0030 K5) |
| [T490](T490-closing-a-tab-without-quadratic-pruning.md) | Closing a tab: the metadata cache pruned through a lookup table, 40,000 paths in under 1 s (ADR 0030 K5) |
| [T489](T489-search-catalog-key-from-the-search-box.md) | Catalog: Search the Catalog's key also from the search box, a held key opening one tab (ADR 0030 K5) |
| [T491](T491-catalog-off-text-cleared-when-it-opens.md) | Catalog: "The catalog is turned off." cleared and every catalog tab searched again when the catalog opens (ADR 0030 K5) |
| [T492](T492-commit-msg-hook-refuses-tool-attribution.md) | A commit-msg hook refuses tool attribution in a commit message |
| [T493](T493-rustdoc-warnings-in-the-check.md) | `check.ps1` fails on rustdoc warnings |
| [T494](T494-catalog-missing-when-shown.md) | Catalog: an image marked Missing in a catalog tab when its thumbnail or preview finds no file (ADR 0030 K6a) |
| [T495](T495-catalog-missing-on-write.md) | Catalog: a failed write or "Open in" marks a missing image, and an image marked Missing is not written (ADR 0030 K6a) |
| [T496](T496-catalog-schema-4-last-import.md) | Catalog: schema 4 with Last Import, and removing Missing images (ADR 0030 K6c) |
| [T497](T497-catalog-scopes-and-library-summary.md) | Catalog: a query's scope, the newest 10,000, and the library's summary (ADR 0030 K6c) |
| [T498](T498-catalog-last-import-from-the-import.md) | Catalog: an import's files become the catalog's Last Import (ADR 0030 K6c) |
| [T499](T499-catalog-tab-kinds.md) | Catalog: tabs for All Photos, a month, a folder, Last Import, Missing and Could Not Be Read (ADR 0030 K6c) |
| [T500](T500-library-catalog-section.md) | Catalog: the library's Catalog section (ADR 0030 K6c) |
| [T501](T501-remove-missing-from-catalog.md) | Catalog: Remove from Catalog… in the Missing tab (ADR 0030 K6c) |
| [T502](T502-missing-in-inspector-and-failed-moves.md) | Catalog: Missing in the inspector and the metadata window, and after a failed move or delete (ADR 0030 K6c) |
| [T503](T503-catalog-section-in-library-style.md) | Catalog: the library's Catalog section in the library's own row style (ADR 0030 K6c) |
| [T504](T504-month-clicked-again-puts-back-its-row.md) | Catalog: a month clicked again puts back its Capture Date row (ADR 0030 K6c, K-Q81) |
| [T505](T505-import-into-catalog-folder-fills-last-import.md) | Catalog: a real import into a catalog folder fills Last Import; not a fault, tests kept (ADR 0030 K6c) |
| [T506](T506-a-file-that-is-not-an-image-could-not-be-read.md) | Catalog: a file whose content is not an image could not be read (ADR 0030 K6c, K-Q73) |
| [T507](T507-catalog-folder-scope-holds-the-folders-below.md) | Catalog: a folder's scope holds the folders below it (ADR 0030 K6c, K-Q97) |
| [T508](T508-catalog-folder-click-opens-a-catalog-tab.md) | Catalog: a click on a catalog folder opens a catalog tab on every disk (ADR 0030 K6c, K-Q97) |
| [T509](T509-import-remembers-folder-and-name-templates.md) | Import: the Folder Template and the file-name template are remembered (ADR 0010 §3.1) |
| [T510](T510-catalog-section-rows-sort-name-tab-icon.md) | Catalog section: folders sorted without case, a disk's letter once, one tab per folder, the disk's own icon (K6c backlog sort) |
| [T511](T511-disk-name-after-refresh.md) | Catalog section: a disk's new name shows after Refresh without a second refresh (K6c backlog sort) |
| [T512](T512-missing-marks-after-tab-change-and-file-back.md) | Catalog: Missing marked after a tab change, and cleared when the file is back (K6c backlog sort) |
| [T513](T513-not-connected-count-leaves-out-missing.md) | Catalog: the count of images on disks not connected leaves out Missing images (K6c backlog sort) |
| [T514](T514-import-mark-kept-poll-and-comment.md) | Catalog: an import's mark kept when a folder check's read fails; `poll` for tests only; a comment (K6c backlog sort) |
| [T515](T515-jpeg-encoder-and-catalog-thumbnail.md) | Catalog: a JPEG encoder, and the catalog's thumbnail made from a file (ADR 0030 K6b) |
| [T516](T516-catalog-thumbnails-file.md) | Catalog: the thumbnails file, `thumbnails.sqlite` (ADR 0030 K6b) |
| [T517](T517-catalog-thumbnails-when-indexed.md) | Catalog: a catalog thumbnail made when an image is indexed (ADR 0030 K6b) |
| [T518](T518-catalog-thumbnails-background-fill.md) | Catalog: the catalog's thumbnails filled in the background (ADR 0030 K6b) |
| [T519](T519-catalog-thumbnails-shown.md) | Catalog: the catalog's thumbnails shown, and their size on the page Catalog (ADR 0030 K6b) |
| [T520](T520-missing-image-found-again-and-thumbnails-size.md) | Catalog: a Missing image whose file is back loses its mark, and the thumbnails' size follows (ADR 0030 K-Q106) |
| [T521](T521-thumbnails-file-remade-only-when-damaged.md) | Catalog: the thumbnails file is made again only when it is damaged (ADR 0030 K-Q102) |
| [T522](T522-catalog-disks-in-drive-letter-order.md) | Catalog: the catalog's disks are listed in drive-letter order (ADR 0030 K-Q107) |
| [T523](T523-start-new-catalog-test-waits-for-readers.md) | Catalog: the test of Start a New Catalog waits for the window's catalog readers |
| [T530](T530-restored-thumbnail-test-keeps-write-pending.md) | The restored-thumbnail test keeps the safe write pending until it has looked |
| [T524](T524-catalog-query-lists-offline-images.md) | Catalog: the query can list the images of disks not connected (ADR 0030 K6d, chain 1) |
| [T525](T525-catalog-tab-lists-offline-images.md) | Catalog: a tab lists offline images, and nothing reads or changes them (K6d, chain 1) |
| [T526](T526-offline-cell-mark.md) | Catalog: an offline image's cell with the Offline mark (K6d, chain 1) |
| [T527](T527-offline-image-in-the-loupe.md) | Catalog: an offline image in the loupe, the enlarged thumbnail and a text (K6d, chain 1) |
| [T528](T528-offline-image-in-compare-and-inspector.md) | Catalog: an offline image in the compare view and the inspector (K6d, chain 1) |
| [T529](T529-offline-images-refused-by-the-commands.md) | Catalog: offline images left out or refused by the commands, and the listing switched on (K6d, chain 1) |
| [T531](T531-catalog-moves-a-folder.md) | The catalog moves a folder's rows to a new path on the same volume |
| [T532](T532-locate-folder-checks-and-texts.md) | Locate Folder…: the target, the check of the images, the open tabs and the texts |
| [T533](T533-locate-folder-command.md) | Locate Folder… in the library's Catalog section |
| [T534](T534-open-in-says-what-was-skipped.md) | Open in {name} says how many offline images were skipped |
| [T535](T535-deleted-raw-test-waits-for-the-file.md) | The test that rates a deleted RAW waits until the file can be removed |
| [T536](T536-catalog-moves-a-volume.md) | The catalog moves a disk's rows to another volume key |
| [T537](T537-this-volume-moved-checks-and-texts.md) | This Volume Moved to…: the target, the check of the images, the open tabs and the texts |
| [T538](T538-this-volume-moved-command.md) | This Volume Moved to… in the library's Catalog section |
| [T539](T539-own-changes-show-in-catalog-tabs.md) | A rating, turn or capture time written by RawStride shows in every catalog tab |
| [T540](T540-value-counts-and-month-name-follow-the-tab.md) | Catalog tabs: value lists count the tab's images, and a month tab without its month is All Photos |
| [T541](T541-value-lists-wait-for-the-query.md) | Catalog tabs: a value list is counted once, after the tab's query |
| [T542](T542-ship-exiftool-13-68.md) | Ship and pin ExifTool 13.68 (security update) |
| [T543](T543-import-after-a-catalog-move-on-ci.md) | An imported image that changes during a catalog reading is left out of the catalog |
| [T544](T544-location-edits-keep-each-images-position.md) | An edit of Location Created leaves each image's own position alone |
| [T545](T545-copy-from-location-created-without-position.md) | "Copy from Location Created" leaves the coordinates out |
| [T546](T546-read-the-xmp-position.md) | The position is read from `exif:GPS*` in XMP first |
| [T547](T547-write-and-remove-the-position.md) | Writing and removing the position |
| [T548](T548-catalog-reads-positions-again.md) | The catalog reads its images with a position again (schema 5) |
| [T553](T553-a-template-leaves-the-cameras-position.md) | A metadata template does not write the camera's position |
| [T549](T549-position-text.md) | Reading and showing coordinates and altitude as text |
| [T550](T550-position-lines-in-the-metadata-window.md) | The position's lines in the metadata window |
| [T551](T551-read-positions-in-the-background.md) | Reading many images' positions in the background |
| [T552](T552-apply-position-to-all-marked.md) | Apply to All Marked gives the other images the position |
| [T554](T554-thin-progress-bars-in-tasks.md) | Thin progress bars in the Tasks area |
| [T555](T555-rawstride-map-projection.md) | The crate rawstride-map: Web Mercator, the view and tiles |
| [T556](T556-map-data-format-and-geometry.md) | The map's data format and its geometry |
| [T557](T557-natural-earth-conversion.md) | Natural Earth's data converted and built in |
| [T560](T560-wider-import-template-fields.md) | The import window's template fields are wider |
| [T561](T561-import-error-line-stays.md) | The import window's error line stays while typing |
| [T558](T558-map-clusters.md) | The map's clusters and their measurement |
| [T559](T559-map-background-scene.md) | Source A's background as shapes for a view |
| [T562](T562-catalog-schema-six-editor-links.md) | Schema 6: the editor links and the export's preserved name |
| [T563](T563-catalog-counts-editor-links.md) | The editor links counted from a catalog listing |
| [T564](T564-catalog-index-keeps-editor-links.md) | The index counts the editor links and reads the exports' preserved names |
| [T565](T565-catalog-page-says-profiles-changed.md) | The page Catalog says that a changed profile needs Update Catalog |
| [T566](T566-catalog-hits-carry-editor-links.md) | The catalog's hits carry their editor links and the exports' preserved names |
| [T567](T567-catalog-tab-keeps-links-per-file.md) | The catalog tab keeps each file's links, and finds its marks and hidden exports |
| [T568](T568-catalog-tab-marks-edits-show-export.md) | The marks, Edits and Shift+R in a catalog tab from the catalog |
| [T569](T569-catalog-tab-hides-exports.md) | A catalog tab hides a confirmed export under its original |
| [T570](T570-thumbnail-count-off-window-thread.md) | The missing thumbnails are counted off the window thread |
| [T571](T571-show-exports-on-thumbnails-setting.md) | The command View ▸ Show Exports on Thumbnails |
| [T572](T572-folder-tab-export-thumbnails.md) | The finished picture as the thumbnail in a folder tab |
| [T573](T573-catalog-tab-export-thumbnails.md) | The finished picture as the thumbnail in a catalog tab, offline too |
| [T574](T574-rotate-says-export-unchanged.md) | A turn on a cell showing its export says so |
| [T575](T575-positions-with-the-filter-values.md) | ADR 0028 L3: a tab knows its images' positions |
| [T576](T576-map-state-and-cluster-worker.md) | ADR 0028 L3: the map's state, its clusters in the background and its texts |
| [T577](T577-map-view-drawn.md) | ADR 0028 L3: the map in the contact sheet's place |
| [T578](T578-choosing-images-on-the-map.md) | ADR 0028 L3: choosing images on the map |
| [T579](T579-filmstrip-under-the-map.md) | ADR 0028 L3: the filmstrip under the map |
| [T580](T580-map-view-measured.md) | ADR 0028 L3: the Map view measured over a full catalog tab |
| [T581](T581-filmstrip-scroll-bar-and-strip-ctrl-click.md) | A scroll bar under the filmstrip; Ctrl+click in the map's strip |
| [T582](T582-position-origin-camera-or-added.md) | ADR 0028 L4: a position's origin, Camera or Added |
| [T583](T583-location-section-in-the-inspector.md) | ADR 0028 L4: the Location section in the inspector |
| [T584](T584-location-section-buttons-and-preview.md) | ADR 0028 L4: Show on Map, Copy and the Location section in the preview |
| [T585](T585-location-section-keeps-its-height-while-reading.md) | ADR 0028 L4-Q11: the Location section keeps its whole height while reading |
| [T586](T586-camera-data-keeps-its-height-while-reading.md) | ADR 0023 A2-Q4: All Camera Data keeps its height while reading |
| [T587](T587-map-tile-source-and-disk-cache.md) | ADR 0028 L9: the tile source and the disk cache of map tiles |
| [T591](T591-index-test-moves-its-folder-back-reliably.md) | The index test that hides its folder moves it back reliably |
| [T588](T588-map-tile-worker.md) | ADR 0028 L9: the map tile worker, fetching over WinHTTP and decoding PNG |
| [T589](T589-settings-page-map.md) | ADR 0028 L9: the settings page Map |
| [T590](T590-street-map-drawn-on-the-map.md) | ADR 0028 L9: the street map drawn in the Map view and the Location section |
| [T592](T592-the-map-light-in-both-themes.md) | ADR 0028 L9-Q13: the map light in both themes |
| [T593](T593-set-position-for-marked.md) | ADR 0028 L5: Set Position for Marked, its question and its write |
| [T597](T597-tests-that-fail-now-and-then.md) | The tests that fail now and then wait for the right thing |
| [T594](T594-remove-position.md) | ADR 0028 L5: Remove Position and the right-click on a pin |
| [T595](T595-set-on-map.md) | ADR 0028 L5: Set on Map… in the Location section |
| [T598](T598-map-tiles-test-waits-for-its-fetches.md) | The Map view's failing-tiles test waits for its fetches |
| [T596](T596-drag-images-from-the-map-strip.md) | ADR 0028 L5: drag images from the filmstrip onto the map |
| [T599](T599-forgotten-thumbnail-in-flight-not-cached.md) | A thumbnail being made when its file is forgotten is neither cached nor sent |
| [T600](T600-rust-1-100-1.md) | The Rust toolchain moved to 1.100.1 |
| [T601](T601-egui-0-38-1.md) | egui and eframe moved to 0.38.1 with the same look |
| [T602](T602-catalog-hit-list.md) | ADR 0030 K9: the catalog's whole hit list in compact form, and details for some rows |
| [T603](T603-compact-tab-file-list.md) | ADR 0030 K9: `TabFiles`, a tab's image list stored compactly |
| [T604](T604-file-list-outside-main.md) | ADR 0030 K9: the tab modules read the image list through `FileList` |
| [T614](T614-faster-hit-list.md) | ADR 0030 K9: the hit list within 1.5 s on 500,000 images |
| [T605](T605-tab-files-in-main.md) | ADR 0030 K9: `Tab::files` becomes `TabFiles` |
| [T606](T606-catalog-tab-from-hit-list.md) | ADR 0030 K9: a catalog tab built from the compact hit list |
| [T607](T607-catalog-details-for-shown-rows.md) | ADR 0030 K9: a catalog tab fetches values for the rows shown |
| [T612](T612-delete-of-many-images-scales.md) | ADR 0030 K9: the delete's worker reads each folder once |
| [T615](T615-delete-lookups.md) | ADR 0030 K9: the delete's lookups on the window thread |
| [T616](T616-delete-measurement.md) | ADR 0030 K9: the delete measured on 10,000 images |
| [T608](T608-no-cap-measured-on-500000.md) | ADR 0030 K9: no cap of 10,000; the tab and the Map view measured on 500,000 |
| [T609](T609-catalog-tab-follows-changes.md) | ADR 0030 K9: a catalog tab follows the catalog without F5 |
| [T610](T610-folders-catalog-switch.md) | ADR 0030 K9: two sets of tabs, every walk over both |
| [T624](T624-catalog-answers-by-id.md) | ADR 0030 K9: catalog answers find their tab by id, in either set |
| [T619](T619-the-switch-folders-catalog.md) | ADR 0030 K9: the switch Folders \| Catalog drawn, and when it is held |
| [T620](T620-mode-at-start-search-view-menu.md) | ADR 0030 K9: the mode at start, Search the Catalog, the View menu's Folders and Catalog |
| [T611](T611-show-in-folders-and-catalog.md) | ADR 0030 K9: Show in Folders and Show in Catalog |
| [T621](T621-opening-from-outside-in-catalog.md) | ADR 0030 K9: in Catalog, a folder opened from outside opens as a catalog tab |
| [T622](T622-import-in-catalog-mode.md) | ADR 0030 K9: in Catalog, an import into a catalog folder opens Last Import |
| [T613](T613-delete-rejected-in-catalog-tab.md) | ADR 0030 K9: Delete Rejected Images in a catalog tab |
| [T623](T623-recycle-bin-capacity-whole-delete.md) | ADR 0030 K9: the Recycle Bin's capacity checked for the whole delete |
| [T617](T617-tab-change-value.md) | ADR 0028 L-Q22: a tab tells cheaply that its shown images or positions changed |
| [T618](T618-map-pins-without-per-frame-work.md) | ADR 0028 L-Q22: the Map view over 500,000 without work over every pin in each frame |
| [T625](T625-scrolling-all-photos.md) | ADR 0030 K-Q126: scrolling All Photos as quick as a folder tab |
| [T626](T626-show-folder-in-catalog.md) | ADR 0030 K-Q176: Show Folder in Catalog |
| [T627](T627-measure-apply-to-marked-in-a-catalog-tab.md) | Measure why Apply to All Marked is slower in a catalog tab (ADR 0030 K-Q43) |
| [T628](T628-index-gives-way-while-writing.md) | Catalog: the index gives way while metadata is written (ADR 0030 K-Q43) |
| [T629](T629-cr3-reader-in-rawstride-raw.md) | Canon CR3 in rawstride-raw: previews and Exif (ADR 0036 CR1) |
| [T630](T630-cr3-listed-everywhere.md) | Canon CR3 listed: viewer, import and sidecar (ADR 0036 CR1) |
| [T631](T631-cr3-raw-mode-and-camera-data.md) | Canon CR3 in RAW mode and All Camera Data: tests on the real files (ADR 0036 CR1) |
| [T632](T632-folder-rename-and-move-one-drive.md) | A folder renamed or moved within one drive: checks, the move, undo (ADR 0035 FO1) |
| [T633](T633-raw-jpeg-control-off-for-a-jpeg.md) | The RAW/JPEG control is off while the shown image is a JPEG or TIFF file |
| [T634](T634-catalog-follows-a-moved-folder.md) | The catalog follows a folder RawStride renamed or moved on one drive (ADR 0035 FO3a) |
| [T635](T635-folder-change-in-metadata-worker.md) | A folder rename or move, and its undo, as a request to the metadata worker (ADR 0035 FO4a) |
| [T636](T636-what-follows-a-moved-folder.md) | What follows a renamed or moved folder: tabs, kept paths, undo list, catalog change and the refusals before it (ADR 0035 FO4a) |
| [T637](T637-whole-folder-held.md) | The whole folder held in the readers that open image files: view cores, thumbnail worker, histogram and inspect readers (ADR 0035 FO4a) |
| [T638](T638-rename-folder-menus-and-run.md) | Rename Folder… in the menus, and the run: the window, the order before the change, what follows it, the refusals (ADR 0035 FO4a) |
| [T639](T639-ctrl-z-for-a-folder.md) | Ctrl+Z for a folder: a folder step in the undo list, its undo run without a window, the refusals (ADR 0035 FO4a) |
| [T640](T640-folder-choice-window.md) | The folder choice window: favourites and recent folders as targets, each refused one with a short reason, the folder dialog (ADR 0035 FO4a) |
| [T641](T641-close-button-in-the-preview.md) | A close button at the right end of the preview's title line: closes the preview as G does, off while a dialog is open (issue 20) |
| [T642](T642-move-folder-to-in-the-menus.md) | Move Folder To… in the six folder menus: the folder choice window opened, the move run with its following and Ctrl+Z, link targets refused, the new place in the catalog wait and import refusal (ADR 0035 FO4a) |
| [T643](T643-folder-drag-in-plain-rust.md) | The folder drag in plain Rust: the start threshold and click verdict, the target checked once per change and again at the release, the hover-open, the edge scroll, Esc and a lost button-up (ADR 0035 FO4a) |
| [T644](T644-dragging-folders-in-the-trees.md) | Dragging folders in the folder and catalog trees: onto a tree folder, a favourite or a recent folder, the target marked or refused with the reason, the hover-open and edge scroll, the move started as Move Folder To… does (ADR 0035 FO4a) |
| [T645](T645-folder-to-recycle-bin-trial.md) | How Windows sends a whole folder to the Recycle Bin: a trial of ignored tests; in every trial the folder went whole or not at all, and a held file or subfolder is found beforehand (ADR 0035 FO5) |
| [T646](T646-look-at-and-delete-a-folder.md) | The look at a folder's contents and its delete to the Recycle Bin: what it holds, every refusal, the protected folders, contents that differ, and gone only when the disk shows it (ADR 0035 FO5) |
| [T647](T647-catalog-forgets-a-deleted-folder.md) | The catalog forgets a deleted folder: its rows and those under it, its catalog folders, and the volume with its last one, in the batch's one transaction (ADR 0035 FO5) |
| [T648](T648-what-follows-a-deleted-folder.md) | What follows a deleted folder, in plain Rust: its tabs closed, its images out of the other catalog tabs, favourites, recent folders and undo steps; and every text of Delete Folder… (ADR 0035 FO5) |
| [T649](T649-delete-folder-in-the-menus-and-the-run.md) | Delete Folder… in every menu Rename Folder… is in: the window that counts and asks, the run with its checks, holds and watches, every answer, what follows a deleted folder, the catalog, and closing held back meanwhile (ADR 0035 FO5) |
| [T660](T660-right-click-on-a-pin-keeps-the-marking.md) | A right-click on a pin keeps the marking when marked images are not all in it: a short menu with Set Position for Marked, at the pin's place, and Mark Images Here; with none marked the current image counts (ADR 0028 L5-Q4) |
| [T661](T661-only-images-in-the-map-area.md) | The filmstrip under the map can show only the images in the map area, following the map; the other box is unticked by it, and the marking and the current image are kept (ADR 0028 L3-Q19) |
| [T662](T662-delete-names-images-not-in-the-filmstrip.md) | The delete's question says how many of the images the map's filmstrip does not show, when a box under it is ticked (ADR 0018 B-Q19) |
| [T663](T663-remove-a-missing-folder-from-the-catalog.md) | A subfolder gone from its connected disk says "(not found)" in the library's Catalog section, and Remove from Catalog… in its right-click menu takes it and its subfolders out of the catalog after a question (ADR 0030 K-Q177) |
| [T664](T664-refuse-names-ending-in-a-dot-or-space.md) | Rename Folder… and Move Folder To… refuse a folder whose name ends in a dot or a space (ADR 0035 FO-Q55) |
| [T665](T665-tests-remove-their-temporary-folders.md) | The tests remove their folders from the temporary folder, and try again while something still has a file open |
| [T666](T666-remove-a-missing-folder-during-an-update.md) | Remove from Catalog… on a folder that is not found works also while the catalog is being updated or the update is paused (ADR 0030 K-Q178) |
| [T667](T667-folder-delete-tests-remove-a-closed-folder.md) | The folder delete's tests wait for the program's reads before they remove a folder, and try again while something still has a file open |
| [T668](T668-watcher-tests-wait-without-a-tight-limit.md) | The watcher's tests wait with a limit that only stops a hang, so a busy machine does not make them fail |
| [T669](T669-smart-collection-rules-and-their-search.md) | The rules of a smart collection (All, Any or None) and the catalog's search, count and value lists by them (ADR 0030 K10a1) |
| [T670](T670-smart-collection-numbers-measured.md) | The number of a smart collection, the images its tab shows, and its measurement on 500,000 images (ADR 0030 K10a1, K-Q213) |
| [T671](T671-smart-collections-and-their-file.md) | The list of smart collections and its file beside the settings: names, identities, safe saving, and what a newer version wrote is kept (ADR 0030 K10a1) |
| [T672](T672-the-collections-section-and-tab.md) | The library's section Collections and a collection's catalog tab, and what happens to open tabs when the collections are read again (ADR 0030 K10a1) |
| [T673](T673-the-collections-numbers.md) | The number of images in each collection's row, counted one at a time behind the open tabs and only while the numbers are seen (ADR 0030 K10a1, K-Q186, K-Q216) |
| [T674](T674-the-collections-window.md) | The window that makes and edits a smart collection, the plus sign, Edit… and Remove… (ADR 0030 K10a1, K-Q180, K-Q181, K-Q184, K-Q185, K-Q208–K-Q210, K-Q217) |
| [T675](T675-reading-a-gpx-file.md) | Reading the recorded tracks of a GPX file with `quick-xml`, and refusing a damaged one whole (ADR 0028 L6, L6-Q1, L6-Q3–L6-Q6, L6-Q10–L6-Q12) |
| [T676](T676-matching-images-to-tracks.md) | Matching images to GPX tracks: the zone, the clock's error, the longest gap, several tracks and altitude, or the reason for no position (ADR 0028 L6, L6-Q2, L6-Q3, L6-Q6–L6-Q9, L6-Q13, L6-Q14) |
| [T677](T677-reading-time-zone-and-position.md) | Reading images' capture time with fraction and time zone, and their position, in one read that refuses damaged files (ADR 0028 L7, L7-Q5, L7-Q7, L7-Q14, L7-Q15) |
| [T678](T678-the-gpx-windows-calculation.md) | What the Match GPX Track window calculates: the files read on threads, the computer's zone on each image's own date, and which image gets which position or why none (ADR 0028 L7, L7-Q4–L7-Q9, L7-Q11, L7-Q14, L7-Q16, L7-Q18, L7-Q19) |
| [T679](T679-the-match-gpx-track-window.md) | The Match GPX Track window and its images: the command, the marked images or all shown, their metadata read while the window is open, and the numbers left out (ADR 0028 L7, L7-Q4, L7-Q15, L7-Q20–L7-Q22) |
| [T680](T680-gpx-files-in-the-window.md) | The GPX files in the Match GPX Track window: Add…, a row for each with its tracks, local times and skipped points or its error, and no track or calculating (ADR 0028 L7, L7-Q8, L7-Q23–L7-Q26) |
| [T681](T681-the-choices-and-the-counts.md) | The choices and the counts in the Match GPX Track window: the zone for images without one, the longest gap, two boxes, a line for each count and the greyed write button (ADR 0028 L7, L7-Q5, L7-Q7, L7-Q9, L7-Q27–L7-Q29) |
| [T682](T682-the-map-in-the-window.md) | The track on a map of its own in the Match GPX Track window: a red line broken at the longest gap, a view that follows the track until it is moved, and the street map or the built-in one (ADR 0028 L7, L7-Q30, L7-Q32–L7-Q35) |
| [T683](T683-the-images-on-the-windows-map.md) | The images on the map in the Match GPX Track window: pins with numbers where each position would be written, yellow for the hour of a clock change, and room for the map's buttons (ADR 0028 L7, L7-Q19, L7-Q30, L7-Q31, L7-Q36) |
| [T684](T684-the-write-of-a-matched-position.md) | The write of a position matched from a track to one image: only while its capture time is the one matched, never over a position to be kept, never to a damaged file (ADR 0028 L7, L7-Q7, L7-Q37) |
| [T685](T685-the-gpx-run-with-stop.md) | The run that writes the positions matched to a track: a few at a time, one answer for each image, Stop, and closing the program as Stop (ADR 0028 L7, L7-Q10, L7-Q12) |
| [T686](T686-shared-sidecars-and-the-text-at-exit.md) | Match GPX Track leaves out RAW files that share a sidecar, also when the other one is only on the disk; the box at exit tells of images not reached and of writes not known (ADR 0028 L7, L7-Q38, L7-Q40, L7-Q44) |
| [T687](T687-the-write-button-and-its-row-in-tasks.md) | The write button of Match GPX Track: the run starts from the window, with a row and Stop in Tasks, the status line, pins that move with each answer, and failures in Tasks (ADR 0028 L7, L7-Q41–L7-Q43, L7-Q46–L7-Q48) |
| [T688](T688-the-summary-of-match-gpx-track.md) | The window Positions Written after Match GPX Track: how many images got a position, kept theirs, were left out, not reached or failed; it waits for its tab and for every other window (ADR 0028 L7, L7-Q49, L7-Q51–L7-Q53) |
| [T689](T689-mark-written-images.md) | Mark Written Images in the window Positions Written: marks exactly the images that got a position and that the tab shows, for Remove Position (ADR 0028 L7, L7-Q1, L7-Q50, L7-Q51, L7-Q54, L7-Q55) |
| [T690](T690-faster-collection-numbers.md) | The numbers of smart collections counted faster, with the same answers (ADR 0030 K10a1, K-Q213) |
| [T691](T691-what-a-moving-date-means.md) | What This Year, Last Year and Last N Days mean on a given day, as an ordinary Capture Date row; the calculation only (ADR 0030 K10d, K-Q194) |
| [T692](T692-reading-a-sidecars-build.md) | Reading how a `.xmp` sidecar is built, or why RawStride does not change it itself; nothing uses it yet (ADR 0032 H2, Q-E15, Q-E23, Q-E27) |
| [T693](T693-changing-one-value-in-a-sidecar.md) | Changing, adding and removing single values in a `.xmp` sidecar, and the text of a new one, checked at every change; nothing uses it yet (ADR 0032 H2, Q-E4, Q-E15, Q-E27) |
| [T694](T694-changing-lists-languages-and-structures.md) | Changing lists, texts in languages, places, persons and other structures in a `.xmp` sidecar, with the details RawStride does not know kept; nothing uses it yet (ADR 0032 H2, Q-E15, Q-E27, Q-E28, Q-E31) |
| [T695](T695-a-second-reading-in-the-sidecar-check.md) | A second reading of a changed `.xmp` sidecar, with code of its own, before it is given out; a badly written `xpacket` line is refused; nothing uses it yet (ADR 0032 H2, Q-E15) |
| [T696](T696-file-name-filter.md) | A filter on File Name alone shows the images that nothing has been read from yet |
| [T697](T697-the-librarys-drawing-in-its-own-file.md) | ADR 0034 Q-Z10 step 1: the library's drawing out of `main.rs`, in `library_view.rs` |
| [T698](T698-the-info-panels-drawing-in-its-own-file.md) | ADR 0034 Q-Z10 step 2: the inspector's drawing out of `main.rs`, in `inspector_view.rs` |
| [T699](T699-each-run-keeps-its-summary.md) | ADR 0028 L7-Q56–L7-Q58: each run of Match GPX Track keeps its summary, and follows a renamed folder |
| [T700](T700-a-mended-gpx-file-is-read-again.md) | ADR 0028 L7-Q59: a refused GPX file added again is read again |
| [T701](T701-one-write-at-a-time-in-every-spelling.md) | One write at a time to a file, in whatever letter case its folder is spelled |
| [T702](T702-tiff-memory-limit.md) | The memory limit of a TIFF counts the whole decode, and JPEG data in a TIFF must fit it (ADR 0015 Q4) |
| [T703](T703-large-batches.md) | Rating, turning and moving thousands of images without a stall |
| [T704](T704-a-folder-rule.md) | The Folder rule of a smart collection, which follows a folder that RawStride renames, moves or locates |
| [T705](T705-save-as-smart-collection.md) | Save as Smart Collection…, which fills in a new collection with what a tab is searched and filtered by |
| [T706](T706-changes-as-values.md) | What a write changes in a sidecar also as values for RawStride's own writer, except structures |
| [T707](T707-two-match-gpx-tests-wait.md) | Two tests of Match GPX Track wait for what they need, instead of failing now and then |
| [T708](T708-a-sidecar-changed-meanwhile.md) | A sidecar that another program saves during RawStride's write is not overwritten, and a replaced version is kept and named |
| [T709](T709-a-rating-key-writes-its-own-half.md) | A rating key writes only the half it changes, so another program's label or stars stay |
| [T710](T710-values-read-again-after-a-collision.md) | The image's values are read again after a write that met another program's change of the sidecar |
| [T711](T711-the-window-keeps-another-programs-list-entries.md) | The metadata window keeps list entries that another program has added |
| [T712](T712-the-metadata-window-does-not-wait-for-the-folder.md) | The metadata window does not wait for the whole folder's read |
| [T713](T713-a-cr3-is-read-without-its-image-data.md) | A CR3's metadata is read without its image data |
| [T714](T714-the-catalog-gives-way-to-the-metadata-window.md) | The catalog gives way on the disk while the metadata window waits |
| [T715](T715-other-reads-wait-for-the-metadata-window.md) | RawStride's other reads wait while the metadata window waits |
| [T716](T716-hierarchical-keywords-of-other-programs-stay.md) | A keyword another program saved only among the hierarchical keywords stays |
| [T717](T717-groups-in-the-file-of-collections.md) | K10e: groups in the file of smart collections |
| [T718](T718-the-images-of-several-collections.md) | K10e: the images of several collections, and their number measured |
| [T719](T719-a-count-gives-way-to-an-opened-tab.md) | A collection's count gives way to an opened tab |
| [T720](T720-the-groups-in-the-list-and-their-tab.md) | K10e: the groups in the list, and a group's tab |
| [T721](T721-the-groups-numbers.md) | K10e: the groups' numbers |
| [T722](T722-making-and-renaming-groups.md) | K10e: making and renaming groups |
| [T723](T723-moving-and-removing-groups.md) | K10e: moving and removing groups |
| [T724](T724-what-to-write-places-and-persons.md) | H2: what to write in places, persons and other structures |
| [T725](T725-which-old-entry-a-place-comes-from.md) | H2: which old place, person or artwork a changed one comes from |
| [T726](T726-the-window-knows-its-entries.md) | H2: the metadata window says which place, person or artwork is which |
| [T727](T727-rawstride-writes-the-copy-of-a-sidecar.md) | H2: RawStride writes the copy of a sidecar and it is checked, not used yet |
| [T728](T728-exiftool-writes-what-rawstride-refuses.md) | H2: the five writes can use RawStride's copy, and ExifTool takes over after a refusal; still off |
| [T729](T729-licensor-is-an-ordered-list.md) | H2: Licensor is an ordered list, as ExifTool writes it |
| [T730](T730-what-a-save-kept-or-left.md) | H2: the user is told what a save kept or left; still off |
| [T731](T731-rawstride-writes-the-sidecars.md) | H2: RawStride writes the sidecars; turned on |
| [T732](T732-both-writers-compared.md) | H2: both writers compared, and the sidecars counted |
| [T733](T733-a-clear-that-finds-nothing.md) | H2: a clear that finds nothing is not said to be saved |
