# ADR 0030: A catalog across folders, for searching the whole archive

- Status: **accepted by the owner (2026-11-19):** every question answered as proposed (§5), and
  the new dependency `rusqlite` with the bundled SQLite approved (§3.2; the licence check against
  ADR 0002 is part of K1). Nothing is built or installed by this ADR. Step K0, the measurement on
  the owner's real archive, is done (2026-11-19, §6.1); each remaining step in §6 becomes its own
  task, with its own approval and commit.
- Date: 2026-11-19
- Related:
  - [architecture.md](../architecture.md): goal 3 ("the SQLite catalog is an index and cache, not
    the only copy"), goal 4 (lightweight, no background services), the empty crate `pw-catalog`
    and the open question "Catalog per volume or global" (K-Q1);
  - ADR 0017 §2.1 and U4-Q7 (the library's sections Folders, Favourites, Recent), §7.2's row "A
    catalogue across folders (`pw-catalog`)", which this ADR takes up;
  - ADR 0022 (filter on text and metadata): the fields, the search box and the "Filter…" window,
    which a catalog tab reuses (§3.6);
  - ADR 0007 (metadata per IPTC): the files and their XMP remain the truth; §9 (the safe write),
    after which the catalog is updated (§3.4);
  - ADR 0013 (ratings and labels), ADR 0018 (deleting), ADR 0021 (renaming and moving): the writes
    whose results the catalog must follow;
  - ADR 0026 (a folder that follows changes on disk): the watcher of open folders, not of the
    catalog roots (§3.4);
  - ADR 0011 §11 and `pw-thumbcache`: thumbnails in memory only; a disk cache is K-Q8;
  - ADR 0029 (editor profiles): split from this ADR on the owner's decision (2026-11-19); a hit
    list is sent to the editing program with ADR 0019's "Open in {name}";
  - ADR 0010 and `pw-ingest` (import): an import into a catalog root adds its files (§3.4);
  - ADR 0028 (positions; parked when this ADR was written, accepted 2026-11-21): the Map view over a catalog tab's hits (ADR 0028 L-Q19, 2026-12-13); a search by place radius is in `docs/tasks/backlog.md` (L-Q21);
  - ADR 0002 (licence `GPL-3.0-or-later`): the new dependency (§3.2);
  - [clean-room.md](../clean-room.md): the functions are described from RawStride's own needs.

## 1. Context

- RawStride works on **one folder per tab**. Everything it knows about an image is read from the
  file and its sidecar when the folder is opened, or later on demand (ADR 0022 §2.4).
- The owner's archive is about **250,000 images** on several disks, with keywords kept up to date.
  Keywords are flat (no hierarchy), and the owner's rule is that every keyword is written in lower
  case.
- The owner wants to **search the whole archive** (for example every image with the keyword
  `fiskgjuse`, rated 3 or more, from one country), cull the hits with RawStride's usual keys, and
  send them to the editing program (ADR 0019, ADR 0029).
- Today that needs another program, or opening folder after folder.

## 2. The principle: an index, not the truth

The catalog is an **index** of what lies on disk:

- The files and their XMP are the only truth. Every rating, label and metadata change is written to
  the file first, as today (ADR 0007, ADR 0013); the catalog follows afterwards.
- A lost or damaged catalog is rebuilt from the files with no loss. It holds nothing that exists
  nowhere else, unless K-Q7 decides otherwise for collections.
- The folder tabs never depend on the catalog. A user who never turns it on never touches SQLite.

Sketch (an illustration made in the discussion of 2026-11-19, not a drawing of RawStride's code;
the notes are in Swedish; blue is what exists, green new or extended, yellow the order of a write:
the file first, then the catalog):

![The parts of RawStride with a catalog](images/0030-catalog-architecture.png)

The sketch shows the idea of 2026-11-19; what was built differs in places and is decided in
§5.1–§5.7: for example the crates are named `rawstride-*`, the catalog's thumbnails lie in
`thumbnails.sqlite` beside the catalog (K-Q87), a catalog tab lists at most 10,000 hits rather than
fetching page by page (K-Q94), and there are no collections yet (K-Q7).

## 3. Decision

### 3.1 One global catalog

One catalog file for the whole program (K-Q1), kept on the program's data drive (C: on the dev
machine, architecture.md). Disks are entries in a `volumes` table, so a disk that is not connected
is still searchable; its images are shown as offline (§3.7).

### 3.2 Storage

- SQLite through `rusqlite` with the bundled SQLite (a new dependency, about +1–1.5 MB in the
  program; approved by the owner 2026-11-19, ADR 0002's licence check in K1). WAL, a single writer thread,
  readers as needed (architecture.md, `pw-catalog`).
- A capped page cache (16–64 MB). A hit list holds image ids only; the rows are fetched page by
  page as the contact sheet scrolls, so 100,000 hits cost little memory. [Not built: a catalog tab
  lists at most the 10,000 newest hits, K-Q59, K-Q94 (owner, 2026-12-08 and 2026-12-10); the
  page-by-page fetch comes back with K9, K-Q126 (owner, 2026-12-13), the hit list holding
  paths, stored compactly, rather than ids (owner, 2026-12-18, §5.8).]
- Estimated size for 250,000 images: 0.3–0.5 GB (unmeasured; K0). Measured 2026-12-05 (T454,
  250,000 made-up images, `--release`, warm disk cache): `catalog.sqlite` 0.20 GB, of which the
  search table 0.10 GB; every search's median at most 0.082 s (`a`, a scan of all images, 0.075 s).

### 3.3 What is kept (schema sketch)

| Table | Content |
|---|---|
| `volumes` | id, label, the volume's serial or GUID, the drive letter last seen, last seen |
| `roots` | the catalog roots the owner chose: volume, path from the volume's root |
| `folders` | volume, path relative to the volume's root |
| `images` | folder, file name, size, mtime, file type, rating, label, reject, capture time, camera, lens, … |
| `keywords`, `image_keywords` | each keyword once, and the link to its images |
| `iptc` | Title, Headline, Description, Person Shown, Creator, City, Country, Location (Sublocation), … |
| `search` | an FTS5 table (`trigram`) over the search box's ten fields (K-Q14, K-Q15, §5.1) |

Indexes on rating, capture time and keyword. A query is an FTS5 match intersected with the index
conditions. The fields are those of ADR 0022 §2.1, so one filter model serves both a folder tab
and a catalog tab.

### 3.4 Indexing and keeping up to date

- **Catalog roots** are chosen by the owner in Settings (K-Q2). Backup disks are left out; nothing
  is indexed that the owner did not choose.
- **The first index** reads every image of the roots through the metadata worker, with at most 1–2
  ExifTool processes, at low priority, pausable, and only while RawStride runs (no background
  service, architecture.md goal 4). The Exif values are read with `pw-raw`'s own fast read where
  it covers them, the ratings, labels and IPTC values with ExifTool in batches (as ADR 0022 §2.4).
  Measured by K0 (§6.1): listing the roots takes about 80 s; reading every image with ExifTool
  about 4–5 hours with the two HDDs read at the same time, bound by the disks. The Tasks list
  shows the progress with a Pause button, the status line a short form.
- **An import** (`pw-ingest`, ADR 0010) into a catalog root adds its files to the catalog when
  they are verified; the latest import is the library's "Last Import".
- **An open folder** inside a catalog root that ADR 0026 F2–F3 follow: the changes the watcher
  sees are also handed to the catalog. The catalog roots themselves are not watched (K-Q13).
- **Keeping up to date:** at start, and on "Update Catalog", each root is listed with every file's
  size and mtime; a file whose size or mtime changed, or which is new, is read again; a file gone
  is marked missing. A folder's mtime is not enough, since a file rewritten in place does not change
  it. A **full re-read** is a separate command, for changes the listing cannot see (K-Q4).
  No check runs in the background between them; a missing file is noticed when its image is shown
  or used (K-Q75, K-Q76; K-Q69's check every 15 minutes withdrawn by the owner, 2026-12-09).
- **RawStride's own writes** (ratings, labels, metadata, rename, move, delete) update the catalog
  through one shared hook after the safe write has answered, so the catalog never runs ahead of
  the file.
- **A drift check** compares the catalog with the files and reports the differences (a command,
  with a report; K-Q5).

### 3.5 Volumes

- A disk is recognised by its volume serial or GUID, at start and when a drive is connected; the
  drive letter is only remembered, never trusted.
- Known limits: formatting gives a new id; a cloned disk shares its id with the original; a network
  drive has none (K-Q3).
- Commands **"Locate Folder…"** (a folder moved within a volume) and **"This Volume Moved to…"**
  (a disk under a new id). A single file that has moved is only **suggested** (same name, size and
  capture time), never matched silently. [The suggestion is not in K6: moved to `backlog.md`,
  K-Q92.]
- FAT32 keeps mtime in local time to 2 seconds; the change check allows for it.

### 3.6 Searching

- A catalog search opens as a **tab**, like a folder, and the tab's contact sheet, preview, keys,
  rating, labels, marking and "Open in {name}" work as in a folder tab.
- The search box and the "Filter…" window of ADR 0022 are the same in a catalog tab; the values
  come from the catalog instead of being read per folder.
- Case-insensitive, including å, ä and ö: text is normalised in Rust before it is stored and
  searched (SQLite's `LOWER()` and `NOCASE` only know ASCII). No Swedish stemming: a word is found
  anywhere inside a field, as in a folder tab (K-Q14, K-Q16, §5.1).
- **Value lists with counts** (as ADR 0022 S-Q10) over the whole catalog, so spelling variants of a
  keyword or a city stand out. A list of keywords that break the owner's lower-case rule is a cheap
  check (K-Q6).
- A place may be an IPTC field or a keyword; the quick search covers both. Only keywords follow
  the lower-case rule; the IPTC place fields keep their case, and the search ignores it.
- Filter and sorting run in SQLite, not in memory, so they stay fast with 250,000 images. [The
  value lists of "Filter…" are counted in Rust from the catalog's rows, T484, T488 (owner,
  2026-12-08).]

### 3.7 The interface

- The library gets a section **Catalog** (K-Q9) with: All Photos, Last Import, Missing; the
  volumes, connected or not; the folders of the catalog roots; later Collections and Smart
  Collections (K-Q7). [Built in K6c with more rows: Could Not Be Read, the years and months and No
  Capture Date under All Photos, and the catalog folders as a tree under each disk, K-Q78, K-Q81,
  K-Q95; collections not yet.]
- An offline image is marked in the contact sheet. Its thumbnail is shown only if a disk cache
  exists (K-Q8); "Open in {name}" and every write are refused with "Volume not connected". [The
  catalog's thumbnails exist since K6b, K-Q72; offline images as built: K-Q90, K-Q108–K-Q111.]
- Each cell names the image's folder under the file name, since a hit list mixes folders; the
  inspector shows the folder, and "Show in File Explorer" (ADR 0019 §2.8) finds the file.
- A **Catalog** menu in the menu bar (K-Q9) holds Update Catalog, the full re-read, the drift
  check, Locate Folder… and This Volume Moved to…. [Locate Folder… and This Volume Moved to… are
  in the right-click menu of the library's Catalog section instead, K-Q115, K-Q118; the drift
  check is K7's.]
- The status line shows indexing progress, and only while the catalog is being updated; the
  catalog's size is on the page Catalog (owner, 2026-12-06, K-Q34). The Tasks list shows the
  progress with Pause and the errors.

Sketch (an illustration made in the discussion of 2026-11-19, not a screenshot of RawStride; the
notes are in Swedish; it shows the full picture, including the later collections, smart
collections and disk thumbnail cache of K-Q7 and K-Q8, which are not part of the first steps):

![A catalog tab in the main window](images/0030-catalog-ui.png)

The sketch shows the idea of 2026-11-19; what was built differs in places and is decided in
§5.5–§5.7: for example the library's Catalog section holds the catalog folders as a tree under
each disk, with years and months under All Photos (K-Q78, K-Q81), a catalog tab uses the search
box and "Filter…" of a folder tab (K-Q60), the sizes are on the page Catalog rather than in the
status line (K-Q34, K-Q89), and there are no collections yet (K-Q7).

### 3.8 Keeping it light

- Nothing of the catalog is loaded at start until the Catalog section or a catalog tab is used.
  [While the catalog is on, it is opened at start: the change check runs at each start, K-Q32,
  and the library's Catalog section is shown, K-Q78.]
- With the catalog turned off (the default until the owner turns it on), no SQLite file is
  created or opened, and V1–V8 are unchanged.

## 4. What this costs [estimate, 2026-11-19, unmeasured]

| Part | Tasks |
|---|---|
| K0 the measuring tool | 1–2 |
| Schema, migrations, the writer thread, queries | 4–6 |
| Volumes, roots, the first index, the change check, the full re-read | 5–8 |
| The shared after-write hook, the drift check | 2–4 |
| A catalog tab with ADR 0022's filter and search, value lists | 4–6 |
| The library's Catalog section, offline images, Locate and Moved commands | 3–5 |
| **Search-first total** | **≈ 20–30**, likely the upper end once special cases appear |
| Later: disk thumbnail cache, collections, smart collections, offline view | 15–30 more |

Sizes: the catalog 0.3–0.5 GB; a disk thumbnail cache (K-Q8) about 2.5 GB at 200 px and 10 GB at
480 px for 250,000 images.

## 5. Questions (answered by the owner, 2026-11-19)

| # | Question | Answer |
|---|---|---|
| K-Q1 | **One global catalog, or one per volume?** (architecture.md) | Global, with a `volumes` table: one search over every disk, offline disks still searchable (as proposed) |
| K-Q2 | How catalog roots are chosen, and are backup disks excluded? | Chosen in Settings, nothing by default; backup disks never offered automatically (as proposed) |
| K-Q3 | Volumes without a usable id (network drives, clones) | Not supported in the first steps; a clone is reported as a conflict, not merged (as proposed) |
| K-Q4 | The change check: size and mtime per file, plus a full re-read on demand. Is that enough, given that ExifTool's `-P` keeps the mtime of a file it writes? | Yes for RawStride's own writes (they update the catalog directly); for other programs that keep mtime, the full re-read. K0: a listing of all roots takes about 80 s. Since T204 RawStride's safe write no longer keeps the mtime (ADR 0007 §9.4); only the Tauri path's `-P` does (as proposed) |
| K-Q5 | The drift check: a command with a report, or automatic? | A command, with a report in the Tasks list (as proposed) |
| K-Q6 | Keywords breaking the lower-case rule: a report only, or also a warning or lower-casing in the metadata window? | A report in the catalog first; anything in the metadata window is a new feature for a later ADR. K0: no keyword with upper case in the sample (as proposed) |
| K-Q7 | Collections: kept in the catalog only (then the catalog must be backed up), or written to the files? A keyword such as `collections\|portfolio` breaks the flat-keyword rule | Not in the first steps; decided before collections are built (as proposed) |
| K-Q8 | A disk thumbnail cache: when, where (C: or D:), which size, with a size limit and "Empty Cache"? | **Changed by the owner, 2026-12-09 (K-Q72):** the catalog saves thumbnails, on the same disk as the catalog file. Before: Not in the first steps; decided after the search is in use (as proposed) |
| K-Q9 | Names in the library (Catalog, All Photos, Last Import, Missing, Volumes) | Proposed in each step, checked against the glossary (as proposed) |
| K-Q10 | Broader terms (a search for `rovfåglar` finding `fiskgjuse`): a synonym list in RawStride? | Later, in RawStride's settings, never written to the files (as proposed) |
| K-Q11 | The catalog off by default? | Yes: turned on by the owner in Settings (as proposed) |
| K-Q12 | Priority against the work under way (ADR 0019 E4, 0024 O1, 0027 W1–W9, 0029) | After them; K0 may be run earlier, as it touches nothing in the program (as proposed) |
| K-Q13 | Watch the catalog roots for changes while RawStride runs, beyond the open folders of ADR 0026? | **Kept (owner, 2026-12-09, K-Q75):** K-Q69's check every 15 minutes was withdrawn the same day; a missing file is noticed when its image is shown (K-Q76). No: the change check at start and on "Update Catalog" is enough. K0: the listing takes about 80 s for all roots, so a check at start is cheap (as proposed) |

### 5.1 K1's questions (decided by the owner, 2026-12-05: every proposal approved)

Taken up from `backlog.md`, "The catalog search against the folder tab's search", points (1)–(3),
before K1 is written. They change §3.3's FTS table and §3.6's prefix search.

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q14 | Part of a word: a folder tab finds `gjuse` in `fiskgjuse` (ADR 0022 §2.2); FTS5's word tokenizers find only the start of a word | The catalog follows ADR 0022's rule: every word of the search box is found anywhere inside a field, all words (AND). The FTS5 table uses the `trigram` tokenizer; a search word under three characters, which a trigram cannot match, is looked for by a scan of the stored text instead (slower, the same hits). §3.6's prefix (`fiskgjus*`) is no longer needed. K1 measures the catalog file's size and a search's time on about 250,000 made-up images: a file over 1 GB, or a search over 1 s (any search word length), and the owner chooses how to go on |
| K-Q15 | The fields of the search box (the owner asked about camera, lens and ISO) | The same ten as a folder tab (ADR 0022 S-Q1): file name, Title, Headline, Description, Keywords, Person Shown, Location (Sublocation), City, Country, Creator. Camera, lens, ISO and the other Exif values are not in the search box; they are reached through the "Filter…" window, which works the same in a catalog tab (K5). The catalog keeps all of ADR 0022 §2.1's fields per image, so every filter row can run in SQL |
| K-Q16 | Case, å, ä and ö | As a folder tab: case is ignored, å and ä are told from a, ö from o. Both tabs use one normalisation function, moved to `rawstride-core`; the catalog stores and searches the normalised text and SQLite folds nothing itself (the tokenizer keeps case and diacritics). A test shows that `a` does not find `å`. The filter model itself moves with K5 |
| K-Q17 | Where the catalog file lies | `%LOCALAPPDATA%\RawStride\catalog.sqlite`, beside `settings.txt` on the program's data drive (§3.1); created only when the owner turns the catalog on (K2) |
| K-Q18 | A damaged catalog, or one made by a newer RawStride | A catalog of an older schema is migrated forward in one transaction. RawStride validates the file and activates WAL before migrating (owner, 2026-12-05). If WAL activation fails, the schema stays unchanged. If the migration fails, the schema and catalog data roll back and WAL stays enabled. SQLite can recover an interrupted migration in WAL mode. RawStride refuses an unverified file that needs rollback-journal recovery without replaying the journal. A catalog of a newer schema is refused without changing its main file. K1 never deletes or renames a catalog file and returns a distinct error for each case. What the user sees (for example an offer to rebuild, which takes hours, §6.1) is decided in K2 and K3 |
| K-Q19 | The hand check of K1, which has no interface | None of its own (as UC1, ADR 0031 §9): the owner gets K-Q14's measurement, and the hand check comes with K2 |

Edge cases (`docs/tasks/reviewing.md` §6): the writer writes a batch in one transaction, so a batch
that fails halfway leaves the catalog as before the batch (it can be rebuilt from the files); a
missing value (for example no capture time) is stored as empty, not as 0, so the image is found by
its text but not by a date condition; the catalog takes only values read from the file, and a value
the user typed reaches it only after the write has answered (K4); the import is K3's. K1 also keeps
a position per image (the step plan's note of 2026-11-27).

### 5.2 K2's questions (decided by the owner, 2026-12-06: every proposal approved)

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q20 | How a disk is recognised (§3.5) | By the file system's serial number and type, kept as the volume key, for example `NTFS:1234-ABCD` (`GetVolumeInformationW`). The Windows volume GUID is not used: it changes on another computer or after a reinstall. The drive letter and the disk's label are kept only to be shown. The disks are read at start and whenever RawStride reads the drives (the library's Refresh, the Settings page Catalog); a notice when a disk is connected is not part of K2 |
| K-Q21 | Disks that cannot be used (K-Q3) | A network drive, or a disk without a serial number, cannot hold a catalog folder: it is refused with a message. A connected disk whose key another connected disk also has (a clone) is shown as a conflict and is not used; it is never merged with the original |
| K-Q22 | The settings | A new page **Catalog** in the Settings window: a check box **Use the Catalog** (off by default) and a list **Catalog Folders** with **Add Folder…** and **Remove**. Each row shows the disk (label, connected as which letter or not connected) and the path. The page also shows where the catalog file lies and its size. On or off is kept in `settings.txt`; the catalog folders in the catalog's `roots` table, so no SQLite file is made while the catalog has never been turned on |
| K-Q23 | A catalog folder inside another | A folder inside an existing catalog folder is refused with a message. A folder above existing catalog folders replaces them, after a question |
| K-Q24 | Removing a catalog folder | At Save its folders and images leave the catalog (their `search` rows first, T453); its volume leaves too if no other catalog folder lies on it. The files on disk are never touched |
| K-Q25 | Turning the catalog off | The writer finishes its queue and closes; the file is kept and used again when the catalog is turned on. It cannot be turned on again before the old writer has closed, so two writers never open one file. No "delete the catalog" in K2 |
| K-Q26 | Two RawStride windows | Only the first opens the catalog, guarded by a lock file beside the catalog file. The second runs without it and the page Catalog says "The catalog is in use by another RawStride window." |
| K-Q27 | What the user sees for K-Q18's cases | The folder tabs work as usual and the catalog stays off for the session; the error is shown in words in the Tasks list and on the page Catalog. **A newer RawStride's catalog:** the file is never touched; the text asks the user to use the newer version. **Damaged, not a catalog, or a failed migration:** a button **Start a New Catalog…**, which after a confirmation renames the old file to `catalog-damaged-<date>.sqlite` (kept, never deleted) and makes a new empty catalog. It is filled again by K3's first index; the text says that takes hours. A failed write reaches the Tasks list without waiting for the user to move the mouse or press a key: the window is redrawn while batches wait for their answer (owner, 2026-12-06, T457) |
| K-Q28 | K2's hand check (also K1's, K-Q19) | (1) No file before the catalog is turned on; (2) turned on, catalog folders added, RawStride restarted: all kept; (3) a USB disk under a new letter is recognised; (4) turned off and on; (5) a damaged **copy** of the catalog: Start a New Catalog keeps the old file; (6) two windows |

Edge cases (`docs/tasks/reviewing.md` §6): a disk removed while its folder is added refuses the
folder with a message and saves nothing; a catalog folder that no longer exists on disk is shown as
"not found" (Locate Folder is K6's); a removal that fails halfway is one transaction, so the
catalog stays as before; one image or a batch, the import and a value the user typed are K3's and
K4's. The names (K-Q9) are added to the glossary with the tasks.

2026-12-06 (K-Q27, T455 review): recovery applies to the file identified when RawStride diagnosed
the problem. Check that identity under the catalog lock before renaming. If another window has
already replaced the file, refuse the stale request and keep the replacement in place.

2026-12-06 (T456 review): Add Folder also checks that the selected path still names a directory
before accepting its volume and path. A path that disappeared or points to a file is refused.
K2's folder picker uses ordinary drive-letter paths. Volumes mounted only in folders are refused
(the drive-letter question was settled with This Volume Moved in K6: still refused, K-Q121). The
catalog folder helper also refuses verbatim Windows paths, which the picker does not supply.

2026-12-06 (owner, T457 review, T459): a catalog folder is stored with the spelling the disk
itself gives each folder name, whatever the user typed or the picker returned: `photos` is stored
as `Photos`, and a short 8.3 name as the long name. A doubled `\` is read as one. So one folder has
one stored path, and the comparisons of catalog folders (nesting, the writer's check) stay exact.
A folder renamed on disk only in case after it was added keeps its stored spelling; Windows finds
it under either spelling. A typed folder name ending in a dot or a space is refused, since the
disk's spelling is looked up without Windows' trimming of such names (T459).

### 5.3 K3's questions (decided by the owner, 2026-12-06: every proposal approved)

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q29 | What the catalog reads per image | The values a folder tab shows and filters on: camera, lens, aperture, exposure time, ISO and focal length by RawStride's own fast read; rating, label, keywords and the IPTC texts by ExifTool, reconciled as in a folder tab (a RAW's from its `.xmp` sidecar, a DNG's, JPEG's or TIFF's from its embedded XMP). The capture time is the one a folder tab sorts by (a corrected time in XMP wins over the camera's). The **position** from three places (the step plan's note of 2026-11-27): XMP's `exif:GPSLatitude`/`exif:GPSLongitude` first, then the camera's Exif GPS, then Location Created; if L1 decides another order, the images are read again. [Decided 2026-12-12, ADR 0028 L1-Q3: `exif:GPS*`, then Location Created, then the camera's; changed and read again in L1.] A DNG with a position only in a sidecar is not covered. A missing value is stored as empty (§5.1) |
| K-Q30 | Texts in several languages (a folder tab searches every language; `ImageRecord` holds one value per field) | The catalog keeps every language of each text, and the search covers all of them, so it gives a folder tab's hits (K-Q14). Where one value is shown, it is the default language (`x-default`), else the first |
| K-Q31 | Which files count, and sidecars | The file types a folder tab shows, in every subfolder of a catalog folder. `$RECYCLE.BIN`, `System Volume Information` and folders RawStride may not read are skipped, the last with a line in the Tasks list. For a RAW the sidecar's size and mtime are kept too: a change of either, or a sidecar that appears or disappears, has the image read again. FAT32's 2 s mtime is allowed for (§3.5) |
| K-Q32 | When the index runs | The first index is the change check on an empty catalog: every file is new. The check runs at each start while the catalog is on, after Save in Settings has added a catalog folder, and on Update Catalog; folder by folder in path order. What is written stays, so after RawStride is closed the next start goes on where it stopped and reads no image twice |
| K-Q33 | Low priority | The index has read-only metadata processes of its own, apart from the window's, so a folder tab never waits behind it: one ExifTool process per disk, at most two at once (K0: 4–5 hours for two HDDs). ExifTool and the listing run at Windows' background priority (processor and disk), so a folder opened on the same disk is read first. Only the window that holds the catalog (K-Q26) indexes |
| K-Q34 | Pause, closing and the status line | The Tasks list has a row "Updating the catalog" with the images read of the total, the disk being read, and a **Pause**/**Resume** button; the status line a short form (for example `Catalog: 12,345 of 257,000`, or paused). A pause holds until Resume or the next start. RawStride closes quickly during the index; what was not written is read the next time. Turning the catalog off stops the index; removing a catalog folder drops its waiting reads. The catalog's size is shown only on the page Catalog, not in the status line, which is quiet when nothing runs (§3.7 changed) |
| K-Q35 | Read errors and batches | Records are written in batches of about 200 images, with at most two batches waiting in the writer's queue (a bounded queue and a quick shutdown, the step plan's note on K1). A value out of range (for example a latitude of 95) is cleared before the record is queued; the image is stored without it, so one bad value never fails a batch. An image ExifTool cannot read is stored with its name, size and mtime only, found by its name, and read again only when it changes or at a full re-read. The Tasks list shows a sum ("12 images could not be read") with the list of files. A batch that fails halfway leaves the catalog as before it, and its images are read the next time |
| K-Q36 | Files gone, and disks not connected | A file not found while its disk is connected and its folder exists is marked **Missing**, not deleted; found again in the same place, the mark is removed. A file renamed or moved outside RawStride becomes a Missing row and a new row. A whole catalog folder not found is not marked image by image: it is shown as "not found" (K2) and waits for K6's Locate Folder. A disk not connected is skipped and nothing is marked. A disk removed during the read stops that disk's work with a line in the Tasks list, and no image is marked Missing for it. K3 deletes no image rows; only removing a catalog folder does (K-Q24) |
| K-Q37 | Old values over new ones | Before a record is written, the size and mtime of the file and its sidecar are compared with those of the read; if either changed, the read is dropped and the image is read at the next check. K4 follows the same rule. Until K4, RawStride's own writes are treated as any change: the file gets a new mtime and is read at the next check |
| K-Q38 | The import and the folder watcher | An import into a place inside a catalog folder hands its verified files to the catalog at once (§3.4); "Last Import" is K6's. The changes the watcher of open folders sees (ADR 0026) go to K4 with RawStride's own writes; until then the next change check finds them |
| K-Q39 | The commands | A **Catalog** menu in the menu bar (K-Q9) with **Update Catalog** (the change check) and **Read Every Image Again…** (the full re-read, K-Q4), which asks first and says it takes hours. Both are greyed while the catalog is off. The names are checked against the glossary |
| K-Q40 | The schema change | K-Q30, K-Q31 and K-Q36 need new columns: schema version 2, migrated as K-Q18 says. No catalog holds images yet, so nothing is read again. The same change takes up `known-limits.md` "The catalog's folders": the page Catalog's list is greyed while a roots error is shown |
| K-Q41 | What the owner sees of the catalog before K5 | The page Catalog shows per catalog folder the number of images, of Missing images, and of images that could not be read |
| K-Q42 | K3's hand check | (1) A small folder (a copy) added and read: progress in the status line and the Tasks list, the page Catalog's counts right; (2) Pause and Resume; (3) RawStride closed during the read and started again: it goes on where it stopped; (4) a rating changed in another program, only in the sidecar: Update Catalog finds it; (5) a file deleted and one renamed outside RawStride: Missing, and Missing plus a new image; (6) a USB disk removed during the read: a message, no image Missing; (7) an import into a catalog folder; (8) the whole archive read: the time noted, and a folder tab as quick as usual while it runs |
| K-Q43 | A folder tab slowed by the index on the same disk (owner's hand check point 8, 2026-12-06: with the index reading G:, the loupe in a folder on G: showed "Preparing RAW …" for long; with the index paused, or in a folder on E: while G: was read, as quick as usual. ExifTool's process has no low disk priority, K-Q33) | **The index gives way on the window's disk** (owner, 2026-12-06): while the shown folder tab's folder is on a disk the index reads, and the window is working there (the loupe or the preview is preparing an image, a visible thumbnail is waiting, or a key, click or scroll in the window), the index starts no new read on that disk. It goes on by itself when none of these has held for 5 s. A read already sent (at most one chunk of 20 images) is finished first. Other disks are read on; Pause, Resume, the counts and the status line are unchanged, and no text is added. Only the window that holds the catalog (K-Q26) counts |

2026-12-06 (owner, T462): a full re-read queues every listed image, including an unchanged image
previously marked Missing. Its catalog upsert clears Missing. The check for absent images is the
same as in an incremental run.

Edge cases (`docs/tasks/reviewing.md` §6): one image and a batch are the same path (K-Q35); the
import is K-Q38; a file without a value is K-Q29; a batch that fails halfway is K-Q35; a value
the user typed reaches the catalog through the file's new mtime (K-Q37) until K4; what the user
sees is K-Q34–K-Q36 and K-Q41. The names (K-Q39) are added to the glossary with the tasks.

2026-12-06 (writing K3's tasks, T461, T463): K-Q33's background priority is processor and disk for
RawStride's own index threads (the listing and the fast Exif read). ExifTool, a separate process,
gets a lower processor priority only: Windows documents no way to give another process a low disk
priority. Hand check point 8 shows whether a folder tab stays quick while the index runs.

2026-12-06 (owner, hand check point 8): it did not on the same HDD; K-Q43 decides that the index
gives way on the window's disk (T466).

2026-12-06 (owner, hand check point 8, the time): the first index read 161,449 images in 148
minutes with two disks at once (about 1,090 images a minute), then 17,634 images in 42 minutes
with one disk left (about 420 a minute): 179,083 images in 190 minutes. Not every folder of the
archive was a catalog folder; the owner finds the measurement enough and counts point 8 as done; its other half, a folder tab as quick as usual, is T466 and its own hand check.

2026-12-06 (owner, T466's hand check): OK. With the index reading the disk, the loupe stepped
through a folder on it as quick as usual, and the index went on by itself a few seconds after the
window was left alone. Point 8 is done in both halves.

2026-12-06 (owner, K3's hand check): points 1–7 of K-Q42 OK. K3 is done.

2026-12-06 (owner, T461 review): the catalog initially reads legacy metadata with the default
fallback encoding (Windows-1252). Applying the user's fallback encoding to the catalog and
handling a re-read of existing rows when that setting changes are follow-up work under K-Q29.

2026-12-06 (owner, T463 review): when the index stops, or a catalog read gets no answer within
120 s, its ExifTool process is ended at once, so no third process outlives a stopped disk
(K-Q33, K-Q34). `rawstride-metadata`'s low-priority worker gives the index a way to end it.

2026-12-20 (owner, after T627): adding a keyword to 35 marked images on E: took 20 s in the
folder's catalog tab and 5 s in its folder tab. In the folder tab the index waited K-Q43's 5 s
after the Write click, which happened to cover the writes; a catalog tab has no folder, so the
index read the written files at once, through a second ExifTool on the same disk (T627 measured
this on C:, where it cost nothing). Decided: **while RawStride writes metadata to images, the index
gives way on those images' disks also in a catalog tab**, as K-Q43 does for a folder tab, and goes
on by itself 5 s after the last write has answered (T628).

2026-12-29 (owner): **while the metadata window waits for its image's values, the index gives way on
that image's disk**, in a folder tab and a catalog tab, and goes on by itself 5 s after (T714).

### 5.4 K4's questions (decided by the owner, 2026-12-07: every proposal approved)

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q44 | How the catalog follows RawStride's own write | When the write has answered with success, the written file is handed to the index, which reads it again, as an import's files are (T465). The catalog takes only values read from the file, never the value the user typed, so it never runs ahead of the file (§3.4). K-Q37's comparison of size and mtime still holds before each record is written |
| K-Q45 | Which writes | Every metadata write that answers through the metadata cache's written list: a rating, a label, a turn, a capture time, a save in the metadata window, a template and Apply to All Marked; and a move, a move back and a delete. A failed write hands nothing over. An import has its own way (K-Q38, T465). ADR 0021's rename and copy call the same hook when they are built (§8) |
| K-Q46 | A move and a move back | The image's row at its old place is removed, and its new place is read if it lies in a catalog folder. A move out of every catalog folder only removes the row. (Moving the row without reading the image again is not done: it would need a change of its own in the catalog.) |
| K-Q47 | A delete (to the Recycle Bin) | The image's row is removed, not marked Missing. A file restored from the Recycle Bin outside RawStride is found as new at the next change check |
| K-Q48 | The watcher of open folders (K-Q38) | When an open folder inside a catalog folder changes from outside, the change check runs for that folder alone, without its subfolders: new and changed files are read, files gone are marked Missing, and a file found again loses the mark. RawStride's own writes are not read twice: a file whose stamp already matches, or which waits to be read or is being read after its write, is left out |
| K-Q49 | Priority, Pause and what the user sees | The reads after a write and a folder's change check follow the index's rules: low priority, they give way on the window's disk (K-Q43), and they wait while the index is paused. They are not counted in the status line or the Tasks list, so a rating does not make the catalog's progress flash by. A file that cannot be read is counted in K-Q35's sum |
| K-Q50 | The catalog off, a second window, a file outside the catalog folders, closing | Nothing is done. The file's new mtime makes the next change check (at start or on Update Catalog) find it. Reads after a write still waiting when RawStride closes are lost the same way and taken up at the next start |
| K-Q51 | K4's hand check | Before K5 there is no search, so most of it cannot be seen. (1) An image in a catalog folder deleted: the page Catalog's number of images falls; (2) an image moved between two catalog folders: the counts follow; (3) an image moved out of every catalog folder: the count falls. Ratings and texts are checked with K5's hand check, as K1's came with K2 (K-Q19) |

Edge cases (`docs/tasks/reviewing.md` §6): one image and a batch take the same way (each answer
hands its file over); the import is K-Q38's (T465); a file without a value is K-Q29's; a write
that fails, for one image or within a batch, hands over only the images whose write succeeded
(K-Q45); a value the user typed reaches the catalog only through the file (K-Q44); what the user
sees is K-Q49 and K-Q51.

2026-12-07 (writing K4's tasks): K-Q48 is seen at the hand check through the page Catalog too: a
file deleted outside RawStride in an open folder inside a catalog folder raises the number of
Missing images without Update Catalog.

2026-12-07 (owner, after the chain review of T467–T469), two additions to K-Q49: (1) the reads
after a write, and a folder's change check, go before the change-check work waiting on the same
disk, and a change check being read takes them between its chunks of at most 20 images, so a
write is not kept waiting behind a first index that takes hours; (2) an image that cannot be read
in such a quiet read is reported in the Tasks list's sum only while a change check is counted
there; otherwise it is only counted on the page Catalog (K-Q41), so each rating of such an image
does not add a line.

2026-12-07 (owner, K4's hand check): K-Q51's points (2) and (3) cannot be done as written, since
RawStride's own moves (Move to Picked, the reject move, Undo Move) go to subfolders of the same
catalog folder; a move made in File Explorer is seen as a Missing image and a new one, as K-Q48
says. They were checked instead as: an image moved with Move to Picked and then with Undo Move
keeps the page Catalog's counts and adds no Missing image. Moves into, out of and between catalog
folders are covered by T468's tests. Points (1) and the note above (a file deleted in File
Explorer raises the number of Missing images) OK. K4 is done.

### 5.5 K5's questions (decided by the owner, 2026-12-07: every proposal approved)

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q52 | How a catalog tab is opened before K6's Catalog section | **Changed by K-Q131 (owner, 2026-12-13).** A command **Catalog ▸ Search the Catalog**, also an action in the key map (changeable, ADR 0017 U8), Ctrl+Shift+K by default if it is free. It opens a new catalog tab with the shown folder tab's search text and puts the cursor in its search box. No folder-or-catalog switch at the search box; Ctrl+F searches the shown tab. Greyed while the catalog is off or held by another window (K-Q26). The library gets no catalog entry before K6 (owner, 2026-12-07: the command is needed anyway, and the library's section is designed with K6's names). Not in the preview's right-click menu (owner, 2026-12-08, T480): the preview has no menu bar, so the command is reached from the contact sheet's Catalog menu and its key |
| K-Q53 | A new catalog tab without a condition | **Changed by the owner, 2026-12-09 (K-Q80):** the library's All Photos shows every image. Before, and still for Search the Catalog: It shows no images until the search box, the star and label filter or "Filter…" has a condition; the contact sheet says to type in the search box or open "Filter…" to search the catalog. Every image is K6's All Photos. The tab is named "Catalog", followed by the search text when the box is not empty. Several catalog tabs may be open; like folder tabs they are not restored at start |
| K-Q54 | Where a catalog tab's values come from | The hit list and every filter value (stars, label, keywords, Exif, IPTC) come from the catalog in one SQL query, not from ExifTool per file. The contact sheet shows the catalog's rating and label. The inspector, the metadata window and the preview read the file as today, one image at a time |
| K-Q55 | RawStride's own writes in a catalog tab | As in a folder tab (S-Q8, S3-Q8): a rating shows at once, the texts are read again from the file (S2-Q5) before the image may leave the list, and an image that stops matching leaves it. The catalog follows by K4 on its own. So the filter has two evaluations, SQL for the hit list and Rust after a write, and common test cases must give the same hits in both |
| K-Q56 | Changes while the tab is open | **Changed by K-Q152 (owner, 2026-12-18): the tab follows the catalog without F5, and holds paths, stored compactly (§5.8; K-Q126's ids withdrawn the same day).** The tab does not follow the catalog live and is not watched (ADR 0026 watches folders). F5 runs the search again, which finds newly indexed and moved images. The tab holds paths, not catalog ids (ids are not stable), each built from the volume key and the drive letter the disk has now (K-Q20) |
| K-Q57 | Hits on a disk not connected, and Missing images, until K6 | **Replaced by K-Q90 and K-Q83 when K6d and K6c are built (owner, 2026-12-09).** Until then: Both are left out of the list; the status line says how many, for example "12 images not shown: their disk is not connected" and the same for missing files, only when the number is not 0. K6's offline mark replaces this |
| K-Q58 | Sorting, and the folder in each cell | The same sort choice as a folder tab (U14), descending included, done in SQL; equal keys by folder, then file name; an own write moves no image (U14-Q5); images without a capture time last, as in a folder tab. Each cell shows the folder's name under the file name (§3.7), with its parents added only when two hit folders have the same name (as the list Recent, T164); the inspector shows the whole path |
| K-Q59 | Large hit lists | **The cap removed by K-Q126 (owner, 2026-12-13).** **Which hits the cap keeps changed by the owner, 2026-12-10 (K-Q94).** K5 keeps the tab model (every path and value in memory), not §3.2's page-by-page fetch. Measured on about 250,000 made-up images, all of them hits: if the query and building the tab take over 1 s, or the memory over 300 MB, the owner chooses between a cap (for example "Showing 10,000 of 48,213 images") and fetching page by page |
| K-Q60 | "Filter…" and value lists in a catalog tab | **What the lists count changed by K-Q122 (owner, 2026-12-12).** The same window and fields as a folder tab. "is one of" counts over the whole catalog, Missing images left out, so spelling variants stand out (§3.6) and nothing waits for reads. Values that differ only in case count as one (S4-Q6). A value list of more than 30 values gets a box that narrows it, in both kinds of tab, since the window is the same |
| K-Q61 | Value columns over the catalog (`backlog.md`) | Not in K5; stays in `backlog.md` and is taken up after the owner has used the catalog for a while, as K6 and K7. **Taken up in K10c (K-Q201–K-Q206, owner, 2026-12-23)** |
| K-Q62 | A search for images with an export, yes or no (`backlog.md`) | Not in K5: the catalog does not know whether an image has an export (that needs ADR 0029's matching in the catalog). Stays in `backlog.md`, taken up with smart collections. **Taken up in K10d (K-Q195, owner, 2026-12-23)** |
| K-Q63 | The shared filter model (the step plan's note on K5) | The filter model, the star and label filter, and the Exif and IPTC value conversion move from `rawstride` to `rawstride-core`; no new crate and no new dependency. The translation to SQL is in `rawstride-catalog`. One table of common test cases (images and filters) is run through Rust and through SQL and must give the same hits |
| K-Q64 | What works in a catalog tab | Everything a folder tab has: keys, rating, labels, marking, "Open in {name}", Show in File Explorer, Apply to All Marked and templates (a batch may now span folders). Move to Picked, the reject move and Delete take the image out of the list, as in a folder tab. Undo Move puts the file back; the tab shows it after F5 (a known limit). New in the right-click menu: **Open Folder** (the name checked against the glossary), which opens the image's folder in a new folder tab with the image current |
| K-Q65 | The catalog off, another window, an index running, an error | A tab whose catalog is turned off keeps its list; F5 and a new search say "The catalog is turned off." While a change check runs (K3, K4) the tab says its hits may be incomplete. A failed query is shown in the Tasks list and in the tab; the folder tabs are not touched |
| K-Q66 | Edge cases (`docs/tasks/reviewing.md` §6) | One image and a batch take the same way (K-Q55, K-Q64). An import does not reach a catalog tab; its files are found at F5. A missing value does not match a number or date condition (S4-Q4). A write that fails halfway is as in a folder tab; only the written images reach the catalog (K-Q45). The tab takes values only from the catalog or from the file read again, never from what the user typed. What the user sees is K-Q57 and K-Q65 |
| K-Q67 | K5's hand check (also K4's ratings and texts, K-Q51) | (1) A keyword searched over two disks: the hits right, the folder names shown; (2) "Filter…" with rating ≥ 3 and a country, and a value list with counts; (3) a rating and a title changed in a catalog tab: the image leaves the list when it stops matching, and F5 shows the catalog's new value; (4) a USB disk removed, then F5: the status line's text; (5) Open Folder; (6) a search while Update Catalog runs; (7) `latency.ps1` in a folder tab, nothing slower |
| K-Q68 | Split and who | A chain, all Opus except possibly K5d: **K5a** the model moved to `rawstride-core`, the SQL translation and the common tests; **K5b** the catalog tab's model (paths, values from the catalog, refilter); **K5c** the shell (the command, the tab, the cells, the status line); **K5d** the value lists over the catalog and the narrowing box; **K5e** K-Q59's measurement. Cold reads and a chain review; the exact split is settled when the tasks are written |

2026-12-07 (owner, writing K5's tasks), two changes:

- **K-Q63 narrowed:** only the filter model moves to `rawstride-core` (the fields, the conditions,
  the quick search, the star and label filter and the day arithmetic). The conversion of Exif and
  IPTC values stays in `rawstride`: it is built on types of `rawstride-metadata` and
  `rawstride-raw`, which depend on `rawstride-core`, so it cannot move there. The catalog's index
  already stores what the same function gives a folder tab, so both tabs get the same values; the
  common test cases stay.
  2026-12-18 (owner, T600): the unused `rawstride-core` dependency was removed from
  `rawstride-metadata`, `rawstride-raw` and `rawstride-thumbcache`. The decision above still
  holds: `rawstride-core` has no I/O and must not depend on them.
- **The turn in a catalog tab:** the catalog keeps each image's XMP turn (schema 3), so a catalog
  tab shows a turned image turned without reading the file (K-Q54). Images read from now on get
  it (the change check, Read Every Image Again…, the read after RawStride's own turn, K4); images
  stored before show unturned in a catalog tab until they are read again, when the owner chooses.
  For the same reason the catalog keeps the XMP capture time as read.

Writing the tasks also settled, as consequences of the decisions: schema 3 keeps every text a
filter row compares normalised in Rust beside the text as written (SQLite folds only ASCII, and
the bundled `rusqlite` has no Rust functions), filled from the stored rows when an older catalog
is opened, without reading any file; a catalog tab's F5 runs its search again; Delete Rejected
stays a folder command, greyed in a catalog tab; the right-click command of K-Q64 is named
**Go to Folder**, since File ▸ Open Folder… already opens the folder dialog (the owner may rename
it before T477 is set Open) [renamed Show in Folders by K-Q132, owner, 2026-12-13]. At the chain review the owner decided (2026-12-07): Go to Folder
reuses a folder tab already open on the folder, as opening a folder does everywhere else, rather
than K-Q64's "a new folder tab"; a catalog tab draws no edit marks and does not hide exports (the
editor files would be read per folder on the window thread); a rating or turn that shows its old
value when the search changes within the seconds before the catalog has stored the write is a
known limit. Tasks T471–T481.

2026-12-08 (owner, after T479's measurement): **K-Q59 decided: a cap of 10,000 hits.** With
250,000 made-up images, all hits, the query and building the tab took 6.2 s and the tab held about
675 MB, over both limits. A catalog search now lists at most the first 10,000 hits in the chosen
sort order, with the values of only those, and the status line says how many were found in all
when there are more (for example "Showing 10000 of 48213 images"); the tab model stays. §3.2's
page-by-page fetch is not done. Marking, Apply to All Marked and the other commands reach only the
images listed. Tasks T482–T483.

2026-12-08 (owner, the same measurement): **the value lists of "Filter…" over the catalog** take at
most 1 s on 250,000 images (T479 measured 33 s for Keywords and 1.4 s for Camera); counting in Rust
rather than in SQL's temporary tables is the way tried first. Task T484. **Schema 3's migration**
(59 s on 250,000 images, the size of the owner's archive, with the window held) is made faster, and
it runs off the window thread at start, the catalog unavailable and the status line saying so
until it is done. The migration is one transaction, so a program closed during it leaves schema 2
and the next start migrates again. Tasks T485–T486.

2026-12-08 (owner, after T483's measurement): with the cap a catalog tab over 250,000 hits took
1.63 s (median; the query 1.61 s of it) and held 27 MB, the memory within its limit and the time
still over 1 s. **The query is made faster** before the value lists: a limited query reads its
hits' values by their ids rather than ordering all hits a second time. Task T487, before T484.

2026-12-08 (owner, after T487's measurement): **a catalog tab over 250,000 hits in 1.13 s is
accepted** (median sum 1.126 s, the query 1.103 s of it, down from 1.63 s), although over the 1 s
limit; the value lists of "Filter…" (T484) come first. The count and hits statements still read
every hit; making them faster is a task only if seen in use.

2026-12-08 (owner, after T484's measurement): counting in Rust from the rows in the field index's
order, with no temporary table, brought the value lists to 14.0 s for Keywords and 1.05 s for
Camera (median, 250,000 images), still over the 1 s limit; the cost is a lookup per row in
`images` and in `image_values` at scattered places. T484 is kept, and **reading the images in id
order** with each image's values by their primary key is tried next, without a schema change.
Task T488, before T485. T488 measured 0.83 s for Keywords and 0.33 s for Camera (median), within
the limit.

2026-12-08 (owner, after T485's measurement): **schema 3's migration in 25.8 s** on 250,000 images
(from 59.4 s; the index built after the rows, a 256 MB cache during the migration only, the lists
read in three statements) is accepted; T486 moves it off the window thread.

2026-12-08–09 (owner, K5's hand check, K-Q67): OK, with three faults made into tasks. The first
start with a schema 2 catalog kept the window usable ("Opening the catalog…" for about 26 s); a
search over two disks, F5, the cap of 10,000 hits, a rating and a title written in a catalog tab, a
USB disk removed ("… not shown: their disk is not connected"), the catalog turned off, "Filter…"
with Rating ≥ 3 and Country is one of, and the value lists with counts (Keywords within about 1 s)
OK; the narrowing box was seen in a catalog tab only (no folder had over 30 values; the same code
draws both). `latency.ps1` in a folder tab in the preview: median 5.6 ms with a 10,000-hit catalog
tab open, 5.2 ms without. Keys reach the window after the search box's Enter. Not done: closing
RawStride while the catalog opens (it needs a schema 2 catalog, and the owner's is migrated). Faults:
Ctrl+Shift+K does nothing while the search box has the keyboard (T489); closing a tab freezes the
window 8–12 s with about 30,500 images in open tabs (T490); "The catalog is turned off." stays in
the status line after the catalog is turned on again (T491). 39 missing images of one folder were
traced to a folder deleted in File Explorer and to changes made with the catalog off or by 0.10.0,
before K4 (the known limit "A move or delete while the catalog is off"); a delete during a read
could not be reproduced. K5 is done.

### 5.6 After K5's hand check (decided by the owner, 2026-12-09)

The owner asked: (1) the catalog must be kept up to date also for catalog folders that are not
open, without Update Catalog by hand; (2) the missing images must be shown, not only counted
("n missing"), since the owner has to know which images they are; (3) the images the catalog could
not read must be reachable too. Nothing of this is built yet: the owner decides when, so that no
half-finished solution is built and changed later (owner, 2026-12-09).

| # | Question | Answer |
|---|---|---|
| K-Q69 | Keeping catalog folders that are not open up to date | **Withdrawn by the owner the same day, 2026-12-09, by K-Q75 and K-Q76 (§5.7):** no check in the background; a missing file is noticed when its image is shown. Before: While RawStride runs, the change check of §3.4, the same as at start, runs by itself every 15 minutes, in the background. The disks are not watched, and the check does not start when the window gets the focus again (owner, 2026-12-09) |
| K-Q70 | How the missing images are shown | In a contact sheet, with the picture and a **Missing** mark, so the photographer knows them by sight. The pictures are the catalog's thumbnails (K-Q72); an image that went missing before its thumbnail was saved is shown without a picture (owner, 2026-12-09) |
| K-Q71 | Removing missing images from the catalog | Yes: missing images can be removed from the catalog, so "n missing" goes. RawStride asks first, and nothing on a disk changes (owner, 2026-12-09) |
| K-Q72 | The catalog's thumbnails (**decides K-Q8**) | The catalog saves small thumbnails of its images, about 2.5 GB (§4), on the same disk as the catalog file (owner, 2026-12-09). A size limit and "Empty Cache" are not decided. **Settled by K-Q89 and K-Q103 (owner, 2026-12-11): neither in K6b** |
| K-Q73 | The images the catalog could not read | A contact sheet of their own, with a **Could not be read** mark. The files exist, so they are opened, checked and deleted as any image (owner, 2026-12-09). **Which files (owner, 2026-12-10, at K6c's hand check, T506):** besides a file ExifTool reports an error for, a file whose content ExifTool does not take for an image (its MIME type is not `image/…`, for example a text file named `.jpg`) could not be read |
| K-Q74 | How the two contact sheets are opened | Decided when K6, the library's Catalog section, is written (owner, 2026-12-09). **Decided 2026-12-09 as K-Q83** (§5.7) |

### 5.7 K6's questions (decided by the owner, 2026-12-09: every proposal approved)

K6 in four parts, in the order K6a, K6c, K6b, K6d (§6).

**K6a: the check when an image is shown (changed by the owner, 2026-12-09)**

The same day, the owner withdrew K-Q69 and the first K-Q75–K-Q77 (a change check every 15
minutes): the catalog does not search the disks in the background. Instead it notices a missing
file when the image is shown or used, and the whole catalog is searched only at start and on the
owner's command.

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q75 | How the catalog keeps up (**withdraws K-Q69**) | No change check in the background while RawStride runs. The change check at each start (K-Q32) stays; it is not seen while it finds nothing. Catalog ▸ Update Catalog stays the command that searches every catalog folder for missing, new and changed images. Open folders and RawStride's own writes are followed as before (K4) |
| K-Q76 | The check when an image is shown | When a catalog tab shows an image whose disk is connected but whose file is not found (its thumbnail read finds no file), the image gets the **Missing** mark at once and the catalog marks it Missing. The same when "Open in {name}", a rating or another write fails because the file is gone. It costs no extra read: the file is read for the thumbnail anyway. An image on a disk not connected is not Missing; it is offline (K6d) |
| K-Q77 | K6a's hand check | (1) An image in a catalog tab deleted in File Explorer, then scrolled to or opened: the Missing mark, and the page Catalog's count of Missing images rises; (2) a rating on such an image: refused, and the image marked; (3) an image on a disk removed: not marked Missing |

2026-12-10 (owner, K6a's hand check, K-Q77): OK. (1) Two images listed in a catalog tab opened
before their files were deleted in File Explorer showed "Missing" in that tab; a new search left
them out with "2 images not shown: their file is missing", and the page Catalog counted them. A
first try with RawStride closed during the delete was marked by the change check at start, so it
did not show K-Q76's check and was done again. (2) A star key on a marked image: refused. (3) An
image on a disk removed: not marked Missing. A write failing on an image that still shows its
picture was not tried by hand; T495's tests cover it. K6a is done.

**K6c: the library's Catalog section**

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q78 | What the section holds | A section **Catalog** first in the library, above Folders, shown only while the catalog is on. Rows: **All Photos**, **Last Import**, **Missing** (with the count), **Could Not Be Read** (with the count), then the catalog folders as a tree under each disk, with its label and its letter or "not connected". The tree and the counts are read from the catalog, so they are shown when the disk is not connected. **Drawn as the folder tree (owner, 2026-12-10, at K6c's hand check, T503):** the rows look and work like the Folders section's (selection and hover across the row, the whole row clickable, the same row height); a disk row has the fixed drive's icon, a folder row the folder's, the other rows none, their text aligned with the rows that have one |
| K-Q79 | What a click on a catalog folder opens | **Changed by K-Q97 (owner, 2026-12-10): a catalog tab of the folder and every folder below it, on every disk.** Before: on a connected disk, an ordinary **folder tab** on the folder, with everything a folder tab has (edit marks, exports hidden, Delete Rejected, the watcher). On a disk not connected, a catalog tab with the folder's images |
| K-Q80 | All Photos (**changes K-Q53**) | **"Newest first" settled by K-Q94 (owner, 2026-12-10).** A catalog tab with no condition, showing every image, newest first. K-Q59's cap of 10,000 hits still holds, so with 250,000 images it lists the newest 10,000 and the status line says how many there are |
| K-Q81 | Browsing by date | All Photos has rows under it for each **year**, and under each year for each **month**. A row opens a catalog tab of that month's images, through the filter's capture date condition (ADR 0022). **A month clicked again (owner, 2026-12-10, at K6c's hand check, T504):** a click on a month whose tab is already open makes that tab active and puts the month's Capture Date row back in its filter, so the tab lists that month again; the filter's other rows, for example Camera or Keywords, are kept, and so is the star and label filter |
| K-Q82 | Last Import | The files of RawStride's latest import into a catalog folder (K-Q38), kept in the catalog so it lasts over a restart (a schema change). New files found by a change check do not count as an import. Only the latest import is kept |
| K-Q83 | Missing and Could Not Be Read (**decides K-Q74**) | Each row opens a catalog tab of those images, marked **Missing** or **Could not be read**. The Missing tab has **Remove from Catalog…** for the marked images or all of them; it asks first, names the count, and changes nothing on a disk (K-Q71). Ratings and every write are refused there, since the files are gone. Until K6b they are shown without a picture. The Could Not Be Read tab works as any catalog tab (K-Q73) |
| K-Q84 | When the counts are updated | After each change check and each written batch, not live at every rating |
| K-Q85 | The catalog off, or held by another window | Off: no section. Held by another window (K-Q26): the section shows one line, "The catalog is in use by another RawStride window." Catalog ▸ Search the Catalog (K-Q52) stays |
| K-Q86 | K6c's hand check | The section after a restart; a folder on a connected disk and one on a disk not connected; All Photos; a month; Last Import after an import; Missing with Remove from Catalog…; Could Not Be Read; `latency.ps1`. The trial of known limits in a plain form (`reviewing.md` §12) is judged here |

Decided by the owner when K6c's tasks were written (2026-12-10, every proposal as recommended):

| # | Question | Answer |
|---|---|---|
| K-Q93 | A catalog folder on a disk not connected, until K6d (**with K-Q79**) | **The tab also holds the folders below it (K-Q97, owner, 2026-12-10).** A click opens the catalog tab. Until K6d it lists none of those images: the images on a disk not connected have no path, and the status line says how many with K-Q57's text ("… not shown: their disk is not connected"). K6d's Offline mark (K-Q90) fills the tab |
| K-Q94 | Which images the cap of 10,000 keeps (**changes K-Q59 and K-Q80**) | **The cap removed by K-Q126 (owner, 2026-12-13).** In every catalog tab, the cap keeps the 10,000 newest hits by capture time (images without one last); they are then shown in the View menu's sort, which all tabs share. All Photos therefore lists the newest 10,000 whatever the sort |
| K-Q95 | Images without a capture time (**with K-Q81**) | A row **No Capture Date** under All Photos, after the years, opens a catalog tab of the readable images without a capture time; images that could not be read are in Could Not Be Read. **Changed by the owner the same day, 2026-12-10, after T497's cold read:** the tab is a scope of its own, not a filter row, since ADR 0022's filter has no "has no value" for Capture Date; the filter is not changed. Before: through the filter's "has no value" on Capture Date |
| K-Q96 | What "all of them" is in Remove from Catalog… (**with K-Q83**) | The images listed in the Missing tab. Missing images not listed (on a disk not connected, or past the cap) stay until they can be shown; the question names the count |

Decided by the owner at K6c's hand check (2026-12-10):

| # | Question | Answer |
|---|---|---|
| K-Q97 | What a click on a catalog folder shows (**changes K-Q79 and K-Q93**) | A click on a catalog folder in the library's Catalog section opens a catalog tab of the images in that folder and in every folder below it, on a connected disk and on one not connected alike: the catalog folder of a whole disk lists the whole disk, a year's folder the year, a month's folder the month. K-Q94's cap holds: the 10,000 newest by capture time, and the status line says how many there are in all. The folder tab, with edit marks, hidden exports, Delete Rejected and the watcher, is reached from the Folders section or Go to Folder. A disk row is unchanged: a click opens and closes its folders. Until K6d, images on a disk not connected are not listed (K-Q93's status line). A catalog folder not found on its connected disk ("(not found)") keeps today's folder error on a click. (owner, 2026-12-10, at K6c's hand check; T507, T508) |

**K6b: the catalog's thumbnails (K-Q72)**

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q87 | Their form and place | JPEG, about 320 px on the long side, about 10 kB each, in a file of their own, `thumbnails.sqlite`, beside the catalog file, not as 250,000 loose files. Made from the file's embedded preview when the image is indexed; the images already in the catalog are filled in the background, at low priority and pausable |
| K-Q88 | Where they are used | In catalog tabs, in the Missing tab and for images on a disk not connected. Folder tabs keep their own thumbnails as today |
| K-Q89 | A size limit and Empty Cache | No limit in K6b; the page Catalog shows the size. A thumbnail is removed with its image's row |

Decided by the owner before K6b's tasks were written (2026-12-11, every proposal approved):

| # | Question | Answer |
|---|---|---|
| K-Q98 | Colour and orientation | A thumbnail is stored in sRGB and already turned the right way up (the file's orientation, or the XMP orientation that ADR 0024 §2.4 puts first); it is converted to the monitor's profile when shown, as a folder tab's thumbnails are. A rotation made in RawStride makes the thumbnail again |
| K-Q99 | When a thumbnail is made | When an image is indexed: the first index, an import, a file read again because it changed, and a write of RawStride's own that changes the picture (a rotation). The images already in the catalog are filled in the background after the change check at start, only on connected disks, at low priority and pausable, with their progress in the Tasks list |
| K-Q100 | A catalog tab, the disk connected | The stored thumbnail is shown at once; the file is then read as today and its sharper thumbnail replaces it. This keeps K-Q76's check of a missing file and is sharp up to the largest cell (480 px) |
| K-Q101 | No thumbnail can be made | A file without an embedded preview that can be used, or whose read fails: no thumbnail is stored, and the image is marked so the background fill does not try again and again; it is tried again when the file changes (its size or mtime). An image that could not be read (K-Q73) gets none |
| K-Q102 | `thumbnails.sqlite` missing, damaged or the disk full | It is a cache, not the truth: a missing or damaged file is made again empty and filled again. A full disk stops the fill with a line in the Tasks list; the catalog itself is not affected. Turning the catalog off keeps the file, as the catalog file (K-Q25) |
| K-Q103 | Empty Cache (**settles K-Q72's open point**) | Not in K6b. The page Catalog shows only the size; the file may be deleted while RawStride is closed, and is then filled again |
| K-Q104 | K6b's hand check | (1) The Missing tab shows pictures; (2) a new import gets thumbnails; (3) the background fill is seen in the Tasks list and can be paused; (4) a rotated image gets a new thumbnail; (5) the page Catalog shows the size; (6) `latency.ps1` |

Decided by the owner at T515's review (2026-12-11):

| # | Question | Answer |
|---|---|---|
| K-Q105 | The JPEG quality of a catalog thumbnail (**settles K-Q87's "about 10 kB"**) | Quality 60. On the 87 images in `PW_TESTDATA`, quality 80 gave a mean of 15.0 kB, 70 gave 12.1 kB and 60 gave 10.3 kB; the size is kept near K-Q87's 10 kB rather than the quality raised (owner, 2026-12-11, T515) |

K-Q88's images on a disk not connected are not listed in a catalog tab until K6d (K-Q93), so in
K6b the thumbnails are shown in catalog tabs and the Missing tab; K6d's Offline mark (K-Q90) shows
them for the rest (T515–T519, 2026-12-11).

2026-12-11 (owner, K6b's hand check, K-Q104): OK, points (1)–(5) checked by the owner. (6)
`latency.ps1` in the preview of the folder A1, 13 steps each: median 8.6 ms (max 20.2) with a
10,000-image catalog tab open and the background fill running, 11.9 ms (max 24.7) with the fill
paused, 12.1 ms (max 19.4) with no catalog tab; the differences are within the spread, as at K6c.
K6b is done.

Decided by the owner at the backlog sort after K6b's hand check (2026-12-11):

| # | Question | Answer |
|---|---|---|
| K-Q106 | A Missing image whose file is back (**with K-Q76**) | When a catalog tab reads the file of an image marked Missing (its thumbnail is made), the file is not missing: the mark goes from every catalog tab and the catalog marks the image found again, as a write on it does today. It costs no extra read (owner, 2026-12-11; T520) |
| K-Q107 | The order of the disks in the library's Catalog section | The disks are listed in drive-letter order, as in the Folders tree. A disk that is connected, or whose folder was not found, has the letter it is mounted on. A disk that is not connected has its last known letter. A disk that never had a letter comes last, ordered by its name. Two disks with the same letter are ordered by name, then by volume key. The reader's order of the roots (by volume key) and the folders under a disk are not changed (owner, 2026-12-11; T522) |

**K6d: offline images, Locate Folder and This Volume Moved**

| # | Question | Answer (as proposed) |
|---|---|---|
| K-Q90 | Hits on a disk not connected (**replaces K-Q57**) | Shown with an **Offline** mark and the catalog's thumbnail. The preview shows the thumbnail enlarged with a text that the disk is not connected. The text has a dark plate, so it can be read over a bright picture (owner, 2026-12-12). A disk with no catalog folder left is named by its volume key (owner, 2026-12-12). "Open in {name}", ratings and every write are refused with "Volume not connected" (§3.7) |
| K-Q91 | Locate Folder… | For a catalog folder shown as "not found", the user picks its new place on the same disk. The catalog moves the rows of the folder and its subfolders without reading them again; a file whose size or mtime differs is read again |
| K-Q92 | This Volume Moved to… | A disk under a new id (for example formatted and restored) takes over the old disk's rows; a row is kept only where the path and size match, otherwise the image is read again. A single moved file is not suggested in K6 (§3.5's suggestion goes to `backlog.md`) |
| K-Q108 | A write on a batch that mixes images on connected disks and on disks not connected (**with K-Q90**) | The write goes to the images on connected disks. The others are skipped, and the status line says how many, for example "3 images skipped: their disk is not connected" (owner, 2026-12-11, edge cases) |
| K-Q109 | An offline image without a thumbnail (**with K-Q90**) | Indexed before K6b, or the thumbnails file damaged: the cell shows the Offline mark on a plain placeholder, and the preview says there is no thumbnail (owner, 2026-12-11) |
| K-Q110 | A disk under two ids or not found (**with K-Q90**) | A disk that several connected drives claim (`Conflict`) counts as not connected, with the text "disk not unique" where "disk not connected" would stand. A folder not found on a connected disk is treated as K6c does (owner, 2026-12-11) |
| K-Q111 | A disk connected while a tab is open (**with K-Q90**) | Its images become ordinary images the next time the tab's query runs; the tab is not closed (owner, 2026-12-11) |
| K-Q112 | Locate Folder…: refusals and the move (**with K-Q91**) | Refused with a text: a new place on another disk ("pick a folder on the same disk"); a new place the catalog already holds; a place that would take a folder out of every catalog root. A catalog root that is moved stays in the list of catalog folders under its new path, sorted as the others (made clear by the owner, 2026-12-12; before: "keeps its place in the list"). The whole move is one transaction, so it is made in full or not at all. Afterwards the files are checked: a file whose size or mtime differs is read again in the background; a file not found is marked Missing, never deleted (owner, 2026-12-11) |
| K-Q113 | This Volume Moved to…: refusals and the rows (**with K-Q92**) | Refused when the new disk already has rows in the catalog (merging two disks is not part of K6). A row whose path or size does not match is read again; until then it is listed as an ordinary image of the new disk (owner, 2026-12-11) |
| K-Q114 | Both commands while the catalog is updated (**with K-Q91, K-Q92**) | Refused with "The catalog is being updated" while an index or a change check runs, so no write is under way during the move (owner, 2026-12-11) |
| K-Q115 | Where Locate Folder… is (**with K-Q91**) | In the right-click menu of the folder's row in the library's Catalog section, when the row says "(not found)". The move is made at once. Not on Settings' page Catalog, and a plain click on the row is unchanged (owner, 2026-12-12) |
| K-Q116 | Which folders Locate Folder… is for (**with K-Q91**) | Only catalog folders (the folders chosen under Catalog Folders) that are not found. A folder below a catalog folder that was moved outside RawStride is handled as before: the change check reads its images at the new place and marks the old rows Missing (owner, 2026-12-12) |
| K-Q117 | Locate Folder…: a wrong folder (**with K-Q112**) | RawStride looks for a selection of the catalog folder's images in the new place. When none of them is found, the move is refused with a text and nothing is changed. When at least one is found, the move is made without a question. An image is found when a file with its name **and its size** is there. A wrong folder that is accepted all the same, for example a copy on the same disk, is a known limit: the user renames that folder outside RawStride, and the row is "(not found)" again (owner, 2026-12-12) |
| K-Q118 | Where This Volume Moved to… is, and how the new disk is picked (**with K-Q92**) | In the right-click menu of the disk's row in the library's Catalog section, only when that disk is not connected; with both disks connected, the old one is disconnected first. The folder dialog picks the new disk: a folder picked on it stands for the whole disk. Not on Settings' page Catalog (owner, 2026-12-12) |
| K-Q119 | This Volume Moved to…: a wrong disk (**with K-Q113**) | RawStride looks for up to 200 of the old disk's images at the same place on the new one, by name and size. When none is found, the move is refused with a text and nothing is changed. Otherwise a question shows how many were looked for and found, and the move is made only when it is confirmed. A disk with catalog folders but no images in the catalog has nothing to look for: the question says so, and the move is made when confirmed. A wrong disk that was confirmed is disconnected, and the command is used again on its row; one that cannot be disconnected (an internal disk) is a known limit: its catalog folders are removed in Settings and the right disk's are added again, which reads the images again (owner, 2026-12-12) |
| K-Q120 | This Volume Moved to…: a file with the same size and another mtime (**makes K-Q92 and K-Q113 clear**) | The row is kept and shown at once, and the file is read again in the background, as at Locate Folder… and every change check. A restore that did not keep the files' times therefore reads the whole disk again (owner, 2026-12-12) |
| K-Q121 | A disk mounted in a folder, without a drive letter (**§5.2, T456's review**) | Still refused as a catalog folder, with the text that asks for a letter in Windows' Disk Management; accepted for good (owner, 2026-12-12) |

Decided by the owner after a review of the search (2026-12-12):

| # | Question | Answer |
|---|---|---|
| K-Q122 | What the value lists of "Filter…" count in a catalog tab (**changes K-Q60**) | The images of the tab's own selection: its folder with every folder below it, its month, No Capture Date, Last Import or Missing. In Catalog and All Photos the whole catalog, as before. The search text, the stars, the labels and the other rows do not narrow the counts (owner, 2026-12-12; T540) |
| K-Q123 | The name of a month's tab whose Capture Date row is gone (**with K-Q81**) | The tab changes its name when the month's row is no longer in its filter, for example after Show All: it is then named All Photos. A click on the month puts the row and the name back, as K-Q81 says (owner, 2026-12-12; T540) |

2026-12-12 (owner, K6d chain 1's hand check, offline images, T524–T529): OK, all five points in
T529's log.

2026-12-12 (owner, K6d chain 2's hand check, Locate Folder…, T531–T533): OK, the points in
T533's log.

2026-12-12 (owner, K6d chain 3's hand check, This Volume Moved to…, T536–T538): OK, the
points in T538's log. K6 is done.

Split: Opus throughout (more than one crate, background work); each part its own chain, with cold
reads and a chain review. Edge cases (`docs/tasks/reviewing.md` §6) are answered per part when its
tasks are written: one image and a batch, the import, a missing value, a write or a move that fails
halfway, and what the user sees when it goes wrong. The new names (K-Q9) are checked against the
glossary with the tasks.

### 5.8 Folders | Catalog: the catalog as a place of its own (decided by the owner, 2026-12-13)

After K6 the owner found the catalog a search tool beside the folders rather than a place to work
in, as the sketches of 2026-11-19 showed. The owner's walkthrough, a sketch of 2026-12-13 (in
words): one window in three states. The catalog off: as today. The catalog on, Folders: the same.
The catalog on, Catalog: the library shows All Photos with its years, Last Import, Missing and the
disks; the tab is All Photos; a search for `fiskgjuse` lists hits from many folders. Step K9 (§6).

| # | Question | Answer |
|---|---|---|
| K-Q124 | The switch | With the catalog off nothing changes. With it on, the library has a switch **Folders \| Catalog** at its top. Folders: the program looks and works exactly as with the catalog off. Catalog: the Folders section is gone and only the Catalog section is shown, and the search box searches the catalog without a command of its own. Apart from where the images come from, a catalog tab and a folder tab behave the same (owner, 2026-12-13). Between the switch (T619) and T620, Search the Catalog in Folders still opens a catalog tab among the folder tabs; accepted for that time (owner, 2026-12-19, T619's cold read) |
| K-Q125 | The tabs | Each mode has its own tabs; switching back shows the mode's tabs as they were left (owner, 2026-12-13). A catalog place (All Photos, a folder, a month) whose tab is open only in the other mode's tabs shows that mode with the tab active, instead of opening a second tab (owner, 2026-12-19, T610). A hidden catalog tab follows the catalog's changes when it is shown again, as it was marked while hidden; switching modes sends no follow of its own (owner, 2026-12-19, T624's cold read) |
| K-Q126 | The cap of 10,000 hits (**changes K-Q59 and K-Q94**) | **Ids changed to paths, stored compactly, by the owner, 2026-12-18 (below the table); the memory limit also holds with every image marked.** Removed: a catalog tab holds the ids of every hit in its sort order, and fetches values and thumbnails for the rows shown (§3.2's original idea). Measured on 500,000 made-up images, as the map (ADR 0028 L-Q22): a tab with every hit opens in at most 2 s, its memory stays under 100 MB, and scrolling is as quick as in a folder tab (`latency.ps1`); a limit not met is the owner's choice (owner, 2026-12-13) |
| K-Q127 | What the search box searches in Catalog | What the tab shows: All Photos the whole archive, a folder's tab that folder and every folder below it, a month's tab that month (owner, 2026-12-13) |
| K-Q128 | Images outside the catalog folders | Reached only in Folders. A folder opened from outside (File ▸ Open Folder…, File Explorer, a drop) opens as a catalog tab when it lies in a catalog folder; otherwise the program switches to Folders and opens it there (owner, 2026-12-13). A folder or image RawStride is started with (from File Explorer or the command line) opens at once in Folders, as before, and the saved mode Catalog is then not restored; it is not held until the catalog has opened (owner, 2026-12-19, T621's cold read) |
| K-Q129 | An import | In Catalog, an import into a catalog folder opens Last Import; an import outside the catalog folders opens in Folders, as today. In Folders everything is as today (owner, 2026-12-13). In Catalog the import dialog opens without a switch, however it is started; the choice is made when the first image is placed. Last Import opens once the catalog has confirmed that the new import has begun, so it never shows the previous import, and fills as the images come; if the catalog refuses the new import at once, the import goes to Folders as today; if the confirmation fails later, the program stays in Catalog, Last Import is not opened and the catalog's write error shows in Tasks as today, the images staying in their folders (owner, 2026-12-19, T622's second cold read). It also goes to Folders as today when Last Import is open only in Folders' tabs (the switch is held during an import), and when the destination lies in a catalog folder not connected or above a catalog folder: Last Import only for a destination inside a connected catalog folder (owner, 2026-12-19, T622's cold read). If Catalog is no longer shown during an import that stayed there (the catalog turned off), the rest of the import goes on as in Folders: its folders open in folder tabs, also those that already got images. A confirmation that comes when Catalog is no longer shown, or when Last Import is open only in Folders' tabs, opens nothing and never switches the mode (owner, 2026-12-19, T622's review) |
| K-Q130 | The mode at start | The mode last used: in Catalog All Photos opens, in Folders the start is as today; with the catalog off always as today (owner, 2026-12-13). The saved mode applies only when the catalog opens at the program's start, not when it is turned on in Settings; the start does not switch to Catalog if, before the catalog has opened, the switch was used, a folder was opened (also from the command line), a move, a delete or an import runs, a dialog is open or the preview is shown. The mode is saved only when the owner chooses it (the switch, View ▸ Folders or Catalog, Search the Catalog), never when the program shows Folders by itself (owner, 2026-12-19, T620's cold read) |
| K-Q131 | Search the Catalog (**changes K-Q52**) | Kept, with its key. In Folders it switches to Catalog and searches there; in Catalog it puts the cursor in All Photos' search box (owner, 2026-12-13) |
| K-Q132 | Go to Folder (**renames §5.5's command**) | Renamed **Show in Folders**: it switches to Folders and opens the folder with the image current. The other way, **Show in Catalog** for an image in a catalog folder (owner, 2026-12-13). Show in Folders is greyed while a move, a delete or an import runs, as the switch; an image it cannot open (its disk not connected) is refused before the switch, the catalog tab staying shown with today's message. Show in Catalog into a Catalog set without tabs opens only the folder's tab, not All Photos as well; a reused catalog folder tab has its search and filter cleared, as a reused folder tab has, so the image is not hidden; the image waiting for the tab's answer is dropped when the user moves to another image in that tab first (owner, 2026-12-19, T611's cold read) |
| K-Q133 | The catalog cannot be used (another window, a migration, damage) | The switch is shown but held on Folders, with the reason as a tooltip, in today's texts (K-Q85, K-Q27) (owner, 2026-12-13). A search answered after the catalog was turned off or could no longer be used is dropped, and its tab stops searching and shows the text a search shows when the catalog cannot be used (owner, 2026-12-19, T624's cold read). The switch is also held on Folders while an import runs, without a text of its own, as while a move or a delete is busy, so no folder tab the import opens enters the Catalog tabs (owner, 2026-12-19, T619's cold read) |

"The same" (K-Q124) also needs, taken up when K9's tasks are written: Delete Rejected in a catalog
tab (K-Q153); a catalog tab that follows changes without F5 (K-Q56, K-Q152); renaming and moving folders in the
catalog tree (ADR 0035); and K8's original and export as one image.

**Ids or paths in a catalog tab: paths, stored compactly (decided by the owner, 2026-12-18;
raised 2026-12-13; changes K-Q126).** K-Q126 said the tab holds ids, while K-Q56 chose paths
because ids are not stable: `images.id` is an `INTEGER PRIMARY KEY` without `AUTOINCREMENT`, so a
removed image's id can be given to another one, and Start a New Catalog… starts the ids again; a
command in an open tab could then reach the wrong file. The tab therefore identifies its images by
path, stored compactly: each folder once (its disk by the volume key, not the drive letter, so a
disk that gets another letter is followed as K-Q20 says), and per image its folder and file name.
It fetches values and thumbnails only for the rows shown. At worst a command reaches a file that is
no longer there and is refused, as today. K9 measures the memory with every image of All Photos
marked (Ctrl+A) as well, since the marking and the commands work with whole paths; K-Q126's limit
of 100 MB holds for that too, and a limit not met is the owner's choice. Weighed against stable
ids (never reused, and the catalog's own identity): about 2 MB instead of an estimated 25–40 MB,
but a migration rebuilding `images` and a translation from id to path in every command.

**The hit list's share of the 2 s (decided by the owner, 2026-12-18, after T602's measurement).**
Reading the compact hit list from the catalog (`Reader::hit_list`) takes at most 1.5 s as the
median of five on 500,000 made-up images, so the tab keeps 0.5 s of K-Q126's 2 s. T602 measured
1.6–2.5 s (the search text `a` the slowest); T614 makes it faster before T608 measures the whole
tab.

**T608's measurement of K-Q126 (accepted by the owner, 2026-12-19).** On 500,000 made-up images
the All Photos tab opens in 1.1 s (median of five; limit 2 s) and holds 53 MB, 61 MB with every
image marked. With the paths of every marked image built, as a command over them builds them, it
holds 103 MB, 3 MB over the 100 MB limit; the owner accepts this. The Map view over the same
images is ADR 0028 L-Q22's. `latency.ps1` is run with the owner at the end of K9.

**K9's `latency.ps1` run of K-Q126 (owner's decision, 2026-12-20).** Scrolling the contact sheet a
row at a time (the down arrow) in the All Photos tab of 500,000 made-up images first changes the
screen after 161 ms (median), against 55 ms in a folder tab of about 90 images, so scrolling is
not as quick as in a folder tab. The owner does not accept this: a task is added to K9b after
T618 that makes scrolling in All Photos as quick as in a folder tab, measured again with
`latency.ps1`; it starts by measuring where the time goes. The Map view open in All Photos does
not slow a folder tab's preview (5.4 ms against 5.3 ms, ADR 0028 L-Q22). **Which moves (owner,
2026-12-20, T625's cold read):** as quick as in a folder tab are the plain moves and a Shift move
of a row or a page; a Shift move that marks hundreds of thousands of images (Shift+End in All
Photos) may take longer and becomes a known limit, since the marking stays exactly as it is.
**T625's `latency.ps1` run (accepted by the owner, 2026-12-20).** After T625, the down arrow in
the All Photos tab of 500,000 made-up images first changes the screen after 49.9 ms (median),
against 49.4 ms in the folder tab of about 90 images measured the same day, and Shift+down arrow
after 52.9 ms: scrolling All Photos is as quick as a folder tab, and K-Q126 is met.

| # | Question | Answer |
|---|---|---|
| K-Q152 | Changes while a catalog tab is open (**changes K-Q56**, from K-Q124's "the same") | The tab follows the catalog without F5: newly indexed images appear in their place in the sort order and removed ones leave; the marking, the current image and the scroll position stay, as in a folder tab when the folder watch sees new files (owner, 2026-12-18). Images a move or a delete took out of the tab never come back from an answer read before it: such an answer is thrown away and the tab asks again (owner, 2026-12-19, T609's review) |
| K-Q153 | Delete Rejected in a catalog tab | Acts on the tab's images; in All Photos that is the whole archive. The confirmation says how many images in how many folders. Images on a disk that is not connected are not counted (owner, 2026-12-18) |
| K-Q154 | Ctrl+A and Apply to All Marked over very many images | As in a folder tab: the confirmations and progress that exist, no new cap (owner, 2026-12-18) |
| K-Q155 | A Missing image in a tab that follows the catalog (raised by the cold reads of K9's tasks) | It stays in the tab with its mark until F5 or a new search, as today (K-Q83); only images removed from the catalog leave (owner, 2026-12-18) |
| K-Q156 | The Map view while the tab follows new images (raised by the cold reads) | When the map shows all places, it does not fit itself again as images come in: it stays where it is until the user steps, clicks or uses Show All, as L3-Q17 (owner, 2026-12-18) |
| K-Q157 | Back to Folders with the library column hidden or collapsed (raised by the cold reads) | The View menu has two items, "Folders" and "Catalog", the shown mode ticked, held as the switch is (K-Q133), with no default key (owner, 2026-12-18) |
| K-Q158 | The delete's folder listing (raised by T612's cold read) | The worker reads each folder once both when it prepares the confirmation and when it deletes; at delete time the folder is read again, never the confirmation's listing, so a sidecar written meanwhile still goes along (owner, 2026-12-19) |
| K-Q159 | The pace of a large delete (raised by T612's cold read) | Unchanged for now: one request per image, about 8 per 50 ms, so 20,000 images take at least about 2 minutes; the measurement shows it, and a change is a task of its own if the owner finds it too slow (owner, 2026-12-19) |
| K-Q160 | The Recycle Bin's capacity for a large delete (raised by T612's cold read) | Checked for the whole delete per drive in T613, where Delete Rejected over the archive comes; until then a known limit (owner, 2026-12-19). T623 since T613 was split (owner, 2026-12-19) |
| K-Q161 | T612's size | Split in two: T612 the worker (each folder read once), T615 the window thread's lookups, the partner list and the measurement, on 10,000 images now and 20,000 in T613 once T608 has removed the cap (owner, 2026-12-19); the 20,000 in T623 since T613 was split (owner, 2026-12-19) |
| K-Q162 | When the delete's kept folder listing is dropped (raised by T612's second cold read) | Only by what changes files: a write (also one sent to the write pool), a move or move back, a new delete preparation, or a delete in another folder; reads keep it (owner, 2026-12-19) |
| K-Q163 | A file made in the folder while the delete runs (raised by T612's second cold read) | Before the kept listing is used again, the folder's modified time is compared with the one read with it; when it differs, the folder is read again, so no sidecar is left behind (owner, 2026-12-19) |
| K-Q164 | A folder that cannot be read while the confirmation is prepared (raised by T612's second cold read) | Each of its images gets the same error, where today only the image whose read failed does; accepted (owner, 2026-12-19) |
| K-Q165 | T615's reach (raised by its cold read) | The pending-write check is made linear also in the rating and turn queues (`ratings.rs`, `orientations.rs`); marking images Missing after failed answers stays one scan per answer, a known limit (owner, 2026-12-19) |
| K-Q166 | The kept folder listing on drives other than NTFS (raised by T612's third cold read) | Kept across requests only on NTFS, whose folder modified time changes when files come or go; on other file systems (exFAT, FAT32 and others) the folder is read again for each image, as today (owner, 2026-12-19) |
| K-Q167 | A sidecar made by another program right after one of RawStride's own deletes (raised by T612's third cold read) | A file made within the same clock tick (about 15 ms) after an own delete does not change the folder's stored time and is left in the folder; accepted, a known limit (owner, 2026-12-19) |
| K-Q168 | The confirmation's list of partners (raised by T615's cold read) | At most 10 names, then the number of the others: "These image files of the same name go along: {names} and {n} more." (owner, 2026-12-19) |
| K-Q169 | A stand-in for the Recycle Bin in the measurement (raised by T615's cold read) | Kept in the program, hidden, used only by the ignored measurement, limited to the temporary folder and turned off when it ends; recorded as the one exception in ADR 0018 §2.6 (owner, 2026-12-19) |
| K-Q170 | The real Recycle Bin's cost (raised by T615's cold read) | The delete's measurement (T615, since its split T616) adds a run by hand of 100 images with the real Recycle Bin, so the owner's limits know the cost per image (owner, 2026-12-19) |
| K-Q171 | A failed image that another group took along, when its own group sent some files to the Recycle Bin first (raised by T615's review) | The image is not counted as failed, but the files its own group sent to the Recycle Bin count as deleted: they leave the tabs, the metadata cache and Undo like any other deleted file; before T615 they were dropped with the image and stayed in the list until the folder was read again (owner, 2026-12-19) |
| K-Q172 | The delete's limits after its measurement (T616: 10,000 images in 1,000 folders took about 17 s to the confirmation; the real Recycle Bin took about 36 ms per image, so about 6 minutes for 10,000) | Accepted as measured, with no limit, warning or cap on the number of images: the confirmation already names it, and the window keeps answering. The pace stays as in K-Q159: Windows' Recycle Bin, not the request queue, is what takes the time. T613 confirms it on 20,000 (T623 since T613 was split, 2026-12-19) and the owner's hand check judges it; if it is too slow in use, a task first measures what one Windows call costs, and ADR 0018 §2.9 (one call per group) changes only if that shows it helps (owner, 2026-12-19). K-Q174 keeps it: one confirmation, no second one (owner, 2026-12-19) |
| K-Q173 | A RAW+JPEG partner not in a catalog tab's list (raised by T613's cold read) | Before the confirmation opens, the catalog is asked whether the partner is rejected; a pair where both are rejected is deleted. A partner the catalog does not have, or a lookup that fails, counts as not rejected, and the image is refused as today (B-Q16) (owner, 2026-12-19) |
| K-Q174 | Deleting thousands of images by mistake (raised by T613's cold read) | One confirmation, the one that exists: nothing is moved before its Delete, which names how many images (K-Q153); no second confirmation, also over many images (owner, 2026-12-19). A second one over 1,000 images was approved earlier the same day on the reviewer's proposal, which did not say that the first confirmation already exists; withdrawn by the owner once that was explained. The loss of images when the Recycle Bin is too small is K-Q175's |
| K-Q175 | A delete larger than the Recycle Bin (T623's open question, K-Q160) | Before anything is moved, the whole delete's size per drive is compared with what that drive's Recycle Bin holds; when it does not fit, nothing is moved, and the program says the delete's size and the bin's and suggests deleting fewer images at a time, for example a folder at a time. Whether what the bin already holds is counted is settled in T623, after checking that it can be read (owner, 2026-12-19). Settled at T623's cold read (owner, 2026-12-19): what the bin already holds is not counted, only the delete's own size per drive against the capacity (it can be read, `SHQueryRecycleBinW`, but counting it would refuse until the bin is emptied); a size equal to the capacity fits, as the per-group check; the text names the drive; that the sum counts file sizes while the bin also counts the space on disk and its own index per item is accepted as a known limit |
| K-Q176 | The image's folder in Catalog (raised by K9's hand check) | In a catalog tab that is not the image's own folder's tab (All Photos, a month, a folder above it, Last Import, Missing), the image's right-click menu and the Image menu have **Show Folder in Catalog**, under Show in Folders: it opens the image's folder as a catalog tab with the image current, staying in Catalog, and marks the folder's row in the library's Catalog section. A tab already open for the folder is used, its search and filter cleared as K-Q132's; it works for a disk not connected, from the catalog; greyed while a move, a delete or an import runs, as the switch. A task at the end of K9b (owner, 2026-12-20). **Changed by the owner, 2026-12-20 (T626's cold read):** only in the right-click menu, not in the Image menu (which has no Show in Folders); a newly opened tab shows the contact sheet as Show in Catalog's does, a reused tab keeps the view; the rows above the folder's row are opened and the library scrolls to it (a closed Catalog section or hidden left column is not opened) |
| K-Q177 | A subfolder gone from the disk (raised by ADR 0035 FO5's hand check; **with K-Q36, K-Q116**) | It is still not removed by itself, since it can have been moved or renamed. In the library's Catalog section it says "(not found)", and its right-click menu has **Remove from Catalog…**, which removes the folder and its subfolders from the catalog after a question that names how many images. Folders on a disk not connected are not affected (owner, 2026-12-22; T663) |
| K-Q178 | Remove from Catalog… on a missing folder while the catalog is being updated (raised by T663's hand check; **with K-Q177**) | It works also while the catalog is being updated or the update is paused, and the folder is removed at once, without waiting for the update. The cost: a folder that comes back on the disk during the same update has its images in the catalog again only at the next check, and no longer in Last Import (owner, 2026-12-22; T666) |

### 5.9 Original and export as one image in a catalog tab (decided by the owner, 2026-12-13)

RawStride does not edit; the export from the editing program lies beside its original as a file of
its own. A folder tab already pairs them (ADR 0029 P3–P4: a confirmed export is hidden under its
original, the marks, Shift+R), but a catalog tab does not (K5: the editor files would be read per
folder on the window thread), so in a catalog search the original and its export are two unrelated
images, and the catalog feels like a register of RAW files rather than the archive of the finished
pictures. Step K8 (§6).

The walkthrough, agreed by the owner 2026-12-13: the owner culls a new folder as today and sees the
RAW files, since nothing is edited yet; sends the best to the editing program and exports. Back in
RawStride, the cells show the finished picture instead of the RAW, with the export mark in the
corner; the export file is not a cell of its own. A month later a catalog search for `fiskgjuse`
shows each subject once, the edited ones as finished pictures. In "Filter…", Exported: yes gives
only the finished ones, and no what still waits for editing. Shift+R switches the preview between
original and export, as in a folder tab. An image on a disk not connected still shows the finished
picture from the catalog's thumbnails. Rating and keywords act on the original as before; the
export is only shown. The finished picture as the thumbnail is part of K8 (owner, 2026-12-14,
below); the "Filter…" rows are not, and wait in `backlog.md` ("Searching on exports") until after
ADR 0028's map, so the hand check leaves out the walkthrough's sentence on "Filter…".

**The finished picture as the thumbnail moves into K8 (owner, 2026-12-14).** The walkthrough and
K8's scope disagreed (raised 2026-12-13): the walkthrough has the cells and a catalog search show
the finished picture, also for a disk not connected (K-Q137), while K8 as first written would
hide the export under its original and show the RAW with the export mark. The owner chose to
move the thumbnail (the former row 1 of `backlog.md`'s item) into K8, for folder tabs and catalog
tabs alike, rather than rewrite the walkthrough. Its questions are K-Q141–K-Q147 below.

**K8 in three parts (owner, 2026-12-14)**, each a chain of its own, written when the part before is
done:
- **K8a** the catalog keeps the links: the schema change, the profiles' patterns when indexing,
  `xmpMM:PreservedFileName`, the change check and a changed profile (K-Q134, K-Q138, K-Q139);
  nothing new on screen; no hand check of its own, checked with K8b.
- **K8b** the catalog tab: the export hidden under its original, the marks from the catalog,
  Shift+R and Show Exports as Own Images there, the edge cases (K-Q135, K-Q136, K-Q140, K-Q148,
  K-Q149); the owner's hand check.
- **K8c** the finished picture as the thumbnail, in folder and catalog tabs, offline too (K-Q137,
  K-Q141–K-Q147, K-Q150, K-Q151); the owner's hand check against the walkthrough above.

| # | Question | Answer |
|---|---|---|
| K-Q134 | What the catalog keeps | When indexing, the catalog matches the editor profiles' patterns against the folder's file names it already lists, and keeps whether an edit file exists with its mtime, and the link from an export to its original. The export's `xmpMM:PreservedFileName` is read with its other metadata. No edit file is ever opened (ADR 0029 §2.2) (owner, 2026-12-13) |
| K-Q135 | The export in a catalog tab | Hidden under its original, as in a folder tab (P-Q27); only a confirmed export is hidden. View ▸ Show Exports as Own Images applies here too (owner, 2026-12-13) |
| K-Q136 | The marks in a catalog tab | The same three marks as in a folder tab, read from the catalog, not from the disk; this removes K5's reason (files read on the window thread) (owner, 2026-12-13) |
| K-Q137 | Offline | The export is itself an indexed image with its own stored thumbnail, so an image on a disk not connected shows the finished picture with nothing new stored (owner, 2026-12-13) |
| K-Q138 | Keeping up | The change check sees a new or changed edit file as it sees a sidecar (K-Q31); the watcher of open folders and RawStride's own writes follow as before (K4). An export in a folder outside the catalog folders is not linked (a known limit) (owner, 2026-12-13) |
| K-Q139 | A profile changed in Settings | The links are counted again at the next change check; the page Catalog says that Update Catalog is needed. No file is read again, only listed (owner, 2026-12-13) |
| K-Q140 | Edge cases | An export deleted: the original loses the mark at the next check. An original missing while its export exists: the export is shown as an image of its own. A RAW+JPEG whose export names the RAW: linked to the RAW (P-Q26). With the catalog off nothing of this applies (owner, 2026-12-13) |
| K-Q141 | The thumbnail's setting | **View ▸ Show Exports on Thumbnails**, after Show Exports as Own Images, on by default; it applies only while a profile is active (owner, 2026-12-14) |
| K-Q142 | Which export the thumbnail shows | Only a confirmed export (its `xmpMM:PreservedFileName` names the original), so a camera's JPEG is never shown as the finished picture; with several programs' exports, the first program's, as with Shift+R (P-Q30); a confirmed export in a subfolder counts too (owner, 2026-12-14) |
| K-Q143 | Where it is shown | The contact sheet and the filmstrip; the preview shows the original until Shift+R, as today. The export mark is drawn as before and tells that the cell shows the export; the tooltip over the marks names the export file (owner, 2026-12-14) |
| K-Q144 | In a folder tab | The export's thumbnail is made as any thumbnail; until it is ready the original's is shown, so the cell is never empty (owner, 2026-12-14) |
| K-Q145 | In a catalog tab and offline | The export's stored thumbnail in the catalog (K-Q137); an export not yet indexed gives the original's thumbnail (owner, 2026-12-14). **A connected image (owner, 2026-12-14, writing K8c's tasks T571–T573):** the export is shown as its original is shown in a catalog tab: the stored thumbnail until the one made from the file is ready, then that one; offline only the stored one |
| K-Q146 | An export deleted, written again or unreadable | Deleted: the original's thumbnail again at the next listing or check. Written again: the new picture at the next change seen (as P-Q34). Unreadable: the original's thumbnail and a line in the log, no message (owner, 2026-12-14) |
| K-Q147 | With the other settings and commands | With Show Exports as Own Images on, the original shows its own picture (otherwise two cells would look the same). Rating, label, Delete and Rotate act on the original; a turn is therefore not seen on the export's thumbnail, only in the preview and with the setting off (owner, 2026-12-14). **A turn on a cell showing its export (owner, 2026-12-14, K8c's hand check):** the status line says that the original was turned and the export's picture is unchanged; the export file is never turned |
| K-Q148 | An export in a subfolder, a hit of its own in a catalog tab (raised by the chain review of T562–T565) | Hidden under its original too, as one in the original's own folder: only when confirmed (its `xmpMM:PreservedFileName` names the original) and its original is among the tab's hits; otherwise it is an image of its own. So each subject is shown once also when a profile exports into a subfolder. A folder tab never lists a subfolder's files, so nothing changes there (owner, 2026-12-14, writing K8b) |
| K-Q149 | The inspector's Edits in a catalog tab | Read from the catalog's links, as the marks and Shift+R are (K-Q136), never from the disk, so the marks and Edits always agree; an image on a disk not connected shows its Edits too. What is shown is the catalog's state at its last check (owner, 2026-12-14, writing K8b) |
| K-Q150 | The export on the thumbnail with View ▸ Edit Marks on Thumbnails off (raised by the chain review of T571–T573) | Accepted: the cell shows the export also then, with no mark or hover text naming it. Show Exports on Thumbnails is a setting of its own that can be turned off (owner, 2026-12-14, writing K8c) |
| K-Q151 | "The first program's" export in K-Q142 (raised by the chain review of T571–T573) | The first program whose export is confirmed, so an export that is not confirmed is never shown as the finished picture. Shift+R keeps showing the first program's linked export (P-Q30); the two differ only when the first program's export is not confirmed (owner, 2026-12-14, writing K8c) |

On the map (ADR 0028 L-Q20): the pair is one pin, the original's, and a position is written to the
original only. K8 needs a schema change and one re-read of every image; the whole, with the
points left in `backlog.md`, was estimated at about 12–20 Opus tasks (unmeasured).

**Only the exports are read again (owner, 2026-12-14, writing K8a's tasks T562–T565).** Instead
of one re-read of every image, an image is read again only when a profile links it as an export
and its `xmpMM:PreservedFileName` was never read (indexed before schema 6), once; every read
after schema 6 stores the value. A profile added later therefore has the exports it links read
once if their value was never read, a narrow exception to K-Q139's "No file is read again".
The links themselves are counted from the listing at every change check, without reading any
image.

### 5.10 Smart collections, the quick collection and value columns (K10; decided by the owner, 2026-12-23)

A smart collection is a saved search, not a saved set of images: it keeps its rules, and its images
are found in the catalog, so an image enters or leaves it as its values change. The quick collection
is the opposite: a set of images picked by hand. Smart collections as a library section of their own,
each with a name the user gives, were decided on 2026-12-21; value columns and a quick collection
were added to K10 on 2026-12-22.

**The walkthrough (the step's goal, approved by the owner, 2026-12-23):**

- *Morning.* RawStride starts in Catalog. Below the Catalog section is the section Collections, each
  row with a number: a group Birds with the collections Osprey and White-tailed Eagle under it, and
  the collections Five stars last year, No description and Export again.
- *Opening one.* A click on No description opens a tab with its images, from every folder and disk.
  The photographer writes descriptions; each image leaves the list when it has one, and the number
  goes down.
- *Making one.* The plus sign opens a window: a name, whether all, any or none of the rules must
  match, and the rules. The next import's ospreys enter Osprey by themselves once they have the
  keyword and the stars.
- *From what is shown.* A search with stars and a filter in a catalog tab is saved as a smart
  collection; the window opens filled in.
- *Picking by hand.* For an exhibition the photographer goes through several years and presses one
  key for each image wanted. The image gets a small mark. The quick collection holds 23 images from
  nine folders, is still there the next day, and is emptied when the work is done. No image file is
  changed.
- *Looking without knowing what for.* The value columns are turned on above the images: date, camera,
  lens and file type, with counts. A click on 2025 and on a lens narrows the images and the other
  columns' counts, together with the search text, the stars and the labels. What is found can be
  saved as a smart collection.

Ordinary named collections of picked images are not part of K10 (K-Q7).

**Smart collections (K10a):**

| # | Question | Answer |
|---|---|---|
| K-Q179 | The section | **Collections**, below Catalog and collapsible, shown only in the mode Catalog (K-Q124); it holds the smart collections, their groups and the quick collection. Each row shows its name and number of images. A click opens a catalog tab, as All Photos does |
| K-Q180 | The rules | A smart collection searches the whole catalog, over every folder and disk, unless the user adds a Folder rule. A window of its own with a name, **Match** All, Any or None of the rules, and one row per rule. The fields are those of "Filter…" and also Rating (Rejected included), Label (No Label included), Folder (with its subfolders) and any text (the search box's fields). At least one rule is needed. "Filter…" itself keeps every row matching (ADR 0022 §2.3). With None, an image without a value is also found: "none of: Keywords contains bird" finds images with no keywords |
| K-Q181 | Changing one | Edit in its right-click menu opens the same window |
| K-Q182 | Filtering in its tab | The search box, stars, labels, "Filter…" and the value columns narrow what the tab shows and never change the collection. Show All shows the whole collection again |
| K-Q183 | Saving what a tab shows | A command opens the window filled in with the tab's search, stars, labels and filter rows. A folder tab's folder is never filled in, so the collection searches the whole catalog; the cost: it can find more images than the tab showed. A month's tab keeps its month, a capture date rule that can be removed. The command is not available in Last Import, Missing, Could Not Be Read and No Capture Date, which no rule describes, nor in a filtered tab of a collection with Any or None, since that needs groups of rules (K-Q193) |
| K-Q207 | A Folder rule whose folder changes | Renamed or moved by RawStride: the rule follows. No longer in the catalog: the rule finds no images, and the window says that the folder was not found |
| K-Q184 | The name | An empty name, or one already used in the same group (case ignored), cannot be saved, and the window says why |
| K-Q185 | Removing one | RawStride asks first. Only the saved search goes, never an image |
| K-Q186 | The number | The same images the tab shows: those on disks not connected included, Missing images not. It is counted again when the catalog changes. K10a measures this with many collections on a large catalog; if it is too slow, the owner chooses |
| K-Q187 | Storage | A small file beside the program's settings, not in the catalog, so a catalog that is rebuilt or started anew loses no collection and §2's principle holds. A damaged file is left untouched and the user is told. The cost: one more file to back up |
| K-Q208 | A damaged file of collections (**with K-Q187**) | The section says that the collections could not be read and names the file; nothing can be made or changed until the file is mended or moved away and RawStride started again. The cost: the user does that in File Explorer (owner, 2026-12-23, writing K10a's chain) |
| K-Q209 | After Save of a new collection | Its tab opens. While the switch to Catalog is held (an import, a move or a delete runs), a collection saved from Folders is only saved (owner, 2026-12-23, writing K10a's chain) |
| K-Q210 | Removing a collection whose tab is open (**with K-Q185**) | The tab is closed (owner, 2026-12-23, writing K10a's chain) |
| K-Q211 | Locate Folder… and This Volume Moved to… (**with K-Q207**) | A Folder rule follows, as the catalog's rows do, although the folder was moved outside RawStride (owner, 2026-12-23, writing K10a's chain) |
| K-Q212 | The command of K-Q183 | **Save as Smart Collection…**, in the Catalog menu and in View ▸ Filter, without a default key; from a folder tab as well as a catalog tab (owner, 2026-12-23, writing K10a's chain) |
| K-Q213 | The numbers' limits (**with K-Q186**) | On 500,000 images: one collection's number within 0.5 s, 20 collections' within 5 s. A limit not met is the owner's choice (owner, 2026-12-23, writing K10a's chain). **Measured in T670, not met, and accepted by the owner, 2026-12-23:** one collection 0.13–0.94 s, all 20 9.6 s. The cost: an opened tab can wait up to about a second more while a number is counted. The count can be made faster later. **Changed by the owner, 2026-12-30, after T718's measurement of groups:** a running count is stopped when a tab is opened and made again afterwards, for collections and groups alike. The cost: a number can come later |
| K-Q214 | A new folder with the old folder's name (raised by K10a's chain review; **with K-Q207**) | A Folder rule means the folder at a place on a disk. If the folder was deleted, or renamed by another program, and a new folder later gets the same name in the same place, the collection shows the new folder's images. Accepted: it is rare, the window shows the folder's path, and no image file is changed (owner, 2026-12-23) |
| K-Q215 | The number and an open tab (raised by K10a's second chain review; **with K-Q155 and K-Q186**) | Once it has been counted again the number is right, but an open tab can differ from it until F5 or a new search, in two more cases than K-Q155's: a Missing image found again is in the number but not yet in the tab, and an export that an update has just linked to its original is no longer in the number but still in the tab. Accepted (owner, 2026-12-23) |
| K-Q216 | Counting while the numbers are not seen (raised by T673's cold read; **with K-Q186 and K-Q213**) | The collections are counted only while their numbers are seen: in the mode Catalog, with the section Collections open and the library column shown. The cost: when the section is seen again the numbers can be old until they have been counted again, up to about 10 s for 20 collections on 500,000 images (owner, 2026-12-23) |
| K-Q217 | A save that cannot succeed while the collection's window is open (raised by T674's cold read; **with K-Q180 and K-Q208**) | If the catalog is lost, or another program changes the file of collections, while the window is open, the window says why it cannot save and what to do: close it and turn the catalog on in Settings, or start RawStride again. The cost: what was typed is lost and is typed again; nothing already saved is lost (owner, 2026-12-23) |
| K-Q218 | A Folder rule's new place that cannot be saved while RawStride closes (raised by T704's cold read; **with K-Q207**) | A dialog names the collections, as the one for image changes that were not saved does; it is shown only when this has happened. The cost: one more dialog to close (owner, 2026-12-25) |
| K-Q219 | A folder renamed or moved after another program changed the file of collections (raised by T704's cold read; **with K-Q207 and K-Q217**) | RawStride does not write over the other program's file. A message names the collections and says that their folder must be chosen again once the file has been read again. The cost: the user chooses the folder (owner, 2026-12-25) |
| K-Q220 | RawStride closed in the moment a folder is renamed or moved (raised by T704's cold read; **with K-Q207**) | Accepted: the folder can get its new name without the catalog being told, and the rule then points to the old one. The window says that the folder was not found, and the user chooses it again (owner, 2026-12-25) |
| K-Q221 | Saving from the tab of a folder that is not in the catalog (raised by T705's cold read; **with K-Q183**) | The window says "This folder is not in the catalog, so its images will not be found." The collection can be saved all the same. The cost: one more line, in that case only (owner, 2026-12-25) |
| K-Q222 | Saving from a folder's tab in Folders when the folder is in the catalog (raised by T705's cold read; **with K-Q183**) | Accepted, without a text: images that the catalog has not read yet come when they are read, and an export that the folder's tab hides under its original can be shown when the original does not match. The cost: the number can differ from the folder's without the window saying why (owner, 2026-12-25) |

**Groups in the list (K10e):**

| # | Question | Answer |
|---|---|---|
| K-Q188 | What a group is | A row that holds smart collections and other groups, at any depth. It has no rules of its own, and the collections under it inherit nothing |
| K-Q189 | Opening a group | A click on its name unfolds it and opens a tab with the images of every collection in it, each image once; the arrow only folds and unfolds, and a click on the name never folds. Its number counts each image once. An image that no collection in it finds is not shown |
| K-Q190 | Making and moving | The plus sign offers New Smart Collection… and New Group…. The group is chosen in the collection's window, or later with Move to Group… in the right-click menu. No dragging for now |
| K-Q191 | Order and names | Groups first, then collections, each in alphabetical order. The same name may be used in different groups. The unfolded groups are kept over a restart |
| K-Q192 | Removing a group | RawStride asks first. What the group held moves up one level, so no search is lost |
| K-Q223 | Renaming a group | **Rename…** in its right-click menu (owner, 2026-12-29, writing K10e's chain) |
| K-Q224 | Equal names when something is moved (**with K-Q184 and K-Q192**) | When a removed group's content moves up, both keep their names; the cost: two rows can look alike until one is renamed. Move to Group… is refused with the reason when the name is taken there (owner, 2026-12-29, writing K10e's chain) |
| K-Q225 | A group with a collection that cannot be opened, or with none | The tab shows the other collections' images and says what is left out; the row has no number. An empty group's tab says that it is empty, and its number is 0 (owner, 2026-12-29, writing K10e's chain) |
| K-Q226 | Save as Smart Collection… in a group's tab (**with K-Q183**) | Greyed, with the reason: no list of rules describes several collections. The cost: a search within a group cannot be saved (owner, 2026-12-29, writing K10e's chain) |
| K-Q227 | The open tab of a removed group (**with K-Q210**) | It is closed (owner, 2026-12-29, writing K10e's chain) |
| K-Q228 | Where a new group or collection lands (**with K-Q190**) | A Group field in both windows, filled in with the group whose tab is shown, otherwise the top level (owner, 2026-12-29, writing K10e's chain) |
| K-Q229 | A group and a collection with one name in the same place (**with K-Q184**) | Allowed; the triangle tells them apart (owner, 2026-12-29, writing K10e's chain) |
| K-Q230 | The order of the numbers when the catalog changes (raised by T721's cold read; **with K-Q213 and K-Q216**) | One round for all: the collections first, then the unfolded groups, then a pause. The cost: a collection's old number can stay until the groups have been counted too, some seconds in most catalogs, a minute or more with very many images and many unfolded groups. A collection without a number waits only for the count that is running (owner, 2026-12-30) |

**New conditions (K10d), both as rows of "Filter…" and as rules:**

| # | Question | Answer |
|---|---|---|
| K-Q193 | Groups of rules | Not in K10: one rule already takes several values ("Keywords is one of lion, leopard"). They would only add "or" between different fields inside a collection that otherwise needs every rule. In `backlog.md`, taken up if the owner misses them |
| K-Q194 | Moving dates | This Year, Last Year and Last … Days for Capture Date. An image without a capture date does not match. Last … Days counts today and ends with it, so Last 7 Days is today and the six days before. This Year is the whole calendar year. An image dated after today, from a camera with a wrong clock, is therefore found by This Year when the year is right, but not by Last … Days (owner, 2026-12-23, writing T691) |
| K-Q195 | Edits and exports (**with K-Q62**) | Three yes or no rows, **Edited**, **Exported** and **Export Older Than Edit**, in folder and catalog tabs. In the catalog they are as of its last check (K-Q138) |

**The quick collection (K10b):**

| # | Question | Answer |
|---|---|---|
| K-Q196 | The key | Q by default, changeable (ADR 0017 U8); it adds the image or takes it out. With several marked images: if any is not in it, all are added, otherwise all are taken out |
| K-Q197 | Which images | Only images in the catalog. The key also works in Folders and in the preview; for another image the status line says why it was not added |
| K-Q198 | The mark | A small mark in a corner of the thumbnail, in the contact sheet and the filmstrip |
| K-Q199 | What happens to an image in it | Moved or renamed by RawStride: it follows. Deleted by RawStride or removed from the catalog: it leaves. Missing or on a disk not connected: it stays, with that mark. The cost: a file renamed by another program shows as Missing |
| K-Q200 | Keeping and emptying | It is kept over a restart, in a file as K-Q187's, since a set picked by hand cannot be rebuilt from the image files. **Empty Quick Collection…** asks first and names the number; it cannot be undone |

**Value columns (K10c):**

| # | Question | Answer |
|---|---|---|
| K-Q201 | Where | A panel above the images, only in catalog tabs, turned on and off in the View menu |
| K-Q202 | With the other filters | The picks, the search text, the stars, the labels and "Filter…" all apply together, and the picks can be saved as a smart collection |
| K-Q203 | The columns | Up to eight; the field is chosen in the column's heading, and columns are added and removed. At first Capture Date, Camera, Lens and File Type. The choice is kept between sessions. The fields: Capture Date, Camera, Lens, File Type, Keywords, Label, Rating, City, Country, ISO, Aperture and Focal Length |
| K-Q204 | Picking values | Ctrl+click and Shift+click pick several values in a column, and an image matches any of them; picks in different columns must all match. The row All is at the top, with the number of values and of images. Capture Date is a tree of years, months and days, where several can be picked |
| K-Q205 | The counts | They follow the search text, the stars, the labels and "Filter…". A pick narrows every other column's counts, not its own column's. An image without a value is counted only in All |
| K-Q206 | Speed | K10c starts with a measurement on a large catalog, since one value list over 250,000 images took up to 0.83 s (T488). The rest of its tasks are written after it, and a limit not met is the owner's choice |

**The parts and their order (owner, 2026-12-23):** K10a → K10e → K10d → K10b → K10c, each with its
own hand check. K10a is done in two parts with a hand check each (owner, 2026-12-23): **K10a1**
making, opening, changing and removing a smart collection, with its number; **K10a2** the Folder
rule (K-Q207, K-Q211, K-Q214) and saving what a tab shows (K-Q183, K-Q212).

**To settle after K10c's measurement** (not decided):

- Several picked values in Rating, ISO, Aperture, Focal Length and Capture Date, which the
  filter model holds today only as one bound or one range.

## 6. Steps

Each step ends with tests (GR11) and the owner's hand check.

| Step | Content | Needs |
|---|---|---|
| ~~**K0**~~ | **Done 2026-11-19 (§6.1):** the measurement on the owner's real archive, read-only: indexing time per disk, a size and mtime listing per disk, where keywords and place live and how many images have them, keywords breaking the lower-case rule. Run as scripts outside the repository (owner's choice, 2026-11-19), not as a tool under `tools/`; a sample first, then a full listing; no full ExifTool read (not needed before K1) | – |
| **K1** | `pw-catalog`: the schema, migrations, the writer thread, the FTS5 table, the text normalisation; tests on a small set | K0, `rusqlite` approved (2026-11-19) |
| **K2** | Volumes and roots: recognition by id, the roots in Settings, the catalog turned on and off | K1 |
| **K3** | The first index and the change check, at low priority and pausable; progress in the status line | K2 |
| **K4** | The shared after-write hook for RawStride's own writes | K3 |
| **K5** | A catalog tab with ADR 0022's search box and filter; value lists over the catalog | K3, ADR 0022 S1–S4 |
| **K6** | The library's Catalog section; offline images; Locate Folder and This Volume Moved | K5 |
| **K7** | The drift check and the keyword report | K4 |
| **K8** | Original and export as one image in a catalog tab (owner, 2026-12-13); the finished picture as the thumbnail, in folder and catalog tabs (owner, 2026-12-14); in three parts K8a–K8c (§5.9) | K6, ADR 0029 P4 |
| **K9** | Folders \| Catalog: the switch, each mode's tabs, no cap (K-Q124–K-Q133, owner, 2026-12-13) | K8 |
| **K10** | Smart collections in groups, a quick collection and value columns (owner, 2026-12-14, 2026-12-21 and 2026-12-22; the walkthrough and decisions 2026-12-23, §5.10, K-Q179–K-Q217); in five parts, in this order: **K10a** smart collections (in two parts, K10a1 and K10a2), **K10e** their groups, **K10d** moving dates and the edit and export rows, **K10b** the quick collection, **K10c** the value columns, a measurement first | K9 |

Order: K0 first, then K1–K7. K5 waits for ADR 0022's filter, so the folder tab and the catalog tab
share one filter model.

**K1–K5 first, K6 and K7 later (owner, 2026-12-03):** K1–K5 give a search over the whole archive
that follows RawStride's own writes (K4 is kept in, since without it a search in the same session
shows the values from before the write). K6 and K7 wait until the owner has used the catalog for a
while, and are then taken up or left. Since K6 brings the library's Catalog section and offline
images, K5's questions settle how a catalog tab is opened without that section and what a hit on a
disk that is not connected shows until K6.

**K6 now, before ADR 0028 (owner, 2026-12-09):** after using K5, the owner found the catalog of
little use while it is reached only by a search: it must be where the images are browsed every day.
K6 is taken up at once, before ADR 0028's L1, and takes in §5.6's decisions, in four parts in this
order, each with the owner's hand check: **K6a** the check when an image is shown (K-Q75–K-Q77; K-Q69 withdrawn the same day); **K6c**
the library's Catalog section, with the contact sheets of Missing images and of images that could
not be read (K-Q70, K-Q71, K-Q73, K-Q74); **K6b** the catalog's thumbnails (K-Q72); **K6d** offline
images, Locate Folder and This Volume Moved. K7 still waits until the catalog has been used.

**K8 before ADR 0028 L3 (owner, 2026-12-13):** a catalog tab shows an original and its export as
one image, as a folder tab does (ADR 0029 P4), so the Map view in a catalog tab has one pin per
subject (ADR 0028 L-Q20). Its walkthrough and decisions are §5.9 (K-Q134–K-Q140). The export as
the thumbnail is part of K8 (owner, 2026-12-14, §5.9); the three filter rows wait in `backlog.md`
until after the map.

**K9, ADR 0035's steps within one drive and K10 before ADR 0028 L6 (owner, 2026-12-14; before:
K9 after L7, 2026-12-13):** the owner does not need the GPX functions yet. K9 comes after L5;
ADR 0028 L8 may still come after it. Until K9 the map in a catalog tab shows the cap in the status
line (ADR 0028 L-Q19). Since ADR 0035 FO4a comes after K9, renaming and moving folders in the
catalog tree (§5.8, "The same") is built by FO4a, not by K9's tasks. **Changed by the owner,
2026-12-23:** L6 is made beside K10a, and L7 comes before K10a2 (ADR 0028 §5).

**Placed in the step plan (owner, 2026-11-19):** last, after ADR 0029, in
[`adr-0018-0025-steps.md`](../tasks/plans/adr-0018-0025-steps.md) as order 11; the owner expects
to move it as the work goes on.

### 6.1 K0: results (2026-11-19)

Read-only scripts (Python and ExifTool 13.59, outside the repository) on the owner's archive. The
owner named three archive disks, here disk 1–3: disk 1 an SSD (the catalog root is one folder of
it; the rest holds video and other files), disks 2 and 3 HDDs; no backup disks; a fourth disk left
out for now.

**The listing** (every file's size and mtime, `os.walk`, 2026-11-19):

| Root | Images | Of which | Sidecars (`.xmp`) | Size | Listing |
|---|---|---|---|---|---|
| Disk 1 (SSD, one folder) | 8,069 | 6,174 RAW (ARW), 1,895 DNG/JPEG/TIFF | 6,174 (and 609 `.dop`) | 0.36 TB | 0.6 s |
| Disk 2 (HDD) | 166,835 | 146,804 DNG, 7,313 JPEG, 5,280 TIFF, 6,042 CR2 | 7,679 | 3.6 TB | 43 s |
| Disk 3 (HDD) | 82,504 | 52,463 ARW, 11,539 CR2, 5,393 RAF, 2,478 ORF, 3,860 DNG | 76,437 | 3.4 TB | 36 s |
| **Total** | **≈ 257,000** | | ≈ 90,000 | ≈ 7.4 TB | ≈ 80 s |

Besides images the roots hold `.psd`, `.lrprev`, `.lua`, files without an extension and a few
others; the catalog ignores them.

**Reading the metadata** (a sample of one folder per disk: disk 2's year 2012, 7,853 images; disk
3's year 2020, 6,679 images and 4,971 sidecars; disk 1's October 2026, 352 images and sidecars):

- ExifTool, one process, cold disk cache: 10–22 files/s on the HDDs, 56 files/s on the SSD; with
  a warm cache 33–82 files/s, so the disks set the pace, not ExifTool.
- `-fast2` (600 files each from disk 2's year 2013 and disk 3's year 2021, half read each way, the
  values compared): the same values for every tag the catalog reads; about twice as fast on disk 3
  (RAW and sidecars, 16 → 30 files/s cold), hardly faster on disk 2's DNGs (10 → 11).
- A first full read therefore takes about 4–4.5 hours for disk 2 and 1.5 hours for disk 3, about 4–5
  hours with the two disks read at the same time (one ExifTool process per disk).
- **Keywords:** almost every image has them (7,853 of 7,853; 6,651 of 6,679; 349 of 352), always
  in XMP: embedded in DNG/JPEG/TIFF, in the sidecar for a RAW; none only in IIM, none only in the
  RAW's own XMP. 358, 405 and 6 distinct keywords.
- **Lower case:** no keyword with an upper-case letter in the sample.
- **`lr:hierarchicalSubject`:** in 3,775, 4,432 and 74 images, every entry flat (no `|`); ADR 0007
  §8's Q15 rule (T205) applies to all of them.
- **Place:** city or location in 0, 2,951 and 324 images; GPS in 200, 663 and 75; a title in
  2,864, 0 and 0.

What it changes: §3.4's estimate is replaced by the measured time; a first index is a matter of
hours and is pausable as proposed. K-Q4, K-Q6 and K-Q13 have a note from K0. The catalog size
(§4) is still an estimate.

## 7. Not included

- A catalog as the truth: nothing kept only in the catalog, except what K-Q7 may decide.
- Collections, smart collections, a disk thumbnail cache, offline viewing (K-Q7, K-Q8): later.
  [The thumbnail cache and offline images were built in K6b and K6d, K-Q72, K-Q90; smart
  collections are step K10 (owner, 2026-12-14); collections are still later.]
- A background service, or indexing while RawStride is closed.
- Hierarchical keywords.
- Search by place radius: not in ADR 0028 either (its L-Q21, owner, 2026-12-13); an item in
  `docs/tasks/backlog.md`, taken up after ADR 0028 L7.

## 8. Consequences

- **architecture.md:** "Catalog per volume or global" answered by K-Q1; `pw-catalog` gets content.
- **New dependency:** `rusqlite` with the bundled SQLite, approved by the owner and checked against
  ADR 0002.
- **ADR 0017:** the library gets the Catalog section; §7.2's catalog row points here.
- **ADR 0022:** its filter model is used by catalog tabs as well.
- **ADR 0007, 0013, 0018, 0021:** their writes call the shared after-write hook (K4).
- **ADR 0010 and ADR 0026:** an import and the watcher of open folders hand new and changed files
  to the catalog (§3.4).
- **Settings and glossary:** the catalog on or off, the roots, the new texts.
- With the catalog turned off nothing is loaded or opened, so V1–V8 are unchanged.
