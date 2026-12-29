# T713. A CR3's metadata is read without its image data — Open

- **Why:** the owner, 2026-12-29, after a user's report that M took about 15 seconds in a folder with 2000 CR3. Measured on three real CR3 (public samples, ExifTool 13.64): the window's read goes through 23 of 37 MB, and 3 MB with ExifTool's option `-fast`. The catalog reads each CR3 of a folder in the same way, about 45 GB for 2000 files, and can keep the disk busy meanwhile.
  For one image alone this saves well under a second, so it is not by itself the 15 seconds: the gain is in the catalog, the filter and a disk that is busy with them.
  With 13.64, `-fast` skips a scan of up to 20 MB from the start of `mdat` and still reads what comes after it. No value of the window differed in five real CR3 and about 20 made-up ones. The check in point 1 is a guard against other ExifTool versions, and against the one loss found: with an `mdat` of size 0, the camera data loses `MediaDataSize` and `AvgBitrate`.
- **The user notices:** the metadata window, the info panel with its camera data, the filter and the catalog's first reading are faster for CR3, most on a hard disk. The values are the same.
- **What must never happen:** a value that is read from a file today is not read any more (owner: no information already in the metadata may be lost). An XMP written on the ground of a read that missed something.
- **Crate:** `rawstride-metadata`. **Files:** a new `cr3_layout.rs`, `lib.rs` (the module line), `read.rs`, `camera_data.rs`, `tests/read.rs`, `tests/catalog_values.rs`, `tests/camera_data.rs`, `docs/test-inventory.md`, `docs/analyses/2026-12-02-exiftool-calls.md` (C2, C4, C8).
- **What:**
  1. **`cr3_layout::ends_with_image_data(path)`** opens a `.cr3` and goes through its top-level boxes by their headers alone (ISO base media format: a 32-bit size and a type; size 1 = a 64-bit size follows; size 0 = to the end of the file). True only when the first box is `ftyp` with the major brand `crx `, and the last box is the file's only `mdat`, with a stated size (32 or 64 bits, not 0) that ends exactly at the end of the file.
     Anything else is false: size 0 in any top-level box, a box after `mdat`, a box that is too small or reaches past the end, more than 64 boxes, an error, another extension.
  2. **`-fast` is sent only for a CR3 where that is true.** All others are read as today.
  3. **The reads:** `read_objects`, which all reads of one image go through (the window, the panel, the reads before a write); the images' call in `read_metadata_batch` (the filter, the positions, the times, the catalog), not the sidecars' call; and `read_camera_data`. Each file is checked once, after duplicates are removed.
  4. **A batch with both kinds** is two ExifTool calls, first the one without `-fast`, joined to one answer (objects and stderr lines). If either call fails, the whole image answer fails, as one failed call does today: the other's answer is not used, no second call is sent after a failed first one, and the sidecars are not read. The catalog needs that: it then reads each image alone, and would otherwise mark good files as unreadable. A batch of one kind is one call, as today.
- **Not changed:** the reads that check a write (`verify.rs`), the writes, the folder's stars (a CR3's come from its sidecar), the focus point (not read from CR3), what is read and how it is shown.
- **Accepted:** a CR3 with something after its image data is as slow as today. The ORF of the same report is not explained by this: 3 MB of 14–21 MB are read either way.
- **Edge cases:** an empty file, 7 bytes, a file cut off in `mdat`; `mdat` with a 64-bit size and with size 0; a `uuid` or `free` after `mdat`; two `mdat`; another major brand; `.CR3` in upper case; a JPEG named `.cr3`; a file that is gone or locked; a batch with CR3 and JPEG, with only slow CR3, and with the same file twice.
- **Tests to add:** the layout on made-up bytes, each edge case; the arguments sent for each kind. With ExifTool: a made-up CR3 with its XMP before `mdat` (`-fast` is sent) and one with it after (not sent), both give the XMP; one whose `mdat` has size 0 gives `MediaDataSize` in the camera data; a mixed batch gives the same as the images read one at a time; ExifTool ends in one of the two calls and `read_catalog_values` gives an outer error.
  An ignored test, as the others that need `PW_TESTDATA`, reads each CR3 there in both ways, compares every tag but `FileAccessDate`, warnings included, and fails if the folder has no CR3: for the owner's own files.
- **Rules:** `AGENTS.md` §3, §4 (the box layout from the ISO format only; nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency, no RAW file in the repository. The branch is `fix/cr3-read-without-image-data`, after T712.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file. The owner's CR3 are compared later, at the PC.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the code and the measurement. Waits for its cold read |
| 2026-12-29 | Open | Cold read: the idea holds. Corrected in the text: a failed call in a split batch (good files could be marked unreadable in the catalog), a stricter check, the one place for reads of one image, the test files, what the gain is. Nothing needs the owner. Beside the task: the catalog does not give way while the window waits, now in `known-limits.md` |
