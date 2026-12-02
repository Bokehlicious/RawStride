# ADR 0032: Replacing ExifTool with Rust code

- Status: **proposed** (the owner's idea, 2026-11-30). Nothing is built or installed by
  this ADR; every question in §5 waits for the owner. When accepted, each step in §4 becomes its
  own task chain, with its own approval and commit. Only H0 is
  placed in `plans/adr-0018-0025-steps.md`; the owner places the rest (§6).
- **Decided by the owner, 2026-12-01** (the rest stays proposed): **H0 (the survey) comes** after
  ADR 0034 Z1 and before ADR 0029 P1 (step plan, order 6b). It changes no code. H1–H9 wait for
  the owner's decision on its result.
- **Added at the owner's request, 2026-12-02** (proposals, not decided): Q-E10 is decided before
  H3; Q-E15 (limits and panics in the Rust reader); the support list of ADR 0033 Q-R15 also covers
  the reading here.
- Date: 2026-11-30
- Related:
  - ADR 0001 (technology stack: ExifTool as an external process) and ADR 0002 §2.5 (ExifTool is
    shipped with RawStride): both would change in part when this ADR is accepted;
  - ADR 0003 (the survey of Exif crates: `kamadak-exif`, `nom-exif` and `little_exif` were surveyed and found
    not to cover RAW files);
  - ADR 0004 (ratings and labels: sidecar for RAW, embedded for DNG, JPEG and TIFF);
  - ADR 0005 (ingest) and `pw-ingest`: the capture time is read without ExifTool, the template
    is written with it;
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
- Parts of the reading are already Rust: `pw-raw` reads TIFF and RAF structures and the capture
  time, `pw-metadata` has its own IIM reader (`iim.rs`), dates and properties.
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
| The safe write's checks (`ImageDataHash`, a full listing before and after) | Needs RawStride's own hash of the image data per format |
| **All camera data** (ADR 0023: every tag of every maker, with names and values) | **No crate does this.** ExifTool's tag tables are the product of many years of work |

#### 2.2 Speed

`docs/analyses/2026-11-21-metadata-write-time.md` and ADR 0007 §9.6: the time of one embedded
write is **not** ExifTool's start (the processes are kept running). It is the safe write itself: a
complete copy of the file, then three readings with a SHA-256 of the image data. With four
processes a batch of 27 images was written 3.5 times as fast as with one (T267). A RAW with a
sidecar costs about 0.06 s. A Rust writer that makes the same copy and the same checks takes about
as long; the gain comes only from a **cheaper way to prove the same thing** (§5, Q-E8), or from
threads inside one process. Import speed is its own backlog item and is not part of this ADR.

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
   by side.

## 4. Steps (proposed)

| # | Step | Result |
|---|---|---|
| H0 | A survey: every ExifTool call (its arguments, its answer, who reads it), in a document | No code; the list the trait is made from |
| H1 | Golden files and `MetadataBackend` around ExifTool | Same behaviour, a seam |
| H2 | XMP sidecar write in Rust (a round-trip XML engine), atomic write | Sidecars without ExifTool |
| H3 | XMP sidecar and standard-tag read in Rust | Read without ExifTool for the usual cases |
| H4 | Focus point per maker (Sony first, as W9a; the rest as W9b–W9f) | Same results as ExifTool, kept by tests |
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

Order and the number of tasks are proposals (about 15–18 tasks in all); the order inside H2–H8 is
the owner's.

## 5. Questions

| # | Question | Proposal |
|---|---|---|
| Q-E1 | **Order:** read first or write first? | H1–H3 first (sidecars), embedded writing last (H6–H8). Sidecars are small, easy to test and the smallest write |
| Q-E2 | **The seam:** a trait at the metadata worker's request level, or at each ExifTool call? | The worker's requests (`pw-metadata::worker`), not the arguments. Edge: `pw-ingest` and `pw-loupe` also start ExifTool themselves (`import_worker`, `template_io`); H0 lists them, and they move behind the same trait |
| Q-E3 | **Golden files:** which files? | Small **synthetic** files made by a script (a public repository must not hold the owner's photos); compared by **content** (the listing's tags and values), never byte for byte, since ExifTool writes a version and times. Real files stay in `PW_TESTDATA` tests as today |
| Q-E4 | **The XML engine for XMP:** the `quick-xml` crate (a new dependency, MIT) or own code? | `quick-xml`, subject to the owner's approval and the licence check (AGENTS §3 and §8). Edges: UTF-8 with or without a BOM and UTF-16 sidecars; an `xpacket` wrapper and its padding; foreign nodes, prefixes and `rdf:about` kept as they are; the rules of ADR 0007 (a list with a qualifier is not written, Lang Alt keeps other languages); an atomic write (`.xmp.tmp` then rename) that keeps the sidecar's name case |
| Q-E5 | **Standard-tag reading:** `kamadak-exif`, or `pw-raw`'s own readers? | `pw-raw`'s own, extended. `kamadak-exif` reads only IFD0 and IFD1 and does not know SubIFDs or RW2 (ADR 0003); it could serve JPEG and TIFF only, but two readers are worse than one |
| Q-E6 | **All camera data (ADR 0023):** what happens to it? | **The owner (2026-11-30) uses only a small part of the camera data and does not need all of it; the lean is (b).** The three choices: (a) ExifTool stays as an optional extra (found on `PATH` or shipped separately) used only by this window; (b) a curated list of the tags RawStride knows, per maker, in Rust; (c) the window is dropped. Without (a) ExifTool can leave completely; with (a) it cannot, and Android and Linux get the shorter list. **Before (b):** the owner names the camera data they actually look at, and ADR 0023 (accepted 2026-11-17) is amended, not silently shortened |
| Q-E7 | **Focus point:** one parser per maker, kept to the tags needed (Sony, Panasonic, Fujifilm, Olympus/OM, Canon, Ricoh)? | Yes, as ADR 0027 W9 plans; each parser is checked against ExifTool's answer on the owner's files before ExifTool is dropped. Edge: Sony's maker note can be enciphered in parts; only the plain tags are read |
| Q-E8 | **Embedded writing:** how, and is the safe write of ADR 0007 §9 kept? | JPEG: segment edits (`img-parts` is a candidate, a new dependency), an IIM builder of our own (the IPTC checksum included). TIFF and DNG: write the new XMP and IPTC data at the end of the file and move only the IFD that points to it, so that image data and maker notes are not touched; the file grows at each write. Edges: BigTIFF; DNG's embedded preview offsets (ADR 0004 §3 measured that a rewrite can move them); an IFD without room for one more entry; a Photoshop block with a checksum (ADR 0007 §9.7); XMP over 64 kB in a JPEG (extended XMP). **The safe write is kept** (temporary copy, verify, atomic replace, journal), but the verification can no longer use ExifTool's hash (Q-E9) |
| Q-E9 | **Verification without ExifTool:** how is "the image data is unchanged" proved? | A SHA-256 of the image data of RawStride's own per format (JPEG scan data, TIFF and DNG strips and tiles), taken before and after, plus the structural re-read by the new reader. ExifTool remains in the **test** suite as an independent check (`-validate`, a full listing compared) |
| Q-E10 | **Fuzzing** (`cargo-fuzz`, nightly Rust) | Only with the owner's approval of the tool (AGENTS §3: no toolchain without approval); until then property tests and the damaged files of `pw-imagecheck`. **When (added 2026-12-02):** the owner decides before H3, the first step in which RawStride's own code reads what ExifTool reads today, so that the readers are fuzzed from the start and not afterwards |
| Q-E11 | **The trial period** before ExifTool leaves the package | One release in which both backends run (the new one writes, ExifTool checks), and a setting or a hidden switch to go back; the owner decides its length and when ExifTool is removed |
| Q-E12 | **Formats:** which files does RawStride write metadata to today? | The same ones and no new ones: sidecar for RAW, embedded for DNG, JPEG and TIFF (ADR 0004). A new format is its own decision |
| Q-E13 | **Speed:** is it a goal of this ADR? | **No.** It is a backlog item of its own (the import's speed); this ADR only keeps it possible (threads in one process instead of four ExifTool processes) |
| Q-E14 | **The text of the documents:** ADR 0001, ADR 0002 §2.5, ADR 0007 §9 and the notices change when each step is done, by the reviewer | Yes, at each step's Done |
| Q-E15 | **A damaged or hostile file** (added 2026-12-02): today ExifTool reads it in a process of its own, so a crash there does not stop RawStride. What replaces that isolation? | (1) **Limits** checked before any allocation or loop: the number of IFD entries, an IFD chain that loops (each offset visited once), a maker note's or an XMP packet's size, and the depth of nested XML; a file over a limit is read as far as it is sound, with a warning. (2) **A panic is caught** where the reader is called (as `write_pool.rs` does today), although AGENTS §3 still forbids panic paths. (3) Fuzzing as Q-E10. The same for the writers (H6–H8): a file the reader refuses is never written to |

## 6. Risks and what is not decided

- **Damaged originals** are the one risk that cannot be taken back; therefore embedded writing is
  last, the safe write stays, and ExifTool is not removed before the trial period (Q-E11).
- **Maker-specific behaviour** that ExifTool hides (a tag that changes meaning between models) is
  found only on real files; the owner's own test images and the golden files cover the owner's
  cameras only.
- **An ExifTool-specific result** (a value's text, a date's format) may differ from RawStride's
  own; the places that show such text are listed in H0.
- **Not placed (H1–H9):** where in the plan they go is the owner's decision. The earliest sensible
  place is after the steps that are open now; it comes before any Linux build (ADR 0034 Z3).
