# T435. Read an editor crop — Open

- **Why:** W10a of ADR 0027 §3.10 and §4.9 (W10-Q1, Q2, Q6, Q8 and Q10). The preview
  and compare will need a read-only answer from the metadata worker for each shown image.
  T436 consumes that answer.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/editor_crop.rs` (new, with reader tests),
  `crates/rawstride-metadata/src/lib.rs`, `crates/rawstride-metadata/src/worker.rs`,
  `crates/rawstride/src/metadata.rs` (one event arm), this task's status and log, and
  `docs/test-inventory.md` where README rule 12 applies.
- **Model:** Opus — the metadata worker and a compile-only arm in a second crate.
- **What:**
  1. In `editor_crop.rs`, add `EditorCrop` (`Clone, Copy, Debug, PartialEq`) with
     `pub rect: [f64; 4]` (left, top, width, height; top-left origin) and
     `pub horizon_degrees: f64` (signed forward rotation in screen coordinates, zero
     when inactive). The fractions are in the sensor's orientation before Exif orientation,
     relative to the envelope of the rotated image when the horizon is active. Export the
     type from `lib.rs` and add the module to its module list. Keep the reader internal.
  2. `read_editor_crop(image: &Path) -> Result<Option<EditorCrop>, String>` appends
     `.dop` to the complete file name using the path's native representation. Read only
     that sibling, regardless of the image extension. A missing sibling is `Ok(None)`.
     Other I/O errors or invalid UTF-8 are `Err`. No opening or writing of the image,
     no writing of the sibling, no lookup in XMP, and no ExifTool or backend call.
  3. Parse the UTF-8 text with a private pure function. Support LF and CRLF, nested
     braced blocks, key/value entries, unnamed item blocks, comma separators including
     a trailing comma or a comma on a separate line, and quoted strings. Braces and
     separators in quoted strings (including escaped quotes) do not change nesting.
     Follow only `Sidecar → Source → Items`. Take the first item whose own `Name`
     equals the full image file name. Read only its `Settings → Base` and `Overrides`,
     resolving `CropActive`, `CropRect`, `KeystoningHorizonActive` and
     `KeystoningHorizon` independently with `Overrides` taking precedence. This
     synthetic fixture shows the relevant layout. Braces and commas are tokens
     even when on separate lines, and quoted strings may contain either:

     ```text
     Sidecar = {
       Source = {
         Items = {
           {
             Name = "Photo.tif",
             Settings = {
               Base = {
                 CropActive = true,
                 CropRect = { 0, 0, 1, 1 },
                 KeystoningHorizonActive = false,
               }
               ,
               Overrides = {
                 CropRect = {
                   0.1,
                   0.2,
                   0.5,
                   0.6,
                 }
                 ,
               },
             },
           },
         },
       },
     }
     ```

     Skip unrelated fields and blocks. Keep malformed structure or malformed effective
     crop data distinguishable from a valid document without the requested crop.
  4. Return `Ok(None)` for no matching item, no saved crop, effective
     `CropActive = false` or the full rect `{0, 0, 1, 1}`. Check structure first,
     then the first matching item's effective crop fields. An absent crop flag with
     no rect means no saved crop. An invalid crop flag, a non-full rect without a
     crop flag, or an active crop lacking a rect is malformed. An explicitly
     inactive crop needs no rect validation. Otherwise require exactly four finite
     numbers in 0–1, positive width and height, and right and bottom edges at most
     1 (the edge itself is allowed). For a valid non-full active crop, check the
     effective horizon flag. An absent or false flag gives zero, and an invalid
     flag gives an error. When true, require a finite `KeystoningHorizon` and
     preserve its sign and value. Ignore values shadowed by a valid override.
     The shell has the image dimensions needed to map angled corners back.
     W10-Q8 selects the first exact name match in file order. The expected
     original-first order in a real file with virtual copies is still a hand
     check. This task does not infer a different order from version fields.
  5. In `worker.rs`, add `Request::ReadEditorCrop { id, path }`,
     `MetadataWorker::read_editor_crop(&mut self, path: PathBuf) -> Result<RequestId, SubmitError>`
     (the standard library's two-parameter result), and
     `Event::EditorCropRead { id, path, result: std::result::Result<Option<EditorCrop>, String> }`.
     Follow the focus point's queued submission and normal non-write dispatch in
     both worker modes. In `handle`, run the Rust reader whether or not a metadata
     backend started. Update the worker module comment and the exhaustive test
     matches in the start-failure test and `id_of`.
  6. In `rawstride/src/metadata.rs`, add an arm in `MetadataCache::apply` that
     consumes `WorkerEvent::EditorCropRead` without doing anything, so the workspace
     compiles before T436. T435 does not submit a request from the shell.
- **Tests to add:**
  - Hand-written synthetic text with multiple items, a nested unrelated `Name`,
    unrelated keys and strings containing braces and escaped quotes. Match the first
    of two items with the same exact file name. Show that a base value survives when
    its key is absent from `Overrides` and another value is replaced. Exercise a
    multiline rect, a separator on its own line, trailing commas, and both LF
    and CRLF. A malformed base crop value replaced by a valid override is ignored.
  - Missing sibling and nonmatching item, inactive crop, full-frame rect, and a
    crop ending exactly at the boundary. An active horizon keeps a signed angle,
    and an inactive horizon gives zero.
  - Broken nesting, malformed effective flags, wrong rect arity or type,
    non-finite/out-of-range values, zero
    width or height, overrun on either axis, active crop without a rect, and active
    horizon without a usable angle. A valid UTF-8 sibling found using a Unicode
    file name with spaces and an extension such as `.tif`, a sibling containing
    invalid UTF-8, and a directory at the sibling path (read error).
  - In `worker.rs`, use `start_without_exiftool` to show that queued requests still
    reply with the submitted id and path and distinguish a crop, an absent crop
    and a malformed file. Check that the input files' bytes are unchanged.
- **Not in this task:** requesting, keeping or drawing the crop in the shell
  (T436), W8 camera crops, and reading any other edit-file format.
- **Rules:** Follow `AGENTS.md`, `CLAUDE.md`, `docs/TESTING.md` and `docs/tasks/README.md`.
  Use synthetic `.dop` files only. No new dependencies. For Codex, leave
  `docs/test-inventory.md` to the reviewer (the owner's Codex exception to rule 12)
  and do not commit, add, stash, reset,
  checkout or create branches. On Windows run the first and any subsequent
  `check.ps1` outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`
  in that PowerShell process. Record this and the check's reported state in the log.
- **Done when:** `.\tools\check.ps1` is all OK, clippy has no code warnings, and
  the changes are limited to the named files. The hand check is after T436.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-04 | Blocked | Drafted. Waits for the cold read, the completed T436 draft and review of the chain. |
| 2026-12-04 | Blocked | Cold read: added the exact key names and synthetic layout, presence and validation order, and tests for separators, invalid flags and overrides. Clarified the Codex inventory exception. No additional code files identified. |
| 2026-12-04 | Blocked | Chain review: T435's event has a placeholder consumer until T436. The shell caps outstanding reads at two even across invalidation, rejects stale replies and keeps failures local to one displayed path. The chain only reads, so no undo applies. Added the original-first ordering check and a held-side transition case to the hand check. |
| 2026-12-04 | Open | Opened after both cold reads and the chain review. |
