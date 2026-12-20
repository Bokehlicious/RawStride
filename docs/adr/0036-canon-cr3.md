# ADR 0036: Canon CR3

- Status: **accepted by the owner (2026-12-20):** the walkthrough (§2) as the step's goal and every
  question in §4 (CR-Q1–CR-Q13) answered as proposed. One step, CR1 (§5), placed in
  `plans/adr-0018-0025-steps.md`. **CR1 done** (T629–T631), hand-checked by the owner 2026-12-20.
- Date: 2026-12-20

## 1. Context

ADR 0003 point 5 said "CR3 waits until there are test files". There are now 17:

- three from an EOS R6 Mark II (`PW_TESTDATA`, folder `RAW`), **lent to the owner** (owner,
  2026-12-20): used for tests only, never added to the repository or a release (also not to
  `public-release.md` PR-Q9's free test files);
- fourteen from raw.pixls.us (folder `RAW-models/raw.pixls.us`): EOS 90D (RAW and cRAW), EOS R5
  and EOS R6 (RAW and cRAW, crop and full frame, the R5 also with and without dual pixel). Each
  file's licence is in that folder's `manifest.csv`.

What the reviewer found (2026-12-20):

- **LibRaw** already decodes CR3 (`docs/analyses/2026-12-03-raw-engines.md`: the 90D, R5 and R6
  files). The version used, 0.22.3 (the latest release), knows the EOS 90D, R5, R6 and R6 Mark II
  but **not the EOS R50 V** (issue [#20](https://github.com/Bokehlicious/RawStride/issues/20),
  whose reporter has one). LibRaw's development version on GitHub knows the R50 V and the
  R6 Mark III; no release has them yet. `backlog.md` ("The next LibRaw release") already says to
  take the next release.
- **`rawstride-raw`** reads previews and EXIF by walking TIFF structures (RAF through its own
  header, T159, T160). CR3 is ISO BMFF (boxes), so a reader of its own is needed. In all 17 files
  the layout is the same: Canon's `uuid` box inside `moov` holds `CMT1`–`CMT4`, each a plain
  little-endian TIFF (IFD0, the Exif IFD, the maker note, GPS), and a 160×120 `THMB`; a `PRVW`
  `uuid` box holds a 1620×1080 JPEG; `mdat` starts with a full-size JPEG (6000×4000 on the
  R6 Mark II, the sensor's full resolution; 6960×4640 on the 90D; 3408×2272 on an R6 crop). The
  existing TIFF walker can read the `CMT` blocks, as the RAF reader reuses the JPEG reader. No new
  dependency is needed.
- Every file also has an XMP `uuid` box with the camera's own `xmp:Rating` (0 in all 17).
- One list of extensions (`rawstride_raw::SUPPORTED_EXTENSIONS`) decides what is listed,
  imported, deleted and thumbnailed; another (`SIDECAR_EXTENSIONS` in `rawstride-metadata`)
  decides that ratings go to a sidecar. Adding `cr3` before the reader exists would list files
  that cannot be opened, so the reader comes first.

## 2. Walkthrough (the step's goal)

The user comes home with a card from an EOS R6 Mark II and imports it: the CR3 files are copied
and get the template like any other RAW file. In the folder their thumbnails appear as fast as
other RAW files'; the preview shows the camera's own image, sharp at full resolution at 100 %;
the info panel shows camera, lens, time and exposure. Stars and colour labels go to a sidecar
next to the image; the CR3 file itself is never changed. Renaming, moving and deleting take the
sidecar along, and the catalog finds the images. RAW mode shows RawStride's own rendering.

A camera newer than the RAW engine (the EOS R50 V) can still be culled and rated from the
camera's own image; RAW mode says that the image cannot be rendered.

## 3. Decision

CR3 is read and handled like the other manufacturer RAW files: previews and EXIF from
`rawstride-raw`'s own reader, ratings and metadata in a sidecar, RAW mode through LibRaw. ADR 0003
point 5 is amended to point here.

## 4. Questions (all answered as proposed by the owner, 2026-12-20)

| # | Question | Answer |
|---|---|---|
| CR-Q1 | Where the decision is written | This ADR; ADR 0003 point 5 points here; the README's camera line names CR3 when step CR1 is done. |
| CR-Q2 | Where ratings, labels and IPTC go (ADR 0032 Q-E12: a new format is its own decision) | A sidecar, as for the other manufacturer RAW files. The CR3 file is never written. |
| CR-Q3 | The camera's own rating in the file's XMP box | Not read now: RawStride reads no ratings from RAW files, only from the sidecar. Recorded in `known-limits.md` when CR1 is done. **Owner, 2026-12-20 (T630's cold read):** the metadata window does show a non-zero camera rating, and the same stars given again are then not saved; recorded in `known-limits.md` at once, and showing the camera's stars everywhere is in `backlog.md`. T630 goes on unchanged. |
| CR-Q4 | Previews | The 1620×1080 JPEG for thumbnails and the preview, the full-size JPEG when zooming (as the A1's IFD2). |
| CR-Q5 | Fields | The same as for the other RAW files (camera, lens, capture time, exposure, orientation); the position too if the map reads it through the same reader, checked when the task is written. **Checked for T629 (2026-12-20):** the map reads positions through ExifTool, so the reader reads none. |
| CR-Q6 | A camera LibRaw does not know (the R50 V): what the user sees | Culling and rating work from the embedded JPEGs; RAW mode shows the message it shows today when the decode fails. LibRaw is not built from its development version: the next release is taken (`backlog.md`), and the R50 V is added to that release's checks. |
| CR-Q7 | An R50 V sample | Whether LibRaw 0.22.3 refuses such a file or renders it with wrong colours is not known. The reporter of issue #20 is asked for a sample file; the comment's text is shown to the owner before it is posted. **Answered (2026-12-20):** the reporter lent one file, `IMG_2971.CR3` with a DxO JPEG of it, kept in `RAW-models\contributed\Canon - EOS R50 V` with a `SOURCE.txt` (tests only, never in the repository or a release). T629's reader reads it (`every_cr3_in_folder`). LibRaw 0.22.3 decodes it without an error and with the camera's colour balance (R/G 1.015, B/G 0.871 against the camera preview's 1.007 and 0.876; `raw-engine-bench save`): LibRaw matches a model by the start of its name (`colordata.cpp` 1879–1880), so `EOS R50 V` gets the `EOS R50` colour table. Its render is darker than the camera's preview by the same amount as an R6 Mark II file's (52 % and 56 % of the preview's mean), so that is the tool's rendering, not the camera. Another new model without such a match may still fail. |
| CR-Q8 | A RAW burst CR3 (many images in one file) | Only the first image is shown; recorded in `known-limits.md` when CR1 is done. No such sample file exists. |
| CR-Q9 | A damaged or truncated file, or one that changes or disappears while it is read | Shown like other unreadable files; never a crash; the reader has limits on box sizes and counts (as ADR 0032 Q-E15). |
| CR-Q10 | A write that fails halfway, for one image and in a batch; a corrected capture time | Only the sidecar is written, so the behaviour is that of ARW. Nothing new. |
| CR-Q11 | The size of the step | One thing the user notices ("CR3 works like other RAW files"): one step, CR1, of two or three tasks (§5). |
| CR-Q12 | The step's place in the plan | After ADR 0030 K9b. |
| CR-Q13 | Test files | The three lent R6 Mark II files and the fourteen from raw.pixls.us, each file's licence checked in `manifest.csv`. The lent files are for tests only (§1). |

## 5. Step CR1

Tasks (each written when the one before it is Done, against the code as it then is):

1. The CR3 reader in `rawstride-raw`: format by content, previews (CR-Q4), EXIF (CR-Q5), limits
   (CR-Q9); tests on made-up boxes and, under `PW_TESTDATA`, on the 17 files.
2. `cr3` in the extension list and the sidecar list, with tests for listing, import, metadata and
   delete.
3. If needed: RAW mode on the 17 files checked (LibRaw), with tests under `PW_TESTDATA`.

The owner's hand check on the three R6 Mark II files follows the walkthrough (§2).

## 6. Consequences

- CR3 from cameras LibRaw does not know can be culled but not rendered until a LibRaw release
  knows them.
- The camera's own rating in CR3 files is not shown (CR-Q3).
