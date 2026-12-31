# ADR 0032: Replacing ExifTool with Rust code

- Status: **accepted by the owner, 2026-12-03**, except Q-E6's list (before H5) and Q-E10
  (before H3); see the decisions below. Each step in §4 becomes its own task chain, with its own
  approval and commit; H1–H9 are placed in `plans/adr-0018-0025-steps.md` (orders 10a and 11b).
  Before that **proposed** (the owner's idea, 2026-11-30).
- **Decided by the owner, 2026-12-01** (the rest stays proposed): **H0 (the survey) comes** after
  ADR 0034 Z1 and before ADR 0029 P1 (step plan, order 6b). It changes no code. H1–H9 wait for
  the owner's decision on its result.
- **Added at the owner's request, 2026-12-02** (proposals, not decided): Q-E10 is decided before
  H3; Q-E15 (limits and panics in the Rust reader); the support list of ADR 0033 Q-R15 also covers
  the reading here.
- **Added by the reviewer, 2026-12-03, at the owner's request:** H0's findings
  (`docs/analyses/2026-12-02-exiftool-calls.md`, T404): its corrections (§8 of the analysis) in
  "Related", §1, §2, §3, Q-E2, Q-E4, Q-E8, Q-E12 and Q-E15, each marked "H0 found (2026-12-02)";
  its proposals (§6 the seam and the split of H1, §7 what this ADR leaves open) in §4, Q-E2 and §6.
  They are findings and proposals, not decisions.
- **Decided by the owner, 2026-12-03** (the rest stays proposed):
  - **As proposed:** Q-E1; Q-E2 (the seam where H0 found it: the `ExifTool` methods the worker,
    its pool and the import use); Q-E3; Q-E4 (the `quick-xml` crate itself is approved when H2 is
    written, after its licence check; a sidecar keeps the safe write's path); Q-E5; Q-E7; Q-E8;
    Q-E9; Q-E12; Q-E13; Q-E14; Q-E15 (its point (2) also covers the reads on the worker's own
    process).
  - **Q-E11:** one release in which both backends run (the new one writes, ExifTool checks), with
    a way back; its length and ExifTool's removal are decided at H9.
  - **Q-E6:** (b), a curated list in Rust. The camera data on it are named by the owner (open);
    ADR 0023 is then amended.
  - **H0's proposals (§4), all approved:** H1 as six tasks, H1a–H1f; the inner seam (writer and
    verifier) settled when H2 is written; the template files a step of their own after H2 and H3;
    the embedded XMP packet and the IIM block read at the start of H6 and H7, not in H3; a
    sidecar written by Rust is checked by ExifTool during the trial (Q-E11); the Rust reader gives
    ExifTool's value forms, so `read.rs`, `vocabulary.rs` and `validate.rs` keep theirs; the
    "ExifTool is missing / too old" message is decided at H5 or H9.
  - **The focus point (with ADR 0027 W9-Q1):** W9a (Sony) is done; the other makers are not a
    priority. W9b–W9f (Panasonic, Fujifilm, Olympus/OM System, Canon, Ricoh) are no longer steps
    of ADR 0027 but part of H4, written in Rust from the start. H4 also moves W9a's read to Rust.
    If the owner misses Panasonic's focus point before H4, the owner moves it forward.
  - **The place in the step plan:** H1 in order 10a, after ADR 0029 and before ADR 0030, so the
    catalog reads and writes through the seam; H2–H9 in order 11b, after ADR 0030 and
    ADR 0028 and before ADR 0021 and ADR 0025. The template files are step **H3b**, after H3.
    **Changed by the owner, 2026-12-30:** H2, H3 and H3b now come before ADR 0030 K10d; the rest keep their place.
  - **Still open, decided later:** Q-E6's list (before H5) and Q-E10 (before H3).
- **Decided by the owner, 2026-12-03, before H1's tasks were written:** H1's questions Q-E16–Q-E22
  (§5.1), all as proposed. H1 is the chain T425–T430 (H1a–H1f).
- **H1 done, 2026-12-04:** T425–T430 done; the owner's hand check (Q-E22) passed (§4).
- **H2 prepared before its turn, 2026-12-23** (the owner's wish; H2 still comes after ADR 0028 L7): Q-E23–Q-E32
  decided by the owner (§5.2). The chain is in `docs/tasks/plans/h2-chain.md`.
- Date: 2026-11-30
- Related:
  - ADR 0001 (technology stack: ExifTool as an external process) and ADR 0002 §2.5 (ExifTool is
    shipped with RawStride): both would change in part when this ADR is accepted;
  - ADR 0003 (the survey of Exif crates: `kamadak-exif`, `nom-exif` and `little_exif` were surveyed and found
    not to cover RAW files);
  - ADR 0004 (ratings and labels: sidecar for RAW, embedded for DNG, JPEG and TIFF);
  - ADR 0005 (ingest) and `pw-ingest`: the capture time is read without ExifTool, the template
    is written with it (**H0 found (2026-12-02):** by `pw-loupe`'s `import_worker.rs`, not by
    `pw-ingest`, which depends only on `pw-raw` and never starts ExifTool);
  - ADR 0007 (metadata per IPTC): §9 (the safe write), §9.6 and §9.7 (speed, four ExifTool
    processes, ExifTool 13.64 or newer); the rules for XMP lists, qualifiers and Lang Alt that a
    Rust writer must keep;
  - ADR 0023 (all camera data in the inspector): the one use that no Rust crate replaces (Q-E6);
  - ADR 0027 §4.8 (the focus point: W9a Sony is read in `pw-metadata`; W9b–W9f are other makers);
  - ADR 0033 (replacing LibRaw) and ADR 0034 (platforms and the interface): the reasons beyond
    this ADR, Linux (ADR 0034); an Android version is a backlog item;
  - [clean-room.md](../clean-room.md): the functions are described from RawStride's own needs and
    from public file-format specifications.

## 1. Context

- RawStride starts ExifTool as a separate program (`-stay_open`, four processes for writes since
  T268) for **reading** a file's metadata, for **writing** metadata (sidecars, and embedded in
  DNG, JPEG and TIFF), for the **safe write's** checks (ADR 0007 §9: full listings and
  `ImageDataHash`), for the import's **template**, and for the **all camera data** listing
  (ADR 0023). `pw-metadata`, `pw-ingest` and `pw-loupe` call it; `pw-imagecheck`'s tests too.
  **H0 found (2026-12-02):**
  - `pw-ingest` does not call it; `pw-metadata` and `pw-loupe` do.
  - The worker keeps one process of its own for reads besides its pool of four for writes; an
    import with a template has a pool of four of its own, and the template thread one: up to
    **10** processes at once.
  - The uses also include the focus point read, a folder's values (ratings, labels, XMP
    orientation and capture time), the filter's batch read, the orientation read before a
    rotation, the capture-time correction (ADR 0020 C3), the template files (with `-config`) and
    the version check.
  - Besides `pw-imagecheck`'s tests, `pw-imagecheck`'s four examples, `pw-metadata`'s example,
    24 tests in `pw-metadata/src/worker.rs` and 12 in `pw-loupe` need ExifTool (the analysis,
    point 5).
- Parts of the reading are already Rust: `pw-raw` reads TIFF and RAF structures and the capture
  time, `pw-metadata` has its own IIM reader (`iim.rs`), dates and properties. **H0 found
  (2026-12-02):** the IIM reader is `iim_read.rs` (`parse_block`, `iim_values`), `iim.rs` holds
  the encodings; the IIM block itself and its checksum (`CurrentIPTCDigest`) still come from
  ExifTool.
- The owner's reasons (2026-11-30): ExifTool needs Perl and is shipped as a separate program
  (ADR 0002 §2.5), which makes a Linux package larger (and would not carry to a possible Android version); one program
  in pure Rust is easier to build, test and ship; **and**, as the owner understood it, the program
  would become faster. The last point is only partly true (§2.2).

## 2. What the measurements say

#### 2.1 Where ExifTool is hard to replace

| Use | Replaceable in Rust? |
|---|---|
| Sidecar XMP read and write (ADR 0004, ADR 0007) | Yes: XML, with the rules of ADR 0007 |
| Capture time, camera, lens, exposure, GPS | Yes, with `pw-raw`'s own readers (the `kamadak-exif` crate reads only IFD0 and IFD1, ADR 0003) |
| Focus point per maker (ADR 0027 W9) | Yes, one small parser per maker |
| IPTC-IIM and XMP **embedded** in JPEG, TIFF and DNG | Yes, but it is the riskiest part: the file's own bytes are changed |
| The safe write's checks (`ImageDataHash`, a full listing before and after) | Needs RawStride's own hash of the image data per format. **H0 found (2026-12-02):** the checks also use the file type by content (`File:FileType`, ADR 0007 §9.1 point 1), `-validate`'s counts, `ExifTool:Error`, the copy's `CurrentIPTCDigest` (Q21) and the write's summary and warning lines (`HARMLESS_WRITE_WARNINGS`); a sidecar's write is checked by the same listing |
| **All camera data** (ADR 0023: every tag of every maker, with names and values) | **No crate does this.** ExifTool's tag tables are the product of many years of work |

#### 2.2 Speed

`docs/analyses/2026-11-21-metadata-write-time.md` and ADR 0007 §9.6: the time of one embedded
write is **not** ExifTool's start (the processes are kept running). It is the safe write itself: a
complete copy of the file, then three readings with a SHA-256 of the image data. With four
processes a batch of 27 images was written 3.5 times as fast as with one (T267). A RAW with a
sidecar costs about 0.06 s. A Rust writer that makes the same copy and the same checks takes about
as long; the gain comes only from a **cheaper way to prove the same thing** (§5, Q-E8), or from
threads inside one process. Import speed is its own backlog item and is not part of this ADR.
**H0 found (2026-12-02):** every write also starts with a read (and a second one for a RAW, or the
orientation read before a rotation): an embedded write is 5 ExifTool calls, a RAW's sidecar write
6.

## 3. The proposal

Replace ExifTool step by step, **one use at a time**, behind one interface, so that RawStride
works after every step and the old code is the reference until the last step. ExifTool stays in
the **test suite** (and for the optional all-camera-data window, Q-E6), not in the package, only
when every step before is done and hand-checked.

1. **Facit first.** A set of golden files and a `MetadataBackend` trait around today's ExifTool
   code (the metadata worker's requests, not each ExifTool argument). Every later step is run
   against the same tests with both backends.
2. **XMP sidecars in Rust** (read and write). The smallest write, and the one a Linux
   or a later Android version needs most.
3. **Reading in Rust:** the standard tags from `pw-raw`'s own readers, then the focus point per
   maker.
4. **Embedded writing:** the IIM writer, JPEG, then TIFF and DNG, with a verification of RawStride's
   own (the image data's hash before and after).
5. **Removal:** ExifTool leaves the package, `third_party/`, `tools/package-dist.ps1`, the
   installer and the notices (ADR 0002 §2.5), after a period in which both backends have run side
   by side. **H0 found (2026-12-02):** the installer (`package-msi.ps1`, `RawStride.wxs`) does
   not name ExifTool and needs no change of its own. The list lacks `exiftool_program()` (the
   program folder's `exiftool.exe`), `tools/third-party-notices.ps1` (`$exifToolVersion`),
   `THIRD-PARTY-NOTICES.txt` and `package-dist.ps1`'s expected top level; `ci.yml`'s pinned
   ExifTool stays while the tests use it; `third_party/` holds only its `README.md` row.

## 4. Steps (proposed)

| # | Step | Result |
|---|---|---|
| H0 | A survey: every ExifTool call (its arguments, its answer, who reads it), in a document | No code; the list the trait is made from |
| H1 | Golden files and `MetadataBackend` around ExifTool | Same behaviour, a seam; done (T425–T430), hand-checked and approved by the owner on 2026-12-04 (Q-E22's five points; `latency.ps1` median 5.7 ms, every step seen) |
| H2 | XMP sidecar write in Rust (a round-trip XML engine), atomic write | Sidecars without ExifTool |
| H3 | XMP sidecar and standard-tag read in Rust | Read without ExifTool for the usual cases |
| H3b | The template files on H2's and H3's XMP engine (owner, 2026-12-03; H0's proposal below) | Templates without the Perl config |
| H4 | Focus point per maker: W9a's read (Sony) moved to Rust, and Panasonic, Fujifilm, Olympus/OM System, Canon and Ricoh (formerly ADR 0027 W9b–W9f) made in Rust (owner, 2026-12-03) | Same results as ExifTool, kept by tests |
| H5 | The all-camera-data decision (Q-E6) carried out | Either a curated list in Rust, or ExifTool optional |
| H6 | IIM writer and embedded JPEG | JPEG without ExifTool |
| H7 | Embedded TIFF and DNG | TIFF and DNG without ExifTool |
| H8 | The safe write's verification without ExifTool | `ImageDataHash` of RawStride's own |
| H9 | A trial period with both; then ExifTool removed from the package | Smaller package, no Perl |

**For H0 to settle (the reviewer, 2026-12-01; not decided):** the template files
(`template_file.rs` and `template_io.rs` read and save them with ExifTool and `-config`) belong to
none of H1–H9; H0 proposes where. H0 also lists the tests and the measuring examples that need
ExifTool, since it stays in the test suite. H1 touches `worker.rs` and `import_worker.rs`, the
largest users, so it is a chain, not one task.

**H0 found (2026-12-02; proposals, not decided):**

- **H1's files:** `import_worker.rs` sends no command itself; it starts processes and pools and
  calls `apply_template_file_safely`. The commands are in `read.rs`, `lib.rs`, `edit.rs`,
  `safe_write.rs`, `verify.rs`, `camera_data.rs`, `focus_point.rs` and `template_file.rs`; H1 also
  touches `write_pool.rs`, `template_io.rs` (if the templates move behind the seam) and `main.rs`.
- **H1 as a chain of six tasks, one layer each:** H1a the golden files (a script and a test file
  in `pw-metadata/tests/`, no product code); H1b the trait (`pw-metadata/src/backend.rs` and its
  implementation for `ExifTool`, no caller changed); H1c the pool (`write_pool.rs`: `Job<T>` and
  `JobAnswer::TooOld` name ExifTool today); H1d the worker (`worker.rs`); H1e the import
  (`pw-loupe/src/import_worker.rs`, with the broken single process found by H0); H1f the shell
  (`main.rs`, and `shell_text.rs` if the "missing / too old" message becomes the backend's).
- **An inner seam in the safe write:** the listing before, the copy's write and the image-data
  hash as a "writer" and a "verifier", since H2, H6 and H7 replace the write per format while H8
  replaces the checks, and Q-E11's trial (the new code writes, ExifTool checks) needs exactly
  that split. Settled when H2 is written.
- **The template files:** a step of their own **after H2 and H3**, using their XMP engine. A
  template file is a plain XMP file written and read as a sidecar is, plus `rawstride:AddTo` and
  the rename from `.saving`; with a Rust engine the Perl config, `-config`, the short path and
  the separate ExifTool process go, the template thread stays. It touches no original, so it
  could be the engine's first user.
- **H3's reads:** H3 also names the orientation read and a folder's values; and either H3 names
  the embedded XMP packet and the IIM block (with its checksum) inside JPEG, TIFF and DNG, or H6
  and H7 each start with the reader of their format.
- **H2's check:** H2 says whether a sidecar written by Rust is checked by ExifTool (Q-E11's
  trial) or by H3's Rust reader; H8 is worded for the image data only.
- **The version and the "ExifTool is missing / too old" message** (the D9 refusal included) fit
  no step before H9; a decision is needed on what the user is told when only part of the work
  still needs ExifTool (for example only All Camera Data, Q-E6 (a)).
- **ExifTool's value forms** (dates, `True`/`False`, the PLUS vocabulary codes without their URI
  prefix, the Lang Alt keys) are what `read.rs`, `vocabulary.rs` and `validate.rs` expect: a Rust
  reader either gives the same forms or those modules change; H3 says which.
- **The tests and tools that need ExifTool** are listed in the analysis, point 5; they keep it.
  `tools/raw-preview-survey.ps1` and `tools/preview-bench` are developer tools that keep ExifTool
  and fit no step.

Order and the number of tasks are proposals (about 15–18 tasks in all); the order inside H2–H8 is
the owner's.

## 5. Questions

Decided by the owner on 2026-12-03, every row as proposed except Q-E6 ((b) chosen, its list
open), Q-E10 (open, before H3) and Q-E11 (its length at H9); see the header.

| # | Question | Proposal |
|---|---|---|
| Q-E1 | **Order:** read first or write first? | H1–H3 first (sidecars), embedded writing last (H6–H8). Sidecars are small, easy to test and the smallest write |
| Q-E2 | **The seam:** a trait at the metadata worker's request level, or at each ExifTool call? | The worker's requests (`pw-metadata::worker`), not the arguments. Edge: `pw-ingest` and `pw-loupe` also start ExifTool themselves (`import_worker`, `template_io`); H0 lists them, and they move behind the same trait. **H0 found (2026-12-02):** only `pw-loupe` does, not `pw-ingest`. The existing `MetadataSubmit` in `pw-loupe` fakes the whole worker, so it cannot put two backends behind one worker; the seam is one level lower, the `ExifTool` methods the worker, its pool and the import use, one instance per process: a factory and the version check, `read_folder_values`, `read_metadata`, `read_metadata_many`, `read_focus_point`, `read_camera_data`, and the five safe writes (rating, orientation, capture time, edits, template). Not covered by it: the template thread, the version shown to the user, `exiftool_program()` and `-config`, the tests' own calls, the tools and packaging (§4) |
| Q-E3 | **Golden files:** which files? | Small **synthetic** files made by a script (a public repository must not hold the owner's photos); compared by **content** (the listing's tags and values), never byte for byte, since ExifTool writes a version and times. Real files stay in `PW_TESTDATA` tests as today |
| Q-E4 | **The XML engine for XMP:** the `quick-xml` crate (a new dependency, MIT) or own code? | `quick-xml`, subject to the owner's approval and the licence check (AGENTS §3 and §8). Edges: UTF-8 with or without a BOM and UTF-16 sidecars; an `xpacket` wrapper and its padding; foreign nodes, prefixes and `rdf:about` kept as they are; the rules of ADR 0007 (a list with a qualifier is not written, Lang Alt keeps other languages); an atomic write (`.xmp.tmp` then rename) that keeps the sidecar's name case. **H0 found (2026-12-02):** a sidecar is written today by the whole safe write (journal entry, `<name>.pwtmp-<hex>.xmp`, `ReplaceFileW` with a `.pwbak-` backup, a final check); a `.xmp.tmp` and a rename would be a weaker path and a name the journal's recovery does not know, so H2 keeps the safe write's path |
| Q-E5 | **Standard-tag reading:** `kamadak-exif`, or `pw-raw`'s own readers? | `pw-raw`'s own, extended. `kamadak-exif` reads only IFD0 and IFD1 and does not know SubIFDs or RW2 (ADR 0003); it could serve JPEG and TIFF only, but two readers are worse than one |
| Q-E6 | **All camera data (ADR 0023):** what happens to it? | **The owner (2026-11-30) uses only a small part of the camera data and does not need all of it; the lean is (b).** The three choices: (a) ExifTool stays as an optional extra (found on `PATH` or shipped separately) used only by this window; (b) a curated list of the tags RawStride knows, per maker, in Rust; (c) the window is dropped. Without (a) ExifTool can leave completely; with (a) it cannot, and Android and Linux get the shorter list. **Before (b):** the owner names the camera data they actually look at, and ADR 0023 (accepted 2026-11-17) is amended, not silently shortened |
| Q-E7 | **Focus point:** one parser per maker, kept to the tags needed (Sony, Panasonic, Fujifilm, Olympus/OM, Canon, Ricoh)? | Yes, as ADR 0027 W9 plans; each parser is checked against ExifTool's answer on the owner's files before ExifTool is dropped. Edge: Sony's maker note can be enciphered in parts; only the plain tags are read |
| Q-E8 | **Embedded writing:** how, and is the safe write of ADR 0007 §9 kept? | JPEG: segment edits (`img-parts` is a candidate, a new dependency), an IIM builder of our own (the IPTC checksum included). TIFF and DNG: write the new XMP and IPTC data at the end of the file and move only the IFD that points to it, so that image data and maker notes are not touched; the file grows at each write. Edges: BigTIFF; DNG's embedded preview offsets (ADR 0004 measured that a rewrite can move them; **H0 found (2026-12-02):** ADR 0004 has no numbered sections, the measurement is in "Decision", point 3); an IFD without room for one more entry; a Photoshop block with a checksum (ADR 0007 §9.7); XMP over 64 kB in a JPEG (extended XMP). **The safe write is kept** (temporary copy, verify, atomic replace, journal), but the verification can no longer use ExifTool's hash (Q-E9) |
| Q-E9 | **Verification without ExifTool:** how is "the image data is unchanged" proved? | A SHA-256 of the image data of RawStride's own per format (JPEG scan data, TIFF and DNG strips and tiles), taken before and after, plus the structural re-read by the new reader. ExifTool remains in the **test** suite as an independent check (`-validate`, a full listing compared) |
| Q-E10 | **Fuzzing** (`cargo-fuzz`, nightly Rust) | Only with the owner's approval of the tool (AGENTS §3: no toolchain without approval); until then property tests and the damaged files of `pw-imagecheck`. **When (added 2026-12-02):** the owner decides before H3, the first step in which RawStride's own code reads what ExifTool reads today, so that the readers are fuzzed from the start and not afterwards |
| Q-E11 | **The trial period** before ExifTool leaves the package | One release in which both backends run (the new one writes, ExifTool checks), and a setting or a hidden switch to go back; the owner decides its length and when ExifTool is removed |
| Q-E12 | **Formats:** which files does RawStride write metadata to today? | The same ones and no new ones: sidecar for RAW, embedded for DNG, JPEG and TIFF (ADR 0004). A new format is its own decision. **H0 found (2026-12-02):** RawStride also writes template files (plain XMP), a fifth kind of file (§4) |
| Q-E13 | **Speed:** is it a goal of this ADR? | **No.** It is a backlog item of its own (the import's speed); this ADR only keeps it possible (threads in one process instead of four ExifTool processes) |
| Q-E14 | **The text of the documents:** ADR 0001, ADR 0002 §2.5, ADR 0007 §9 and the notices change when each step is done, by the reviewer | Yes, at each step's Done |
| Q-E15 | **A damaged or hostile file** (added 2026-12-02): today ExifTool reads it in a process of its own, so a crash there does not stop RawStride. What replaces that isolation? | (1) **Limits** checked before any allocation or loop: the number of IFD entries, an IFD chain that loops (each offset visited once), a maker note's or an XMP packet's size, and the depth of nested XML; a file over a limit is read as far as it is sound, with a warning. (2) **A panic is caught** where the reader is called (as `write_pool.rs` does today), although AGENTS §3 still forbids panic paths. (3) Fuzzing as Q-E10. The same for the writers (H6–H8): a file the reader refuses is never written to. **H0 found (2026-12-02):** the isolation holds for the worker, the pools and the template thread, which drop a broken process and start a new one; not for the import's single process, which is never replaced (the app does not use that path today: it uses four). Only the pool's jobs (the writes) are under `catch_unwind`; the reads on the worker's own process are not, so a panic in a Rust reader there would end the worker thread unless (2) also covers it |

### 5.1 H1's questions

Proposed by the reviewer and decided by the owner on 2026-12-03, every row as proposed. In every
case of the README's edge-case rule (one image or a batch, the import, a file without the value,
a write that fails halfway, a value read or typed, what the user sees) H1 changes nothing: the
behaviour stays as it is, and the golden files are what shows it.

| # | Question | Decision |
|---|---|---|
| Q-E16 | **The golden files:** committed, or made by the tests at each run? | **Committed**, in `crates/pw-metadata/tests/golden/`: small synthetic files made once by a script (an example program run by hand), under 100 kB in all: a JPEG, a TIFF, a DNG, a stand-in RAW with its sidecar, a stand-in RAW without one, and a JPEG without any metadata. No photo of the owner's and no personal data. The Rust code of later steps is then checked on the same bytes, without ExifTool |
| Q-E17 | **What is compared** | What RawStride gets back through the seam: the values of a read (the metadata window's values, rating, label, orientation, capture time) and a write's report and notices; after each write also a listing of the file's tags, without times, ExifTool's version and other values that change from run to run. The expected answers are text files next to the golden files; the test writes them anew only in an update mode, and the reviewer reviews every change to them. A failed write is compared by the kind of its error and by the file being unchanged, not by the error's text |
| Q-E18 | **What is covered** | Every read and the five writes of the seam (Q-E2), on each format where they apply; a file without metadata; a batch (all golden files in one read); a write that fails (a read-only file); values typed in and read back. The focus point needs a Sony maker note, which cannot be made synthetically: it is covered by an ignored test on the owner's Sony file in `PW_TESTDATA`, and only its expected answer is committed |
| Q-E19 | **Where the golden tests run** | In every `.\tools\check.ps1` and in CI (both have ExifTool); the focus point's test only in the ignored run |
| Q-E20 | **The import's single ExifTool process,** never replaced once broken (H0; `known-limits.md`, "ExifTool leftovers", item (1)) | **H1e fixes it** as the metadata worker does: a broken process is dropped after its write and the next write starts a new one. The app uses four processes, so the user sees no change; the item leaves `known-limits.md` at H1e's Done |
| Q-E21 | **What stays outside H1** | The template thread (H3b), the "ExifTool is missing / too old" window and its texts and the version shown (H5 or H9), the caught panic of a read (Q-E15 point (2), when Rust reads), the tests' own ExifTool calls, the tools and packaging. No `CHANGELOG.md` line |
| Q-E22 | **The hand check** | One short hand check after the whole of H1 (after H1f), on copies: a rating, a rotation, an edit in the metadata window, a capture-time correction and an import with a template; and one `latency.ps1` run, since the write path is touched. H1f is dropped, with a log note, if `main.rs` needs no change |

### 5.2 H2's questions

Decided by the owner, 2026-12-23, every row as proposed; Q-E31 and Q-E32 were raised by the chain review. Q-E33 was added 2026-12-25 and decided by the owner 2026-12-30. Q-E34–Q-E37 were decided by the owner 2026-12-29, after T708's cold read, and Q-E38 and Q-E39 the same day, after T710's. Q-E40 was decided by the owner 2026-12-31.

| # | Question | Decision |
|---|---|---|
| Q-E23 | **The library that reads the XML** (Q-E4) | `quick-xml`, approved as a direct dependency of `rawstride-metadata`, in the version `rawstride-map` already uses (0.41.0, MIT; the licence checked for ADR 0028 L6-Q11) |
| Q-E24 | **ExifTool's check refuses RawStride's copy, or the sidecar is built in a way RawStride does not change itself** (with Q-E11) | ExifTool writes the sidecar instead, as today. A refused copy is shown with a line, so that the fault can be corrected; the sidecar is untouched until a checked copy replaces it. What happens without ExifTool is decided at H9 |
| Q-E25 | **Another program saves the sidecar while RawStride writes it.** Today the sidecar is not compared before the replace, so that change can be lost (found in `safe_write.rs`, 2026-12-23) | The sidecar is compared just before it is replaced. If it has changed, RawStride starts over once, from the new sidecar; if it happens again, nothing is saved and the user is told why. A moment between the comparison and the replace remains |
| Q-E26 | **The way back during the trial** (Q-E11: "a setting or a hidden switch") | A line in `settings.txt`, not shown in the program, removed when the trial ends. Its value is read in any letter case (owner, 2026-12-31, T731) |
| Q-E27 | **What else in the sidecar changes** | Nothing. Everything outside the changed properties stays byte for byte as the other program wrote it, its own name for the program that wrote the file (`x:xmptk`) included; a new sidecar names RawStride there. ExifTool rewrites the whole file in its own form today. `xmp:MetadataDate` is not set, as today |
| Q-E28 | **Lists whose items have qualifiers** (ADR 0007 §8), which RawStride's own writer could edit | Not in H2. They are shown and not written, as today; editing them stays in `backlog.md` |
| Q-E29 | **The owner's own sidecars as a test** | A test run by hand on the owner's computer reads the sidecars in the test folder, writes only to copies in a temporary folder, and lists where RawStride and ExifTool differ. Nothing from them comes into the repository |
| Q-E30 | **When users get it** | In the first release after the owner's hand check of H2, with ExifTool's check of every sidecar. ExifTool's removal is decided at H9, as before |
| Q-E31 | **Details another program saved in a place or a person, which RawStride does not know.** Today they are lost when that place or person is written, for example Location Created when a position is set (read in the code, 2026-12-23; not tried) | RawStride's own writer keeps them. Embedded metadata stays as today until H6 and H7; that goes to `known-limits.md`. A sidecar ExifTool writes instead (Q-E24) was to stay as today too; Q-E40 changed that |
| Q-E32 | **The moment that remains in Q-E25,** between the comparison and the replace | The backup, which is the file really replaced, is compared before it is deleted. If another program had changed it, it is kept beside the sidecar and the user is told its name |
| Q-E33 | **A detail another program saved in a place, a person or an artwork, when the user changes that entry** (with Q-E31; raised by T706) | **Decided by the owner, 2026-12-30: it is kept, with a notice and without a question.** (1) When a text in the entry is changed, what RawStride does not know in it stays. RawStride says so once, without stopping the user: which image, what was kept (for example "Venue: Umeå stadshus") and how to get rid of it. The same for one image, many images and templates; for many, one notice with a list of the images. (2) Removing the whole entry also removes what is unknown in it, and a new entry starts empty. (3) An unknown value never moves to another entry of a list. Where a whole list is replaced (many images, a template), an entry that is the same before and after, and is there only once, keeps its details. If an unknown detail cannot be tied to an entry for certain, that list is left as it is on that image, the other changes are saved, and the notice names the image. The cost: such an image gets the new place only when it is changed by itself. The same when the list in the file is no longer the one the metadata window read, because another program has saved the image since (owner, 2026-12-30). An entry whose texts are all emptied counts as removed (owner, 2026-12-30); a place whose map position alone is removed keeps what is unknown in it (owner, 2026-12-30). (4) How often it occurs is counted in the owner's own sidecars, by reading only; if it is common, a question to the user is considered again. Until H2 is done ExifTool writes structures and such details are lost, as today. (The answer of 2026-12-25, that the detail goes, was taken back the same day.) |
| Q-E34 | **A rating key and the other half of the rating.** A star key also writes the label shown, and a label key the stars, so what another program has saved since the folder was read is overwritten (found by T708's cold read) | A key writes only what it changes. Done before Q-E25's comparison (T709) |
| Q-E35 | **The sidecar disappears while RawStride writes it** (with Q-E25) | Nothing is saved and the user is told; no new sidecar is made in its place. The user presses again |
| Q-E36 | **RawStride ends in the middle of a sidecar's write** (with Q-E32): the next start deletes the backup when the sidecar is there | For a sidecar the backup is kept and named in the message at the next start. The cost is a file the user removes, at times one that holds nothing new |
| Q-E37 | **The texts of Q-E25, Q-E32 and Q-E35** | "another program was saving the file at the same time; nothing was saved", "another program removed the file while it was being saved; nothing was saved", and "saved, but another program changed the file at the same moment; its version is kept as [file name]" |
| Q-E38 | **The star and label filter when an image is read again after a collision** and no longer matches (Q-E25, T710) | The image stays and shows its new values; it leaves, and one that now matches comes, when the list is next made, for example at a star key or a change of the filter. The sort does not move it (ADR 0017 U14-Q5) |
| Q-E39 | **The undo of an X whose own write met another program's new stars** (T710) | The undo gives back the stars shown when X was pressed, not the other program's |
| Q-E40 | **ExifTool makes the write (Q-E24), and a changed place, person, artwork or Creator's Contact Info holds a detail RawStride does not know** (raised by T728; ExifTool writes the entry anew and the detail is lost) | **Decided by the owner, 2026-12-31: that property is left as it is, the other changes are saved, and the notice names the image and the property.** The cost, on such an image: the property can only be cleared as a whole, and the image's position cannot be set, by hand or from a track, when a place holds such a detail. Not for JPEG, TIFF and DNG, nor when `settings.txt` gives all writing to ExifTool (Q-E26) |

## 6. Risks and what is not decided

- **Damaged originals** are the one risk that cannot be taken back; therefore embedded writing is
  last, the safe write stays, and ExifTool is not removed before the trial period (Q-E11).
- **Maker-specific behaviour** that ExifTool hides (a tag that changes meaning between models) is
  found only on real files; the owner's own test images and the golden files cover the owner's
  cameras only.
- **An ExifTool-specific result** (a value's text, a date's format) may differ from RawStride's
  own; the places that show such text are listed in H0. **H0 found (2026-12-02):** the analysis,
  point 4, lists ExifTool's value forms that the code expects (§4, "ExifTool's value forms").
- **Not placed (H1–H9):** where in the plan they go is the owner's decision. The earliest sensible
  place is after the steps that are open now; it comes before any Linux build (ADR 0034 Z3).
