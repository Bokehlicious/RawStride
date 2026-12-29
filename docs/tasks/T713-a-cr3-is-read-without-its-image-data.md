# T713. A CR3's metadata is read without its image data — Blocked

- **Why:** the owner, 2026-12-29, after a user's report that M took about 15 seconds in a folder with 2000 CR3. Measured on three real CR3 (public samples, ExifTool 13.64): the window's read goes through 23 of 37 MB, and 3 MB with ExifTool's option `-fast`. The catalog reads each CR3 of a folder in the same way, about 45 GB for 2000 files, and can keep the disk busy meanwhile.
  That this is the cause in the user's case is likely, not proven.
- **The user notices:** the metadata window, the info panel with its camera data, the filter and the catalog's first reading are faster for CR3, most on a hard disk. The values are the same.
- **What must never happen:** a value that is read from a file today is not read any more (owner: no information already in the metadata may be lost). An XMP written on the ground of a read that missed something.
- **Crate:** `rawstride-metadata`. **Files:** a new `cr3_layout.rs`, `lib.rs` (the module line), `read.rs`, `camera_data.rs`, `docs/test-inventory.md`, `docs/analyses/2026-12-02-exiftool-calls.md` (C2, C4, C8).
- **What:**
  1. **`cr3_layout::ends_with_image_data(path)`** opens a `.cr3` and goes through its top-level boxes by their headers alone (ISO base media format: a 32-bit size and a type; size 1 = a 64-bit size follows; size 0 = to the end of the file). True only when the first box is `ftyp`, there is an `mdat`, and nothing but `free` or `skip` boxes comes after it, up to exactly the end of the file.
     Anything else is false: a box that is too small or reaches past the end, more than 64 boxes, an error, another extension. In all three samples, and in two written by ExifTool with a longer XMP, `mdat` is last.
  2. **`-fast` is sent only for a CR3 where that is true.** All others are read as today.
  3. **The reads:** `read_metadata_objects` and with it every read of one image (the window, the panel, the read before a write), `read_batch` for images (the filter, the positions, the catalog) and `read_camera_data`. Sidecars are never read with `-fast`.
  4. **A batch with both kinds** is two ExifTool calls, one with `-fast` and one without, joined to one answer. A batch of one kind is one call, as today. A call that fails fails its own images only.
- **Not changed:** the reads that check a write (`verify.rs`), the writes, the folder's stars (a CR3's come from its sidecar), the focus point (not read from CR3), what is read and how it is shown.
- **Accepted:** a CR3 with something after its image data is as slow as today. The ORF of the same report is not explained by this: 3 MB of 14–21 MB are read either way.
- **Edge cases:** an empty file, 7 bytes, a file cut off in `mdat`; `mdat` with a 64-bit size and with size 0; `free` after `mdat`; a `uuid` after `mdat`; two `mdat`; `.CR3` in upper case; a JPEG named `.cr3`; a file that is gone or locked; a batch with CR3 and JPEG, with only slow CR3, and with the same file twice.
- **Tests to add:** the layout on made-up bytes, each edge case; the arguments sent for each kind; with ExifTool, a made-up CR3 with its XMP before `mdat` and one with it after: both give the XMP; a mixed batch gives the same as the images read one at a time.
  A test that is run only when `PW_TESTDATA` is set reads each CR3 there in both ways and compares every tag, for the owner's own files.
- **Rules:** `AGENTS.md` §3, §4 (the box layout from the ISO format only; nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency, no RAW file in the repository. The branch is `fix/cr3-read-without-image-data`, after T712.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file. The owner's CR3 are compared later, at the PC.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code and the measurement. Waits for its cold read |
