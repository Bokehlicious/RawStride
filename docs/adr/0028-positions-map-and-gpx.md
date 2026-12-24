# ADR 0028: Positions, a map and GPX tracks

- Status: **accepted by the owner (2026-11-21):** every question in §4 answered as proposed,
  L-Q1 as (b). Proposed and parked on 2026-11-19. The new crate `pw-map` is approved (L-Q8);
  new external dependencies (source C, and SQLite if MBTiles is ever needed) are not, and each is
  approved by the owner in its step after ADR 0002's licence check. Nothing is built or
  installed by this ADR; the steps in §5 are placed in
  [the step plan](../tasks/plans/adr-0018-0025-steps.md) as order 12, and each becomes its own
  task, with its own approval and commit. **Moved by the owner, 2026-12-03:** to order 11a, right
  after ADR 0030 and before ADR 0032 H2–H9; its writes go through ADR 0032 H1's seam, and H2
  takes the `exif:GPS*` fields over with the rest of the sidecar.
- **Decided by the owner, 2026-12-12:** L1's questions (§4.1) and the order of the steps (§5).
- **Decided by the owner, 2026-12-13:** the GPX file is used only in the matching dialog, the
  position's source is worked out and never stored, and no fields of RawStride's own (§4.2); the
  Map view in a catalog tab, an original and its export on the map, and search by place radius
  left out (§4.3).
- **Decided by the owner, 2026-12-13:** L2's questions (§4.5): the crate `rawstride-map` without
  egui, source A's Natural Earth data and how it enters the program, the clusters and their
  measurement.
- **Decided by the owner, 2026-12-14:** L3's walkthrough, the step's goal (§4.6), and L3's
  questions (§4.7); L3-Q15 changes where L-Q22 is measured.
- **Decided by the owner, 2026-12-16:** L3's measurement accepted, a click frame of 21–22 ms on a
  cluster of 3,780 included (L-Q22).
- **Decided by the owner, 2026-12-16:** L4's walkthrough, the step's goal (§4.8), and L4's
  questions (§4.9).
- **Decided by the owner, 2026-12-17:** L9's walkthrough, the step's goal (§4.10), and L9's
  questions (§4.11), L-Q7 among them; `png` approved as a direct dependency (L9-Q11).
- **Decided by the owner, 2026-12-17:** L5's walkthrough, the step's goal (§4.13), and L5's
  questions (§4.14), L5-Q15 among them, which changes L3-Q14.
- **Decided by the owner, 2026-12-23:** L6 moved forward, beside ADR 0030 K10a and without a hand
  check (§5); L6's and L7's walkthrough, the steps' goal (§4.15); L6's questions (§4.16), `quick-xml`
  approved as a direct dependency among them (L6-Q11).
- **Decided by the owner, 2026-12-23:** L7 moved forward, before ADR 0030 K10a2 (§5); L7's questions
  (§4.17), L-Q6 among them; the time zone automatic and no field for the clock (L7-Q5, L7-Q6).
- Date: 2026-11-19 (accepted 2026-11-21)
- Related:
  - ADR 0017 §7.2 (the row "GPS: import a GPX track …, set a position on a map, fill in city,
    country and location from the position"), which this ADR takes up; §2.1 (main window,
    inspector), §2.2 (preview's right column), §2.3.1 (GPS coordinates read-only "until the GPS
    ADR"), U7b-Q8 (an overlay's texture kept outside the view's texture budget);
  - ADR 0007 §6.3 ("Exif → IPTC only", Exif never written), §6.7 (camera GPS fills the
    coordinates of Location Created; reverse geocoding, a GPX track and a map left to this ADR),
    §7 (date, time and time zone), §8 (one location in the window), §9.5 (batches);
  - ADR 0020 (correcting the capture time): GPX matching uses the corrected time (its C-Q12);
  - ADR 0022 §2.4 (reading values per folder, only when needed, kept per tab): positions are read
    the same way (§2.7);
  - ADR 0025 (export): whether a position can be left out of an exported image (L-Q5);
  - ADR 0009 §6.1 and `docs/GUI_REQUIREMENTS.md` §6 (egui pinned to exactly 0.37.0): why the map
    component is proposed as RawStride's own (§2.6);
  - ADR 0002 (licence `GPL-3.0-or-later`): every new dependency and every map data source;
  - [clean-room.md](../clean-room.md): the functions are described in our own words, from
    RawStride's own needs.

## 1. Context

What exists today (code and ADRs read 2026-11-19):

- `pw-metadata` reads the six Exif GPS tags and fills the coordinates of Location Created when it
  has none (T196, ADR 0007 §6.7). Only the first entry of Location Created is looked at.
- The coordinates are shown, but read-only in the metadata window (ADR 0017 §2.3.1). There is no
  way to set, change or remove a position.
- RawStride uses no network at all. Nothing in it fetches or sends anything. [Since 2026-12-04
  ADR 0031 §9 accepts one exception: a check for a new version, only when the user asks for it.]
- There is no map, and no way to see where a set of images was taken.

The owner wants to:

1. see on a map where the images of a folder were taken;
2. set a position for one or more images directly on a map;
3. set positions from a GPX track recorded during the shoot, matched against the capture times.

## 2. Decision

### 2.1 Offline by default

Most of the function needs no network:

- reading the camera's GPS, showing and editing coordinates, copying a position between images;
- reading a GPX file and matching it against capture times (a local file and plain computation);
- drawing a GPX track and the images' positions.

Only a **detailed map background** may need network. The proposal (§2.5, L-Q2) is that RawStride
stays without network unless the user turns it on: the default background is built in, and online
map tiles are an explicit choice in Settings.

### 2.2 Where it sits in the interface

Two levels, so viewing stays light and editing has room:

1. **A Location section** in the inspector (ADR 0017 §2.1) and in the preview's right column
   (§2.2), collapsible and remembered like the other sections: a small map with a pin, the
   coordinates, the altitude, where the position came from (Camera or Added, L-Q17; before
   2026-12-13: camera, GPX, set by hand) and the buttons Show on Map and Copy. An image without a position shows "No position" and Set on Map….
   It follows the current image with the inspector's rules (200 ms wait, old answers discarded).
2. **A Map view** in the main area, as an alternative to the contact sheet. It belongs to the
   folder tab: the same folder, filter and selection. A switch Contact Sheet | Map in the command
   bar (ADR 0017 §2.1) and a key (L-Q13) change between them. A catalog tab (ADR 0030) has the
   same Map view over its hits (owner, 2026-12-13, L-Q19).
   - The map shows the tab's shown images (after the filter, ADR 0014) as pins, grouped into
     numbered clusters where they lie close together.
   - Selection follows both ways: a click on a pin or a cluster selects its images; selecting in
     the filmstrip highlights them on the map. The current image is its own colour.
   - A filmstrip under the map shows the same images, each marked as with or without a position,
     with a check box "Show only images without a position".
   - No GPX track is drawn here (owner, 2026-12-13, L-Q16): a track is shown only in the
     matching dialog's preview (§2.4).
   - The status line gains "{n} with a position · {m} without".

The GPX matching is a dialog in the Edit menu, beside Metadata… (§2.4; the menu and key are
decided in L7); its writing runs as a task in Tasks (ADR 0017 §2.1), with progress, stop and a
list of errors.

```
┌ Menu bar ───────────────────────────────────────────────────────────────────────────────────┐
│ Command bar: Import · Open Folder · [Contact Sheet | Map] · filter · stars                  │
├──────────────┬────────────────────────────────────────────────────────────┬─────────────────┤
│ Library      │ [2026_10_30 birds ×] [RAW ×] [+]                           │ Inspector       │
│ ▾ Folders    │ ┌────────────────────────────────────────────────────────┐ │ ▸ Info          │
│              │ │        ~~~~ lake ~~~~          (3)                     │ │ ▸ Metadata      │
│ ▾ Tasks      │ │   (12)          ·····GPX track·····                    │ │ ▾ Location      │
│  Match GPX   │ │        ⬤ ◉ (current)  ·····           (7)              │ │  59.3293,       │
│  ███░░ 41/88 │ │  [+][−]                              © attribution     │ │  18.0686 · 12 m │
│              │ └────────────────────────────────────────────────────────┘ │  Source: GPX    │
│              │ Filmstrip: [▣][▣][▢][▢][▣][▢]…   ▢ = no position           │                 │
│              │ ☐ Show only images without a position                      │                 │
├──────────────┴────────────────────────────────────────────────────────────┴─────────────────┤
│ Status: 3 of 270 selected · 182 with a position · 88 without                                │
└─────────────────────────────────────────────────────────────────────────────────────────────┘
```

All texts in this ADR are proposals; the final ones follow GR14 and the glossary in each step.

Sketches (illustrations made for this draft, 2026-11-19, not screenshots of RawStride; the map
background is invented and drawn at street level, which source A in §2.5 does not give). The
Map view's GPX track and legend and the inspector's "Source: GPX (tur1.gpx)", in the drawing above
and in the first sketch, are left by L-Q16 and L-Q17 (2026-12-13):

![The Map view in the main window](images/0028-map-view.png)

![The Location section in the preview's right column](images/0028-location-section.png)

### 2.3 Setting a position

- **In the metadata window:** the coordinates and the altitude of Location Created become
  editable (lifting ADR 0017 §2.3.1's "read-only until the GPS ADR"), with the window's usual
  rules: Apply to All Marked, copy and paste all fields, the Save / Discard / Cancel question.
  The accepted input forms (decimal degrees, degrees-minutes-seconds, a pasted "lat, lon") are
  decided in the step.
- **On the map:** images dragged from the filmstrip and dropped on the map, or "Set Position for
  Marked" from the map's context menu, get that point.
- **Remove Position** in the Location section and the context menu.
- **Writing** goes through ADR 0007's write path unchanged: XMP in JPEG, TIFF and DNG, the sidecar
  for a manufacturer RAW file, which is never changed. Which properties receive the position is
  L-Q1. Several images are a batch under §9.5, with one confirmation that names the count.
- An image that already has another position is not changed silently: the confirmation names how
  many have one and offers to leave them (L-Q3).

### 2.4 Matching a GPX track

- **Input:** one or more GPX files (tracks; whether routes and waypoints count is decided in the
  step), and the images (the selected, or the tab's shown).
- **Time:** GPX times are UTC. An image's capture time is taken as ADR 0020 has corrected it, with
  the time zone from the file (ADR 0007 §7) or, when the file has none, the zone chosen in the
  dialog. A time offset (h, min, s) adjusts for a camera clock that was wrong.
- **Matching:** an image between two track points gets a position interpolated linearly in time
  between them; an image within a gap longer than "Longest gap in the track" (proposed default
  5 min), or outside the track, is not matched.
- **Preview:** before anything is written the dialog draws the track and the matched images on a
  map, and counts matched, outside the track and already with a position.
- **Default:** "Don't overwrite existing positions" on, so the camera's GPS and positions set by
  hand are kept (L-Q3). Altitude included or not (L-Q12).
- **Writing:** a task in Tasks, each file its own write (§9.5), with stop and an error list.
- **The GPX file is used only here** (owner, 2026-12-13, L-Q16): read when chosen, matched, and
  not kept, remembered or shown anywhere once the dialog closes. Nothing about it is written into
  an image.
- A possible help (L-Q14): "From a photo of the clock…", which works out the offset from an image
  of the GPS device's clock and the time read off it.

```
┌ Match GPX Track ─────────────────────────────────────────────┐
│ Files:     tur1.gpx, tur2.gpx (2 tracks, 08:12–16:47) [Add…] │
│ Images:    The 88 marked ▾                                   │
│ Camera time zone: [UTC+01:00 ▾]   Offset: [+0 h 00 min 37 s] │
│ Longest gap in the track: [5 min]                            │
│ ☑ Don't overwrite existing positions   ☑ Include altitude    │
│ ┌ map: the track and the matched images ───────────────────┐ │
│ └──────────────────────────────────────────────────────────┘ │
│ 82 matched · 4 outside the track · 2 already have a position │
│                                  [Cancel]  [Write 82 Images] │
└──────────────────────────────────────────────────────────────┘
```

![The Match GPX Track dialog](images/0028-gpx-dialog.png)

### 2.5 The map background: three sources

The map component draws the same view from any of three sources; the source is a setting.

| Source | What | Network | Detail | Cost [estimate, 2026-11-19] |
|---|---|---|---|---|
| **A. Built in** | Coastlines, lakes, borders and larger places from Natural Earth (public domain), drawn as vectors | None | Region to town; not street level | ~400–700 lines; a few MB of data in the program |
| **B. Offline file** | Raster tiles from a file on disk the user provides (PMTiles or MBTiles, L-Q9) | None | As the file | ~200–400 lines |
| **C. Online tiles** | Raster tiles fetched over HTTPS, cached on disk | Yes | Street level | Included in §2.6 |

- **Proposed default: A.** RawStride keeps its "no network" property; B and C are turned on by
  the user (L-Q2).
- **A** is enough to see where images were taken and to check a GPX track, not to place an image
  on the right street.
- **B:** sizes grow fourfold per zoom level. A rough figure for Sweden as raster tiles: zoom
  12–13 about 0.5–1.5 GB, zoom 15 above 20 GB. Bulk downloading from OpenStreetMap's own tile
  servers is not allowed by their usage policy, so the file has to come from elsewhere; which
  sources and terms apply (for example Lantmäteriet's open data) is checked when B is taken up.
  Vector tiles are much smaller but need a vector renderer, which is not proposed (§6).
- **C:** the provider's usage policy is followed: an identifying User-Agent, a disk cache with a
  size limit, the attribution always shown on the map, no bulk fetching. Settings says plainly
  that the provider sees which area is viewed. A provider with an API key may be offered.

### 2.6 RawStride's own map component

Proposed: a map component of RawStride's own (L-Q8), in a new crate (working name `pw-map`), split
as the project does elsewhere (GR11):

- a **plain part** without GUI: Web Mercator projection, tile addressing, the tile cache and its
  limit, clustering, the GPX reading and matching; unit tested;
- a **thin egui part**: drawing the background, pins, clusters and track; pan and zoom with mouse,
  wheel and keys; drag and drop.

The alternative is an existing egui map crate (for example `walkers`, MIT). It saves the drawing
of the background (about 1,200–1,600 lines with tests), but:

- each of its versions is built against one egui version. egui is pinned to exactly 0.37.0 (ADR
  0009 §6.1), and egui changes its API between minor versions, so the crate must have a version
  for exactly the egui in use, and every later egui upgrade waits for it (or for a patched copy);
- the rest of the work (pins, clusters, selection, drag and drop, the track, writing) is
  RawStride's own either way.

For reference, the cost of an egui upgrade measured from the code (2026-11-19): egui is used in 16
files of four crates (603 explicit `egui::` references, nearly all common widgets and types), with
no own OpenGL, `PaintCallback` or `winit` code; an estimated 1–2 days per minor version, about
half of it the hand check of keyboard, focus and layout behaviour.

### 2.7 Performance

The map must not slow down the contact sheet or the preview (V1–V8):

- **Positions read only when needed:** when the Map view is first opened for a tab, not when a
  folder is opened; one batch per folder, visible images first, kept in memory for the tab until
  its folder is listed again; RawStride's own writes update the values. The same pattern and,
  if possible, the same reading as ADR 0022 §2.4 (L-Q11). The status line shows the progress.
  In a catalog tab the positions come from the catalog with the hits, and no file is read
  (L-Q19).
- **Its own worker** for tile loading and decoding, never in the threads of `pw-viewcore` or the
  thumbnails, so an image never waits behind a tile.
- **Its own GPU budget**, outside the view's texture budget (as U7b-Q8): a tile of 256 × 256 × 4
  bytes is 256 kB, a full-screen map with margin about 30–50 tiles (8–13 MB); released when the
  Map view is left.
- **The Location section** follows the 200 ms rule; fast stepping starts no fetch; collapsed it
  does nothing.
- **Measured** in the step that adds the Location section to the preview: `latency.ps1` with the
  section open and closed.

## 3. What this costs [estimate, 2026-11-19]

| Part | Lines, tests included |
|---|---|
| `pw-metadata`: editable GPS fields of Location Created, validation, writing (more if L-Q1 adds properties) | 400–700 |
| GPX reading and matching (interpolation, offset, longest gap) | 600–1,000 |
| Map view: pins, clusters, selection both ways, drag and drop, filmstrip | 800–1,300 |
| Location section in the inspector and the preview | 150–300 |
| GPX dialog and its task | 500–800 |
| Map background, own component (projection, pan and zoom, tile loading and cache, textures) | 1,200–1,600 |
| Source A (built-in background) | 400–700 |
| Source B (offline file) | 200–400 |
| Settings, texts, glossary | 200–400 |
| **Total** | **≈ 4,500–7,200** |

For scale: `pw-loupe` is about 51,000 lines (2026-11-19).

## 4. Questions (answered by the owner, 2026-11-21: every proposal approved)

| # | Question | Answer (as proposed) |
|---|---|---|
| L-Q1 | **Which properties receive a position?** Many programs read a position from Exif GPS (in the file, or `exif:GPSLatitude` … in XMP), not from Location Created, so a position written only there may not be seen elsewhere. (a) Location Created only, as ADR 0007 §6.7 reads it; (b) also `exif:GPS*` in XMP and the sidecar; (c) also the Exif GPS tags in JPEG, TIFF and DNG | (b): interoperable without writing Exif in the file; needs an ADR 0007 revision of §6.3 and §6.7 (which wins, how the two are kept equal, conflicts). **Decided (b), owner 2026-11-21**; the ADR 0007 revision is written with L1 |
| L-Q2 | Network: may RawStride use it, and how? | Default source A, no network; B and C turned on in Settings; C with a plain statement of what the provider sees |
| L-Q3 | Priority between the camera's GPS, a GPX match and a position set by hand; with ADR 0007's "XMP wins", is a GPX position in XMP that differs from the camera's Exif a conflict or an intended choice? | A position RawStride writes is the user's choice and wins without a conflict; never overwritten silently (§2.3, §2.4's default); details in the ADR 0007 revision of L-Q1 |
| L-Q4 | Place search on the map and filling city, country … from a position (geocoding, reverse geocoding)? | Not in this ADR (§6): both need an online service; a later amendment |
| L-Q5 | Leaving the position out of an exported image (ADR 0025)? | Yes, an export option; an amendment of ADR 0025 |
| L-Q6 | Undoing a GPX run that wrote many files? | The "don't overwrite" default first; an undo of a run (keeping the previous values per file) decided in L7 |
| L-Q7 | TLS for source C: `rustls` (with `ring`) or the system's TLS (`native-tls`, SChannel on Windows); licences against ADR 0002 | Decided with L9; licences checked then. **Decided by the owner, 2026-12-17 (L9-Q11):** Windows' own WinHTTP, as the update check (ADR 0031 UC-Q4); no new crate |
| L-Q8 | Own map component or an existing crate (§2.6)? | Own |
| L-Q9 | Format of source B: PMTiles (one file, read without a database) or MBTiles (SQLite, a new dependency) | PMTiles; MBTiles only if the owner's files need it |
| L-Q10 | Which file types? | Those with metadata support in ADR 0007 |
| L-Q11 | Read positions with ADR 0022's batch reading? | Yes, if ADR 0022 S2 is done first; otherwise the same pattern, merged later |
| L-Q12 | Altitude: written by default from a GPX track? | Yes, a check box in the dialog, on by default |
| L-Q13 | Keys and names (Map, Location, Match GPX Track, Show on Map, Set on Map, Remove Position, No position, …) | Proposed in each step, checked against the key map (U8) and the glossary |
| L-Q14 | "From a photo of the clock…" for the offset? | A later step (L7b), after the dialog is in use |
| L-Q15 | What the Map view shows: the tab's shown images (after the filter), or all of the folder? | The shown images, as the contact sheet |

### 4.1 L1's questions (decided by the owner, 2026-12-12 and 2026-12-13: every proposal approved)

| # | Question | Answer |
|---|---|---|
| L1-Q1 | The fields and the input | Two lines under Location Created in the metadata window: the coordinates on one line, and the altitude in metres (negative below sea level). Accepted: decimal degrees, degrees-minutes-seconds and a pasted "lat, lon". [Owner, 2026-12-13, T549: degrees with `°` may stand alone, whole or decimal, as `18°E` and `59.3293° N`.] A text that cannot be read gives the field's error and nothing is written. Location Shown gets no such fields (§6) |
| L1-Q2 | What is written | Location Created and `exif:GPS*` in XMP (the sidecar for a manufacturer RAW), only when the user changed the position. The Exif GPS tags in the file are never changed (L-Q1 (b)), so a program that reads them first still shows the camera's position |
| L1-Q3 | Which position counts | `exif:GPS*` in XMP first, then Location Created, then the camera's Exif GPS. `exif:GPS*` that differs from the camera's is the user's choice and no conflict (L-Q3); `exif:GPS*` that differs from Location Created's coordinates is a conflict, and `exif:GPS*` is used. The catalog takes the same order and reads its images again (ADR 0030 K-Q29). [Owner, 2026-12-13, T548: only the images with a stored position are read again; a RAW file whose only position is in Location Created of its embedded XMP is missed, which is accepted as a known limit] |
| L1-Q4 | The position emptied | It is removed from XMP (both places). If the camera recorded one, the camera's is shown again, as for every other camera field (ADR 0007 §6.4) |
| L1-Q5 | Several marked images | The position goes to the other images only when the user changed it. The confirmation says how many already have another position and offers to leave those images' positions as they are. A file that fails does not stop the others, and its error is shown. [Owner, 2026-12-13, T551: while the other images' positions are read for the confirmation, the metadata worker's other work, reads included, waits behind the read; the confirmation starts nothing else meanwhile.] |
| L1-Q6 | Templates and the import | No position in the template window: it would give every image of an import the same place |
| L1-Q7 | The export without a position (L-Q5) | ADR 0025 X-Q10's "All except GPS and serial numbers" is that option; §2.6 there now names what it removes |
| L1-Q8 | Copy All Fields and Paste All Fields (decided 2026-12-13) | The position is copied with the other fields, but pasted only into an image without a position; an image that has one keeps it |
| L1-Q9 | The confirmation's offer of L1-Q5 (decided 2026-12-13) | A check box that leaves those images' positions as they are, ticked from the start |
| L1-Q10 | "Remove" on an entry of Location Created (decided 2026-12-13) | The position belongs to the image, not to the place: the place's fields go, the position stays until its own line is emptied |
| L1-Q11 | An altitude without coordinates (decided 2026-12-13) | An altitude typed without coordinates gives the field's error. Emptying the coordinates removes the altitude too |
| L1-Q12 | The two lines' names (decided 2026-12-13) | "Position" (the coordinates) and "Altitude" (metres) |
| L1-Q13 | The camera's position and an edit of a place (decided 2026-12-13) | An edit of Location Created's places (the city, for example), on the window's image or on the other marked images, never writes the camera's position into XMP; it stays in the camera's Exif and is read from there. A position is written to XMP only when the user changes the position itself. Before, a place edit copied the camera's position into Location Created (T544). **The same holds for a metadata template with a place, also at the import (owner, 2026-12-13):** the template's place is written, the camera's position is not (T553) |

**A fault found on the way (2026-12-12, read in the code):** changing one sub-field of Location
Created (the city, for example) and choosing Apply to All Marked also gives the other images this
image's coordinates, which the window does not show; Paste All Fields carries them along in the
same way. Corrected in a task of its own before L1 (T544, done 2026-12-13).

### 4.2 The GPX file, the source and the fields (decided by the owner, 2026-12-13)

| # | Question | Answer |
|---|---|---|
| L-Q16 | What happens to a GPX file | It is used only in the Match GPX Track dialog: the images get positions by their capture times, and the file is then no longer needed. RawStride does not keep, remember or show it afterwards; the Map view draws no track (§2.2), only the dialog's preview does (§2.4) |
| L-Q17 | Where the position came from, in the Location section | Worked out each time from what the image already holds, never stored: **Camera** when the only position is the camera's Exif GPS in the file, or when the one in XMP equals it; **Added** otherwise (a GPX match, the map, the metadata window or another program). The final texts follow GR14 and the glossary (L-Q13) |
| L-Q18 | Which fields hold a position | Only standard fields: IPTC's Location Created and `exif:GPS*` in XMP (L-Q1 (b), L1-Q2). No field of RawStride's own, for a position, its source or a GPX file |

### 4.3 The catalog and the map (decided by the owner, 2026-12-13)

| # | Question | Answer |
|---|---|---|
| L-Q19 | The Map view in a catalog tab (ADR 0030) | It is there too, with the same switch Contact Sheet \| Map, and shows the tab's hits after search and filter, as the contact sheet (L-Q15). The positions come from the catalog with the hits; no file is read. When the tab's cap of 10,000 hits is reached (ADR 0030 K-Q94), the status line says so, so the map never lacks pins silently. Images on a disk not connected are shown as pins with the catalog's thumbnails in the filmstrip; setting or removing their position is refused with "Volume not connected", as every other write (ADR 0030 K-Q90; in L5) |
| L-Q20 | An original and its export on the map (ADR 0030 §5.9, K8) | (1) An edited image is one pin, the original's; its export is hidden under it as in the contact sheet, and gets a pin of its own only with View ▸ Show Exports as Own Images. (2) A position set or removed is written to the original only; the export keeps the position it got when it was exported. Known limit: an export made before the position was set lacks it until it is exported again. (3) The filmstrip's "has a position" mark and the status line's counts are the original's, also when the thumbnail shows the export. (4) An original without a position whose export has one counts as without a position; the export's is not used |
| L-Q21 | Search by place radius (ADR 0030 §7 named this ADR) | Not in this ADR (§6). An item in `docs/tasks/backlog.md`, taken up after L7 when the owner has used the map; a catalog tab's search shown on the map covers much of the need meanwhile |

**For L3's walkthrough (no new decision, 2026-12-13):** until L9 the map has only source A's
coastlines, lakes, borders and larger places (§2.5), enough to see where images were taken but
not to place one on a street. L3's and L4's hand checks are made against that, not against the
sketches' street-level background.

### 4.4 The map's limits (decided by the owner, 2026-12-13)

| # | Question | Answer |
|---|---|---|
| L-Q22 | How large an archive the map is measured on | 500,000 made-up positions, not the 250,000 of the catalog's measurements, so the archive can grow (owner, 2026-12-13). The limits: a zoom or a pan computes the clusters again in at most 50 ms (measured in L2); the Map view over All Photos opens in at most 1 s, and `latency.ps1` in a folder tab is unchanged with the Map view open (measured in L3). A limit not met: the owner chooses how to go on, as with the catalog's measurements (ADR 0030 K-Q59). How the map reaches it (only each hit's id and position fetched for the map; the filmstrip fetching only the cells shown; a catalog tab's 10,000 cap against a map of every hit) is settled in L2's and L3's questions. **Changed by L3-Q15 (owner, 2026-12-14):** L3 measures a full catalog tab of 10,000; the 500,000 of All Photos are measured in ADR 0030 K9. **Measured in L3 (owner, 2026-12-16):** the tab of 10,000 opens on the map in 33 ms; `latency.ps1` in a folder tab is unchanged with the Map view open (first change 5.2 ms with it, 5.0 ms without); a click on a cluster of 3,780 has a release frame of 21–22 ms, above 16 ms, which the owner accepts, as it did not feel slow in the hand check. **Measured in ADR 0030 K9 (T608; the owner's choice, 2026-12-19):** over 500,000 made-up images, 450,000 with a position, the map opens in 0.9 s, but every drawn frame takes 250–340 ms, an idle one as long as a pan, and the map adds 203 MB to the working set; the owner chose a new task, split in two (T617 and T618): the pins hold the image's place in the tab and its position, not a path (as L2-Q7), and a frame where nothing changed does no work over every pin. A click or a right-click on clusters built before the tab's list or positions changed does nothing until the clusters are built again in the background (at 500,000 positions under 1 s), and a click then acts on the new ones, so no image is reached that took another's place (owner, 2026-12-19; it replaces the same day's "acts on exactly the images they were built from", which needed an identity per image that survives a sort); the map's tests that build pins from paths, or read a pin's path, may be adapted to the new form if they assert the same (owner, 2026-12-19). **While the clusters are built again (owner, 2026-12-20, T618's cold read):** a right-click opens no menu at all, on a pin or off one (today a right-click before any build opens Set Position for Marked); a double-click opens an image only when its first click was let through, so it never opens the image that was current before; the test that showed clusters built for an earlier list still acting is replaced by one showing that a click on them does nothing, and the existing map tests that click on the map may first wait until the clusters are built for the tab as it is now, asserting the same. **Measured in T618 (owner's approval, 2026-12-20):** over the same 500,000, the map opens in at most 0.6 s and an idle or a pan frame takes at most 14.4 ms; the map adds 36.7 MB to the working set, accepted by the owner against L2-Q7's estimate of about 12 MB, which covered only each image's place and position (about 11 MB of it) and not the cluster index; a map menu already open is also closed while the clusters are built again, accepted by the owner (`known-limits-accepted.md`, The Map view) |

### 4.5 L2's questions (decided by the owner, 2026-12-13: every proposal approved)

| # | Question | Answer |
|---|---|---|
| L2-Q1 | The crate and its boundary with the interface | A new crate `rawstride-map` (the working name `pw-map` of §2.6) without egui. It works out ready shapes to draw: lines, areas, and place names with their positions. The painting in egui comes with L3 |
| L2-Q2 | A hand check in L2 | None. The owner first sees the map in L3, whose hand check covers the background too; L2 is checked by its tests and the measurement (L2-Q8) |
| L2-Q3 | Which Natural Earth data | Coastlines and land, lakes, country borders and larger places. The 1:10m scale when zoomed in (about 200 m accuracy, so an archipelago shows), 1:110m for the whole world. No rivers, roads or provinces |
| L2-Q4 | How the data enters the program | A tool in `tools/` (made in a task) converts Natural Earth's files once into a compact format of RawStride's own. The converted file is committed and built into the program; Natural Earth's version and the files' checksums are written down, and "Made with Natural Earth" goes into `THIRD-PARTY-NOTICES.txt`. Limit: at most about 15 MB added to the program [estimate, 2026-12-13; measured in the task]. Natural Earth's files are fetched once from naturalearthdata.com, by the owner or by an agent with the owner's yes |
| L2-Q5 | New dependencies | The tool may use a JSON reader (`serde_json`, already in `Cargo.lock` through other crates); approved by the owner for the tool only, never in the program. `rawstride-map` gets no new dependencies |
| L2-Q6 | Zoom and projection | Web Mercator with tiles of 256 points. With source A the map zooms in to about town level (zoom 12). The world is shown once, without repeating sideways |
| L2-Q7 | Clusters and the 50 ms limit (L-Q22) | The clusters are worked out in advance per zoom level, in the background, when the positions have been read; a pan or a zoom only reads from that, and the 50 ms limit applies to that read. Building it for 500,000 positions takes at most 2 s, outside the interface's thread. The map holds only each image's id and position (about 12 MB for 500,000 images [estimate, 2026-12-13]). Images at exactly the same point stay one cluster also at the largest zoom |
| L2-Q8 | The measurement | An ignored test on 500,000 made-up positions, gathered around a few hundred places plus spread ones, run in the optimised (ignored) run on the owner's PC; the result is written into this ADR. A limit not met: the owner chooses how to go on (ADR 0030 K-Q59) |
| L2-Q9 | Place names | Natural Earth's names (Latin script, not translated). Which places are shown depends on their size and the zoom; a name that would cover a more important one is left out |
| L2-Q10 | The position 0, 0 | Some cameras write 0, 0 when they have no GPS fix. It is shown as it is, without a guess, since L1 reads it as a position; written as a known limit |

**Decided during T557 (owner, 2026-12-13).** The converter `tools/natural-earth-convert`:
- rounds a coordinate within 1e-10 degrees of ±180° longitude or ±90° latitude to that value;
- attaches each hole to the smallest outer ring of the same record that encloses it (the shapefile
  format does not promise that a hole follows its outer ring);
- at minimum zoom 4, halves the simplification tolerance for a polygon that cannot be
  triangulated, down to one point at zoom 12, and then uses the polygon unsimplified;
- at minimum zoom 8, simplifies a polygon with a tolerance of one point at zoom 17 only when its
  unsimplified form cannot be triangulated (Antarctica, whose points south of `MAX_LATITUDE` the
  projection puts on one line).

None of these can be seen up to zoom 12 (L2-Q6).

### 4.6 L3's walkthrough (approved by the owner, 2026-12-14)

The step's goal; the hand check follows it (`docs/tasks/reviewing.md` §12).

The owner opens the folder of a trip, 270 images, and sees the contact sheet as usual. The row
above has a switch, Contact Sheet | Map. With Map chosen, the map takes the contact sheet's place,
zoomed so that all the folder's places are seen. Images close together are a round mark with a
count; a single image is a pin of its own. The status line says "182 with a position · 88 without".
The wheel zooms and the mouse drags the map; zooming in splits the groups.

Under the map lies a filmstrip with the same images, each showing whether it has a position. A
click on a group of 12 marks its images, and the filmstrip goes to the first of them. A rating with
the usual keys applies to all 12, as in the contact sheet. A click on an image in the filmstrip
shows its place on the map in a colour of its own.

Enter opens the image in the preview, and Escape goes back to the map. A filter on three stars
leaves only those images on the map. "Show only images without a position" leaves the 88 without
one in the filmstrip. Back in the contact sheet the same images are marked, and the map is later
found as it was left.

In a catalog tab, a search for `fiskgjuse` shows on the map where the species was photographed over
the years, images on a disk not connected included. An edited image and its export are one pin.

**Approved with it:**
1. The map shows all places the first time it is opened, and then stays where the user left it.
2. "Show only images without a position" acts on the filmstrip only; the pins stay on the map. The
   usual filters act on both.
3. A click in the map's filmstrip works as in the contact sheet, not as in the preview's
   filmstrip, where a click never changes the marking.
4. Enter and Escape go between the map and the preview.

**Differs from §2.2's sketches, as decided before:** no street-level background until L9 (§4.3); no
GPX track (L-Q16); no Location section until L4; no position set or removed on the map until L5. A
catalog tab's map shows the images the tab lists, at most 10,000, and the status line says when
there are more (L-Q19), until ADR 0030 K9 removes the cap (K-Q126).

### 4.7 L3's questions (decided by the owner, 2026-12-14: every proposal approved)

| # | Question | Answer |
|---|---|---|
| L3-Q1 | The key | **T** switches between the contact sheet and the map; it can be changed in Settings as the other keys |
| L3-Q2 | What is remembered | Each tab remembers whether it shows the map. At a new start the contact sheet is shown |
| L3-Q3 | The map's colours | **Changed by L9-Q13 (owner, 2026-12-17):** the map is light in both themes. Before: the map follows the theme: a muted dark map in the dark theme, a muted light one in the light theme. The filmstrip under it stays dark grey in both (ADR 0017 U1-Q4). Pins, groups and place names are clearly seen in both. The look of L9's online tiles in the dark theme is one of L9's questions |
| L3-Q4 | Zoom and pan | The wheel zooms at the pointer; buttons + and −; a button "Show All" shows all places again |
| L3-Q5 | An image whose place is outside what is shown | When it is chosen in the filmstrip, the map moves so that its pin is seen; the zoom is unchanged |
| L3-Q6 | A click on a pin or a group | Marks its images; Ctrl+click adds or removes them. A click on the empty map does nothing |
| L3-Q7 | A double click | On a group: zooms in so that it splits. On a single pin: opens the image in the preview |
| L3-Q8 | Images at exactly the same point | They stay one group at the largest zoom too (L2-Q7); the user steps between them in the filmstrip |
| L3-Q9 | Keys and the right-click menu | As in the contact sheet: rating, metadata, delete, and the right-click menu in the filmstrip. The arrows step in the filmstrip. A right-click on the map itself comes in L5 |
| L3-Q10 | Marked images that the check box hides in the filmstrip | They stay marked, and the map shows it. Ctrl+A marks only what the filmstrip shows |
| L3-Q11 | While a folder's positions are read | The map can be used at once and the pins are filled in. The status line says "Reading positions 120 of 270". A rating set meanwhile may go first |
| L3-Q12 | A file that cannot be read | Not counted as without a position. The status line says how many could not be read; the others are shown as usual |
| L3-Q13 | Something changes while the map is open | A position changed in the metadata window moves the pin at once. Changed and removed files are followed as in the contact sheet |
| L3-Q14 | No image has a position | The whole world with the text "No images with a position"; the images stay in the filmstrip. **Changed by L5-Q15 (owner, 2026-12-17):** the map can then be zoomed and dragged |
| L3-Q15 | The measurement (**changes L-Q22**) | A catalog tab lists at most 10,000 images until ADR 0030 K9, so L3 measures a full tab of 10,000 on the map, which opens in at most 1 s; the 500,000 of All Photos are measured in K9. `latency.ps1` in a folder tab unchanged with the Map view open is still measured in L3 |
| L3-Q16 | A new search or filter while the map is open (raised by the chain review of T575–T580) | In a catalog tab a changed search or filter shows all the new places. In a folder tab the map stays where it is when the filter changes |
| L3-Q17 | An image that leaves the list (a rating under a filter, a delete), so that another becomes current (raised by the chain review) | The map stays where it is until the user steps or clicks |
| L3-Q18 | The preview opened with "Show only images without a position" ticked (raised by the chain review) | The preview steps through all the tab's shown images, since the check box acts on the filmstrip only |
| L3-Q19 | Only the images in the map area (the owner's wish, 2026-12-22) | A second check box beside the first, "Show only images in the map area": the filmstrip holds only the images whose place is seen on the map now, and follows when the map is moved, zoomed or resized. It acts on the filmstrip only, as the other box (L3-Q18). The two exclude each other. Off from the start, kept per tab. The current image stays current and marked images stay marked (L3-Q10) when they leave the area, so the map never jumps while it is dragged; the cost: a rating or another command can act on images the filmstrip does not show. Ctrl+A marks only what the filmstrip shows. With none: "No images in the map area" |

### 4.8 L4's walkthrough (approved by the owner, 2026-12-16)

The step's goal; the hand check follows it (`docs/tasks/reviewing.md` §12).

The owner opens the folder of a trip and sees the contact sheet as usual. The inspector has a new
section, Location, under the others. The owner opens it and clicks an image taken with a camera
that has GPS. The section shows a small map with a pin where the image was taken, with the Map
view's background: coast, lakes, borders and larger places, no streets, so it shows roughly where,
not which house. Under the map stand the coordinates and the altitude ("59.32930, 18.06860 ·
12 m") and where the position came from: "Camera" when it is the camera's own, "Added" when it was
added afterwards, in the metadata window for example (L-Q17).

Stepping quickly with the arrows, the section stays still; when the owner stops on an image, it
shows that image's place after a moment. The preview and the contact sheet are as fast as before.
An image without a position shows "No position". **Copy** copies the position; **Show on Map**
switches to the map with the image chosen and its pin in view.

The preview's right column has the same section, under Info, Zoom and Histogram. A collapsed
section is remembered, in the inspector and in the preview, and then reads nothing at all. In a
catalog tab the section works the same, images on a disk not connected included. An edited image
with an export shows the original's position (L-Q20).

**Proposed with it, decided in L4's questions:**
1. Copy puts the position as text, "59.32930, 18.06860", which can be pasted into another
   image's Position field in the metadata window or into another program.
2. Show on Map in the preview closes the preview and shows the map with the image current; Escape
   does not lead back to the preview then.
3. The small map cannot be zoomed or dragged; a click on it does what Show on Map does.
4. With several images marked, the section shows the current image, as the other sections do.
5. A file that cannot be read shows "Position could not be read", not "No position".
6. The position 0, 0 is shown as it is, as in the Map view (L2-Q10).

**Differs from §2.2's sketches:** no street-level background until L9 (§4.3); "Source: Camera
(Exif)" becomes "Camera" or "Added" (L-Q17); no Set on Map… button until L5. **Proposed, decided
in L4's questions:** the sketch's line "City: – Country: –" is left out; the places are in the
metadata section and the metadata window.

**Measured:** `latency.ps1` in the preview with the section open and collapsed (§2.7).

### 4.9 L4's questions (decided by the owner, 2026-12-16: every proposal approved)

| # | Question | Answer |
|---|---|---|
| L4-Q1 | Where the section sits and how it starts | Last in the inspector and last in the preview's right column. Collapsed at the first start, then remembered, separately in the inspector and the preview, as the other sections. Collapsed, it reads nothing |
| L4-Q2 | The small map | The column's width, about 3:2. It follows the theme as the Map view (L3-Q3), zoomed to about town level, the nearest source A gives (zoom 10). The pin has the colour of the current image in the Map view. It cannot be zoomed or dragged; a click does what Show on Map does (§4.8 point 3) |
| L4-Q3 | What stands under the map | The coordinates with five decimals and the altitude ("59.32930, 18.06860 · 12 m"); only the coordinates when the image holds no altitude. Then "Source: Camera" or "Source: Added" (L-Q17). The sketch's City and Country line is left out |
| L4-Q4 | Copy | Puts the position as text, "59.32930, 18.06860", without the altitude, to be pasted into the metadata window's Position field or another program (§4.8 point 1). Greyed out without a position |
| L4-Q5 | Show on Map | The tab switches to the map; the image becomes current and marked, and the map moves so its pin is seen, the zoom unchanged (as L3-Q5). From the preview, the preview closes, and Escape does not lead back (§4.8 point 2). Greyed out without a position. No key of its own: **T** already switches to the map, which follows the current image |
| L4-Q6 | Several marked images | The section shows the current image, as the other sections (§4.8 point 4) |
| L4-Q7 | Faults and odd cases | A file that cannot be read shows "Position could not be read" (§4.8 point 5). A file type without metadata support (L-Q10) shows "No position". The position 0, 0 is shown as it is (§4.8 point 6, L2-Q10) |
| L4-Q8 | Something changes while the image is shown | A position changed in the metadata window shows at once, its source included (as L3-Q13). A file changed outside RawStride is read again; a file that disappears leaves the list, as in the contact sheet |
| L4-Q9 | A catalog tab | The position comes from the catalog and no file is read for it. The catalog keeps only the coordinates, so the altitude and the source are shown only when the disk is connected and the file has been read; on a disk not connected the coordinates stand alone, without an explaining text |
| L4-Q10 | The measurement | `latency.ps1` in the preview with the section open and collapsed. The limit: no noticeable slowdown against the section collapsed, judged as in L3 (5.0 against 5.2 ms there, L-Q22). A limit not met: the owner chooses how to go on (ADR 0030 K-Q59) |
| L4-Q11 | The section while a new image is read (raised by the chain review of T582–T584; decided 2026-12-16) | The section keeps the small map's place, an empty area of the map's size with the reading text, so it does not shrink and grow at each step (§4.8: "the section stays still"). **Changed by the owner, 2026-12-16 (L4's hand check, T585):** the area has the whole height of a shown position, the map, the line with the coordinates and the source line, so the column does not jump when it is scrolled to Location |

The edge cases of `docs/tasks/reviewing.md` §6: L4 writes nothing, so it has no batch and no write
that fails halfway, and the import is not touched; an image without a value shows "No position"; a
value read from the camera and one added are told apart as Camera and Added; a file that changes or
disappears is L4-Q8, what the user sees when it goes wrong L4-Q7. New glossary terms (Location,
Show on Map, No position, Camera and Added as a source, "Position could not be read") are added in
the tasks, with GR14's final texts (L-Q13).

### 4.10 L9's walkthrough (approved by the owner, 2026-12-17)

The step's goal; the hand check follows it (`docs/tasks/reviewing.md` §12).

The owner opens Settings and a new page, Map. It offers **Built-in map**, chosen by default, and
**Street map from the internet (OpenStreetMap)**. Under the choice a plain text says that the map
tiles are fetched from OpenStreetMap's servers, that they see this PC's IP address and which area
is viewed, and that no images or positions are sent.

The owner chooses the street map and goes to the Map view of a trip. The map looks as before, but
zooming in shows streets, houses and paths down to the level of a block. Tiles not yet fetched are
shown for a moment with the built-in map and then filled in. A corner says "© OpenStreetMap
contributors". The dark theme gives a dark street map, the light theme a light one. *(Changed by
L9-Q13 after the hand check, 2026-12-17: the map is light in both themes.)*

The Location section in the inspector then shows street level, so the owner sees which house an
image was taken at. A map already seen is shown at once the next time, also without network.
Without network and without a kept tile, the built-in map is shown with a quiet line saying that
the street map could not be fetched; no dialog. The preview and the contact sheet are as fast as
before.

**Differs from §2.2's sketches:** nothing; street level is what the sketches showed. Placing an
image on the map comes with L5.

**Checked before the questions (2026-12-17):** WinHTTP is already used for HTTPS by the update
check (ADR 0031 UC-Q4); the `png` crate is already in the program through egui. OpenStreetMap's
tile usage policy (operations.osmfoundation.org/policies/tiles, read 2026-12-17): a desktop
program may use the tiles, and heavy use can be blocked without notice; a clear, stable
User-Agent naming the program; tiles kept as the server's `Cache-Control`, `Expires` and `ETag`
say, or at least 7 days, with conditional requests for an expired tile and no no-cache headers;
only the tiles being viewed, no bulk or "download for offline" and no preloading of areas; "©
OpenStreetMap contributors" always seen on the map, linked to its copyright page; switching the
source without a new version recommended.

### 4.11 L9's questions (decided by the owner, 2026-12-17: every proposal approved)

| # | Question | Answer |
|---|---|---|
| L9-Q1 | The provider | OpenStreetMap's own tiles by default. The tile address and the attribution text are settings, so the source can be changed without a new version (the policy's recommendation). Providers of the same data with an API key (for example MapTiler, Thunderforest, Stadia Maps) are tried and written in only when needed, after their terms are checked |
| L9-Q2 | Where it is turned on | Only in Settings ▸ Map, where the text on what the provider sees stands (L-Q2). No button on the map itself |
| L9-Q3 | The setting's text | "Map tiles are fetched from OpenStreetMap's servers. They see this PC's IP address and which area is viewed. No images or positions are sent." The final texts follow GR14 and the glossary |
| L9-Q4 | The dark theme (L3-Q3) | **Changed by L9-Q13 (owner, 2026-12-17):** the tiles are not inverted. Before: in the dark theme the tiles' lightness is inverted and their colours muted, so the map is dark and its text readable; in the light theme they are muted lightly. Pins and groups are clearly seen in both |
| L9-Q5 | Zoom | With the street map the map zooms in to level 19 (blocks and houses); the built-in map stops at 12 (L2-Q6). The Location section's small map shows level 15 with the street map, otherwise level 10 as now (L4-Q2) |
| L9-Q6 | What is fetched | Only the tiles shown, in the Map view and in the Location section. The section follows the 200 ms rule, so fast stepping fetches nothing (§2.7). No preloading |
| L9-Q7 | The tiles kept on disk | In `%LOCALAPPDATA%\RawStride\map-tiles`, by default at most 500 MB, changeable, with a button "Empty". Each tile is kept as long as the server says, at least 7 days; an old tile is shown while it is fetched again. When the limit is reached, the tiles used longest ago are removed |
| L9-Q8 | No network, or a fetch that fails | Kept tiles are shown; a missing tile is drawn with the built-in map, and a corner of the map says "Map tiles could not be fetched"; no dialog. A provider that blocks gives the same text; Settings works as usual |
| L9-Q9 | The attribution | "© OpenStreetMap contributors" in the bottom right corner of the Map view and of the small map. A click opens OpenStreetMap's copyright page in the browser, as the update link (ADR 0031 UC-Q11) |
| L9-Q10 | How RawStride names itself | The User-Agent `RawStride/<version> (+<repository address>)`, the same in every version except the version number |
| L9-Q11 | TLS (L-Q7) and new dependencies | Windows' WinHTTP, as the update check (ADR 0031 UC-Q4): neither `rustls` nor `native-tls`, and no new crate. The only new direct dependency is `png` (MIT OR Apache-2.0, compatible with ADR 0002), already in the program through egui; approved by the owner, 2026-12-17 (`AGENTS.md` §3) |
| L9-Q12 | Measurement and hand check | Tiles are fetched and decoded in a thread of their own, with their own GPU budget (§2.7). `latency.ps1` with the Map view open, unchanged. The hand check follows the walkthrough (§4.10) |

The edge cases of `docs/tasks/reviewing.md` §6: L9 writes nothing into an image, so it has no
batch, no write that fails halfway and does not touch the import. A failed write to the tile
folder (a full disk) shows the tile without keeping it; a damaged kept tile is fetched again;
what the user sees when it goes wrong is L9-Q8. New glossary terms (Built-in map, Street map,
map tiles) are added in the tasks, with GR14's final texts (L-Q13).

### 4.12 After L9's hand check (decided by the owner, 2026-12-17)

At L9's hand check the light map was clearer than the dark one, both the built-in map and the
street map: the dark street map, with its lightness inverted, loses contrast and some of its
colours.

| # | Question | Answer |
|---|---|---|
| L9-Q13 | The map's colours in the dark theme (changes L3-Q3 and L9-Q4) | The map is light in both themes, the built-in map and the street map alike, in the Map view and in the Location section's small map (L4-Q2). In the dark theme it is a little darker than in the light theme, so that it does not glare in a dark window; street map tiles are never inverted. The filmstrip stays dark grey (L3-Q3). Pins, groups and place names are clearly seen on the light map in both themes, checked at the step's hand check. No setting to choose a dark map; one can be added later if it is missed |

### 4.13 L5's walkthrough (approved by the owner, 2026-12-17)

The step's goal; the hand check follows it (`docs/tasks/reviewing.md` §12).

The owner opens the folder of a trip and switches to the map, with the street map turned on. The
filmstrip under the map shows which images have no position. The owner ticks "Show only images
without a position", and the twelve images of an evening walk, taken when the camera had no GPS,
are left.

The owner marks three images from the square and drags them from the filmstrip onto the map. While
dragging, a small pile with the number 3 follows the pointer, and a pin shows where they will land.
The owner zooms in until the square is seen and drops them. A question says that three images get
this position; the owner answers yes. The pins appear where they were dropped, the images leave the
filmstrip because they no longer lack a position, the status line counts again "with a position ·
without", and the Location section in the inspector shows the place with "Source: Added".

Four other images were taken at the same church. The owner marks them, right-clicks on the church
on the map and chooses **Set Position for Marked**. The same question comes, and they get that
point.

One image already has the wrong place. The owner drags it to the right spot. Now the question says
that the image already has another position, with a box ticked from the start: keep the images'
positions as they are. This is what protects a position from being overwritten silently. The owner
unticks it and answers yes, and the image moves. *(Changed by L5-Q3, 2026-12-17: one image with a
position gets the question "Replace it?" without a box; the box is for several images.)*

In the preview the owner steps to an image without a position. The Location section shows "No
position" and the button **Set on Map…**. A click closes the preview and shows the map with the
image chosen, and a line at the top says to click where the image was taken, or press Escape to
cancel. The owner clicks, and the image gets its place.

An image has a position the owner wants to remove. **Remove Position** in the Location section, or
in the right-click menu, removes it. If the camera recorded a position, the camera's is shown
again; it stays in the file and cannot be removed. *(Changed by L5-Q6, 2026-12-17: Remove
Position always asks first, also for one image, as it cannot be undone.)*

Images in a catalog tab on a disk not connected cannot be changed: "Volume not connected", and
nothing is written. A file that cannot be written does not stop the others, and its error is shown
as when metadata is changed on several images. Everything is written while the map keeps
responding; the preview and the contact sheet are as fast as before.

**Proposed with it, decided in L5's questions:**
1. One image without a position gets its place at once, without a question; only several images,
   or an image that already has a position, give the question.
2. Images dropped on a pin or a cluster land exactly where they were dropped, not at the cluster's
   centre.
3. A position from the map has no altitude; an altitude the image had belongs to the old place and
   is removed.
4. Remove Position is greyed out when the image has only the camera's position, with a hover text
   saying the camera's position is never changed.
5. A pin already on the map cannot be dragged; an image is moved by dragging it from the filmstrip
   again, so a pin is never moved by mistake.
6. No undo: the program has undo only for moved files today. A wrong position is corrected by
   dragging the image again or with Remove Position.
7. Set on Map… leaves the map where it last was.
8. An edited image with an export: the position is written to the original only (already decided,
   L-Q20).

**Differs from §2.2's sketches:** the sketch's "Selection" box in the inspector ("3 images marked,
2 without a position") is left out; the status line already gives the counts. The sketch's text
says the position goes into Location Created only; it goes into both places (L-Q1 (b), L1-Q2).
The sketch has Remove Position beside Copy but no Show on Map; L5 has all three.

**Found in the code before the questions (2026-12-17):** dragging images from the filmstrip does
not exist yet and is new; the filmstrip under the map already has a right-click menu that acts on
the marked images, where Remove Position can be added.

**Measured:** `latency.ps1` in the preview with the Location section open, once; unchanged.

### 4.14 L5's questions (decided by the owner, 2026-12-17: every proposal approved)

| # | Question | Answer |
|---|---|---|
| L5-Q1 | Which images a drag carries | The marked images when the dragged image is marked, otherwise only the dragged image. The pile at the pointer shows the count. Dropped outside the map, or Escape while dragging, nothing happens. Dragged only from the filmstrip under the map, not from the contact sheet |
| L5-Q2 | Where the position lands | Exactly where dropped, also on a pin or a cluster (§4.13 point 2). While dragging, the tip of a pin shows the point |
| L5-Q3 | When a question is asked | One image without a position gets its place at once, without a question (§4.13 point 1). One image that has a position: "This image already has a position. Replace it?" with Replace and Cancel, and no box, which would make a yes do nothing. Several images: the question of Apply to All Marked in the metadata window, with the count, the line on how many already have another position and the box "Leave their positions as they are", ticked from the start (L1-Q5, L1-Q9). The camera's position counts as another position (L-Q3). **Changes §4.13's walkthrough** for one image with a position |
| L5-Q4 | The right-click on the map | On the map itself: a menu with **Set Position for Marked**, greyed out with no image marked. On a pin or a cluster: its images are marked as by a click, and the filmstrip's right-click menu opens, which holds Remove Position. **Amended by the owner, 2026-12-22:** only when all the marked images are in that pin or cluster. With no image marked the current image counts as the marked one, here and off a pin, where the item is no longer greyed for it. Otherwise the marking is kept and a short menu opens: **Set Position for Marked** and **Mark Images Here**, which marks its images as by a click. The marked images get the pin's place when all its images are at the same place, otherwise the point under the pointer (L5-Q2). With the pin's place, marked images already there are left as they are and not counted, so they keep their altitude. The cost: with other images marked, or another image current, the filmstrip's menu for the pin's images takes one more click |
| L5-Q5 | Set on Map… | In the Location section of the inspector and the preview, only for an image without a position, as the sketch. The map stays where it last was (§4.13 point 7), the pointer becomes a crosshair, and a line at the top says "Click on the map where {name} was taken. Press Esc to cancel." A click sets the position at once. Escape, another tab or the contact sheet cancels. On a disk not connected the button is greyed out, with the hover text "Volume not connected" |
| L5-Q6 | Remove Position | In the Location section beside Copy and Show on Map, and in the filmstrip's right-click menu; it acts on the marked images. It always asks first, also for one image, as it cannot be undone: "Remove the position of {n} images?" and, where it applies, "The camera's position is shown again for {k} of them." Greyed out when none of the images has an added position (§4.13 point 4). **Changes §4.13's walkthrough** for one image. **Amended by the owner, 2026-12-17 (T594's chain review):** the map knows only that an image has a position, not its source, so with several images marked the button is greyed only when none of them has a position; when all have only the camera's, a click reads them, writes nothing, and the status line says "None of these images has an added position." One image is greyed as above |
| L5-Q7 | The altitude | A position from the map has no altitude. An added altitude is removed (§4.13 point 3). A camera altitude is not shown with the new position either: it belongs to the camera's place |
| L5-Q8 | Undo and moving pins | No undo (§4.13 point 6). A pin on the map cannot be dragged (§4.13 point 5); an image is moved by dragging it from the filmstrip again |
| L5-Q9 | The write and its faults | Through the metadata window's write path; Tasks shows "Saving metadata: n of m", and each pin moves when its file is written. A file that fails does not stop the others: it goes into Tasks' error list with its file name and keeps its old place on the map. An image that got a position after the question keeps it when the box was ticked, as the write checks it again on the file (T547). A file that has disappeared gives an error in the list; a file changed outside RawStride is read again (L4-Q8) |
| L5-Q10 | A catalog tab | The catalog follows the write as with every other write. All images on a disk not connected: refused with "Volume not connected" before any question. Some of them: the question says "{k} images are on a volume not connected and are left as they are", and the others are written |
| L5-Q11 | File types and the export | A file type without metadata support is skipped and counted in the question, as in Apply to All Marked. The position is written to the original only, not to its export (L-Q20, §4.13 point 8) |
| L5-Q12 | "Show only images without a position" | An image that gets a position leaves the filmstrip; when it was the current image, the next becomes current, as in the contact sheet when a filter hides an image after a change |
| L5-Q13 | Texts and keys | Set Position for Marked, Set on Map…, Remove Position, the line "Click on the map…" and the questions' texts go into the glossary in the tasks, with GR14's final texts (L-Q13). No keys of their own: Set Position for Marked needs a point on the map, and Delete already deletes files |
| L5-Q14 | Measurement and hand check | `latency.ps1` in the preview with the Location section open, once, unchanged. Dragging over the street map feels as smooth as panning. The hand check follows the walkthrough (§4.13) |
| L5-Q15 | The map when no image has a position (raised when the tasks were written; decided 2026-12-17) | The map can be zoomed and dragged as usual, so the images of a camera without GPS can be placed; the text "No images with a position" stays until the first pin, and Show All Places returns to the whole world. **Changes L3-Q14**, where such a map showed the whole world and could not be moved |

The edge cases of `docs/tasks/reviewing.md` §6: one image and a batch are L5-Q3 and L5-Q6; the
import is not touched; an image without a value gets the position at once; a write that fails
halfway, for one image and in a batch, is L5-Q9; a value read from the camera counts as another
position (L5-Q3) and is shown again when an added one is removed (L5-Q6); a file that changes or
disappears is L5-Q9; what the user sees when it goes wrong is L5-Q9 and L5-Q10.

The map's own surface while dragging (owner, 2026-12-18, T596): the wheel and a drop from the
filmstrip act only on the map itself, never over its zoom buttons or its attribution link. In
egui 0.37 the map's `contains_pointer()` is also true over those controls, so the map's surface is
`contains_pointer()` less the controls' column and the link's rectangle as drawn in the last frame.

### 4.15 L6's and L7's walkthrough (approved by the owner, 2026-12-23)

The goal of both steps, since L6 shows the user nothing on its own; L7's hand check follows it
(`docs/tasks/reviewing.md` §12).

The owner comes home from a trip. The camera has no GPS, but the phone recorded a track each day.
The owner opens the trip's folder, marks the images and chooses **Match GPX Track** in the Edit
menu.

The owner adds two track files. The window shows which times they cover and draws the track on a
map, with the images where they end up. Under the map stands, for example: 82 matched, 4 outside
the track, 2 already have a position.

The track's times are in UTC. An image's own time zone is used when it has one, otherwise the zone
chosen in the window. If the camera's clock was 37 seconds wrong, the owner types that in, and the
images move on the map. A capture time already corrected in RawStride is used as corrected.
*(Changed by L7-Q5 and L7-Q6, 2026-12-23: the computer's zone is used without a choice, unless the
owner chooses another; a wrong clock is corrected with Adjust Capture Time… before.)*

An image between two track points is placed between them, in proportion to the time. Where the
track was broken for more than five minutes, the image gets no position. That limit can be changed.

Nothing has been written so far. **Write 82 Images** writes the positions as a task that can be
stopped, and files that fail are listed. RAW files are never changed; the position goes to the
sidecar. Images that already have a position are left alone unless the owner chooses otherwise.
RawStride then forgets the track (L-Q16).

**Proposed with it, decided in L6's and L7's questions:**
1. An image without a capture time is counted separately and gets no position.
2. A track file that is damaged or has no times gives a clear error; the other files can still be
   used.
3. Two tracks that cover the same time, from a phone and a watch for example, need a rule.
4. The tests use made-up tracks, not the owner's own: the repository is public.

**Later:** the undo of a whole run is decided in L7 (L-Q6); the offset worked out from a photo of a
clock comes after it (L-Q14).

### 4.16 L6's questions (decided by the owner, 2026-12-23: every proposal approved)

| # | Question | Answer |
|---|---|---|
| L6-Q1 | What counts in a GPX file | Only recorded tracks. Planned routes and saved places do not say where the user was at a certain time |
| L6-Q2 | Two tracks that cover the same time | Each image uses the track whose points are nearest the image's time. Points from two tracks are never mixed |
| L6-Q3 | A track in several parts, after a pause for example | Only the time decides: up to the longest gap (5 minutes unless changed) an image gets a position, also across a division |
| L6-Q4 | A damaged file | The whole file is refused with an explanation, so half a file is never used silently. The cost: a track broken off when the phone died has to be mended in another program |
| L6-Q5 | Single points without a time or with an impossible position | Skipped, and their number is shown. A file with no usable point left is refused |
| L6-Q6 | No altitude in one of the two nearest points | The image gets a position but no altitude |
| L6-Q7 | Images without a time zone | One chosen zone holds for the whole run. A trip over two zones or a change to summer time is matched in one run per part |
| L6-Q8 | The direction of the clock's error | What the user types is added to the camera's time: a clock 37 seconds slow is +37. It also holds for images with a time zone of their own. **Not used by L7** (L7-Q6, owner, 2026-12-23) |
| L6-Q9 | An image without a capture time | No position, and it is counted separately. The file's modification date is never used instead |
| L6-Q10 | Very large files | A file over 100 MB is refused. The limit is an estimate, not measured |
| L6-Q11 | The library that reads the file | `quick-xml`, approved as a direct dependency of `rawstride-map` (**changes L2-Q5**). Before, it was in `Cargo.lock` only through the interface's Linux parts. Its licence is MIT, compatible with ADR 0002 (checked by the reviewer, 2026-12-23, version 0.41.0) |
| L6-Q12 | The tests' tracks | Made up, not recorded: the repository is public |
| L6-Q13 | Two tracks at the same time, and the nearest one is broken there for longer than the longest gap | The other track is used, if it can give the image a position: only tracks that can are compared in L6-Q2 (owner, 2026-12-23) |
| L6-Q14 | An image whose own time zone is impossible, more than 14 hours from UTC | No position, and it is counted separately with that reason. The zone chosen in the window is never used instead (owner, 2026-12-23) |

The edge cases of `docs/tasks/reviewing.md` §6: one image and a batch are matched alike; the import
is not touched; an image without the value is L6-Q9; L6 writes nothing, so a write that fails is
L7's; what the user sees when a file cannot be used is L6-Q4, L6-Q5 and L6-Q10, with L7's texts.

### 4.17 L7's questions (decided by the owner, 2026-12-23: every proposal approved, L7-Q2 with one hand check for both parts)

| # | Question | Answer |
|---|---|---|
| L7-Q1 | Undoing a whole run (L-Q6) | No undo. When a run is done, **Mark Written Images** marks exactly the images that got a position, so Remove Position can take it away from them; the camera's own position is then shown again. The cost: a position added earlier, which the owner chose to replace, cannot be brought back |
| L7-Q2 | The step in two parts | Yes: **L7a** the window with the files, the map and the counts, which writes nothing; **L7b** the writing. One hand check for both, when L7b is done: the window first, then the writing, on copies of images |
| L7-Q3 | Where the code is until the hand check | On a branch of its own. It goes into `feature/gui-workspace` after the owner's hand check, an exception for L7, since it writes to many images at once |
| L7-Q4 | Which images | The marked ones; with none marked, all that the tab shows. The window can change between the two |
| L7-Q5 | The time zone | The image's capture time and the GPX file decide. An image's own zone is used when it has one. For an image without one the computer's zone is used, with summer or winter time as on **that image's own date**. Another zone can be chosen in the window, for images taken abroad; the choice is shown only when some image has no zone of its own, with their number. **Changed the same day** (owner, 2026-12-23, after the chain review); before: one zone for the run, suggested from the first image's date. It also changes L6-Q7, where one chosen zone held for the whole run, and §2.4's sketch |
| L7-Q6 | The camera's clock was wrong | No field for it: the photographer sees to it that the camera's clock is right. A wrong capture time is corrected first with Adjust Capture Time… (ADR 0020), and the corrected time is used. The cost: the images' capture times are changed, not only the matching. **Changed the same day** (owner, 2026-12-23); before: a field for a fast or slow clock. It leaves out the offset of §2.4 and §4.15 and L6-Q8's use; with it L-Q14 ("From a photo of the clock…") has nothing to fill in |
| L7-Q7 | Images that already have a position | A box, ticked from the start, leaves them as they are; the camera's position counts too (L-Q3). When it is unticked the window says how many positions are replaced |
| L7-Q8 | A damaged or unusable track file | The error stands beside the file, and the other files are still used. The window also says how many points were skipped (L6-Q5) |
| L7-Q9 | Images that get no position | Counted by reason: outside the track, too long a gap, no capture time, an impossible time zone |
| L7-Q10 | Stopping, and a file that cannot be written | Images already written keep their position, and the rest are left as they were. A file that fails does not stop the others and goes into the error list. A Stop button for this does not exist before L7 and is made in L7b |
| L7-Q11 | Images on a disk not connected | Left as they are, and counted in the window |
| L7-Q12 | Closing the program during a run | As Stop: images begun are finished, the rest are left as they were, and the user is told how many |
| L7-Q13 | Mark Written Images when a filter hides some of them | Those shown are marked, and the text says how many are hidden. The filter is not changed |
| L7-Q14 | An image whose zone cannot be understood | No position; counted as an impossible time zone. It holds also for a capture time in XMP with a malformed zone, which other reads ignore as a whole (ADR 0020 C2-Q2): the embedded time never takes its place here (the reviewer's reading, T677's cold read) |
| L7-Q15 | Catalog tabs | The window reads the image files there too, since the catalog has no time zone: an exception from L-Q19 for this window |
| L7-Q16 | The zone at a date | The feature `Win32_System_Time` of `windows-sys`, already a dependency, approved for `rawstride`. No new library |
| L7-Q17 | The chain's size | Seven tasks: the window and its map are two, the write and its button are two. One hand check, as L7-Q2 |
| L7-Q18 | The computer's zone cannot be had for the image's date | No position; counted as an impossible time zone. The program never guesses |
| L7-Q19 | An image without its own zone, taken in the hour that a clock change repeats or skips | Summer time in the repeated hour and winter time in the skipped one, as Windows does. The window shows a line with their number, only when there are such images, so that the user can check them on the map |
| L7-Q20 | The command in the preview | Not there: the preview has no menu bar. In the contact sheet and the map, as Adjust Capture Time… |
| L7-Q21 | One marked image | Counts as marked: the window starts with that one, and the user can change to all shown. It never concerns more images than meant |
| L7-Q22 | The window in two tasks | Yes: first the command, the images and their read, then the GPX files, the choices and the counts. Still one hand check |
| L7-Q23 | The GPX files, choices and counts in two tasks | Yes: first the files with their times and errors, then the zone, the choices, the counts and the greyed button. Still one hand check |
| L7-Q24 | Escape while typing in a field | Closes the window and forgets the files, as in Adjust Capture Time…; nothing has been written then |
| L7-Q25 | How a file's times are shown | "2026-07-15 08:12–16:47 (UTC+02:00)"; both dates and offsets when they differ, over midnight or a clock change |
| L7-Q26 | Two GPX files with the same name | The folder's name beside each; otherwise only the file's name |
| L7-Q27 | The write button while the images are read | "Write Images" without a number, and greyed, until every chosen image has been read, so that an early click never writes only some of them. The cost: the user waits for the reading |
| L7-Q28 | Which zone an empty field means | The label says it: "Time zone for the 12 images without one (empty: this computer's)" |
| L7-Q29 | The texts and order of the counts | "{n} images get a position."; "{n} of them have a position that is replaced."; "{n} images were taken in the hour of a clock change: check them on the map."; the images skipped and those that already have a position; "… are outside the track."; "… are in too long a gap in the track."; "… have no capture time."; "… have a time zone that cannot be used." A line only when it is not 0. The write button stands before Cancel, as Apply in Adjust Capture Time… |
| L7-Q30 | Where the track is shown | On a map in the window, as a preview, not in the tab's map. It zooms to the track when it opens, and shows only the track and the matched images, not the other pins. It has no heading |
| L7-Q31 | The images of L7-Q19 on the map | Yellow; a pin with a number too, if any of its images is one. The line under the map says so: "… check them on the map (yellow)." It changes L7-Q29's text. The cost: on the tab's map yellow is the current image |
| L7-Q32 | The track's colour | A clear red line, the same for all tracks, under the images. The cost: two tracks over each other cannot be told apart |
| L7-Q33 | A small program window | The map is never lower than about 200 points; then the content scrolls, and the write button and Cancel are always seen |
| L7-Q34 | The window's width | Wide from the start: about 900 points, or 90 % of the program window |
| L7-Q35 | The map in two tasks | Yes: first the map with the track, then the images on it. Still one hand check |
| L7-Q36 | A pin under the map's buttons | When the map shows all of the track it leaves room for the buttons at the left, so that nothing is under them. The cost: the track is drawn a little smaller. When the user has moved the map a pin can be under them, as in the Map view |
| L7-Q37 | An image that is another one, or has another capture time, than when the window read it | The capture time is checked again right before the write. If it has changed nothing is written, and the image is in the error list. The cost: such an image has to be matched again |
| L7-Q38 | Two RAW files with one name and different types (`TN1.ARW`, `TN1.NEF`) | Both are left out and counted in the window, as Adjust Capture Time leaves them out (ADR 0020 C3-Q16), since they share one sidecar (ADR 0007 Q8). RAW+JPEG is not concerned. The cost: such pairs get no position from a track |
| L7-Q39 | The write in two tasks | Yes: first the write to one image, tested on real files, then the run with Stop. Still one hand check |
| L7-Q40 | L7-Q38's pairs in a catalog tab, which holds only the hits | RawStride looks for the other RAW file on the disk when the window opens. If a folder cannot be read, its RAW files are left out and counted. The cost: the window can be a little slower, with a network disk for example |
| L7-Q41 | The write while RawStride is minimised | It goes on |
| L7-Q42 | Where the progress is seen | In Tasks, with Stop, and in the status line: "Writing positions: 12 of 82", since Tasks is not seen in the preview or with the columns hidden |
| L7-Q43 | Unsaved edits in the metadata window for an image that gets its position meanwhile | Accepted as a known limit: a later save of Location Created can put the old position back there. The position that RawStride uses first stays right |
| L7-Q44 | The text when the program is closed during the write | "40 images were not reached when positions were written, and are unchanged."; for an image where it is not known: "TN1.ARW: the position may or may not have been written." |
| L7-Q45 | The write button in two tasks | Yes: first the RAW pairs and the texts at exit, then the button, the row in Tasks and the pins. Still one hand check |
| L7-Q46 | What is shown after Stop | No numbers, since the images not reached would count: "Stopping…" in Tasks and "Writing positions: stopping…" in the status line |
| L7-Q47 | Where it is said that the write could not start | In the window, above its buttons, since it can cover the status line; the window stays with its GPX files |
| L7-Q48 | Positions and IPTC values, which are not read for any tab while the positions are written, so that another folder's images are not on the map until then | Accepted as a known limit, as for Set Position for Marked |
| L7-Q49 | The summary when another tab is the active one | The status line says that the positions are written, and the window is shown when the user goes back to the tab. If the tab is closed, the window is shown at once, with Mark Written Images greyed. The cost: the summary is seen a little later |
| L7-Q50 | Written images that are not seen (L7-Q13) | Those not shown in the tab, by a filter or since they were moved or deleted, are not marked: "{n} of them are not shown in the tab now and will not be marked." Those that only a box under the map hides from its filmstrip are marked, and a line of its own says how many |
| L7-Q51 | Failed images that may have got the position all the same | Not marked; a line says how many. The cost: the user checks them |
| L7-Q52 | The window when all went well | It is shown then too, since Mark Written Images is only there. The cost: one more click on OK, and once closed the button cannot be had back |
| L7-Q53 | The summary in two tasks | Yes: first the window with the numbers, then Mark Written Images. Still one hand check |
| L7-Q54 | Remove Position for several images after F5, or after the folder was opened again, while the positions were written: grey, since the positions are not known until the map has been open | Accepted as a known limit |
| L7-Q55 | Mark Written Images while a catalog tab's new list is held back by a compare or by a delete's confirmation that waits: greyed, since that list would clear the marks | Accepted as a known limit |
| L7-Q56 | Several runs whose summaries have not been seen | Each tab keeps its own until it is closed; none takes the place of another. If their tabs are gone they come one after the other |
| L7-Q57 | The status line when the run ends in another tab (L7-Q49) | "The writing of positions has ended. The summary is shown in the tab it was started from.", true also after Stop or a failure |
| L7-Q58 | The line for images left out because of the metadata window | "… its position was being changed in the metadata window.", true also when that save fails |
| L7-Q59 | A refused GPX file added again | It is read again, in its place in the list |

L7-Q18 and L7-Q19 come from T678's cold read, L7-Q20–L7-Q22 from T679's, L7-Q23–L7-Q26 from T680's, L7-Q27–L7-Q29 from T681's, L7-Q30 from the owner's question about the map (owner,
2026-12-23), L7-Q31–L7-Q35 from T682's cold read, L7-Q36 from T683's review and L7-Q37–L7-Q39
from T684's cold read (owner, 2026-12-24). L7-Q40–L7-Q45 come from T686's cold read and
L7-Q46–L7-Q48 from T687's and L7-Q49–L7-Q53 from T688's and L7-Q54–L7-Q55
from T689's (owner, 2026-12-24). L7-Q56–L7-Q59 come from two independent reviews of the whole of
L7 (owner, 2026-12-24; T699, T700).

L7-Q12–L7-Q17 come from the chain review; the owner approved every proposal, 2026-12-23. Its warning
for images on both sides of a clock change is not needed with L7-Q5 as changed.

The menu item is **Match GPX Track…** in the Edit menu, after Metadata…, without a key (L-Q13).

The edge cases of `docs/tasks/reviewing.md` §6: one image and a batch are matched and written alike;
the import is not touched; an image without the value is L6-Q9 and L7-Q9; a write that fails halfway
is L7-Q10; a position in the file versus a new one is L7-Q7; a file that disappears fails as in
L7-Q10; what the user sees when it goes wrong is L7-Q8–L7-Q11.

## 5. Steps

Each step ends with tests (GR11) and the owner's hand check; steps that change the preview also
with `latency.ps1`.

| Step | Content | Needs |
|---|---|---|
| **L1** | Editable coordinates and altitude of Location Created in the metadata window, with validation and writing (and the properties of L-Q1) | ADR 0007 revision if L-Q1 is (b) or (c) |
| **L2** | `pw-map`, plain part: projection, tile addressing, clustering; source A's data and its drawing; tests | New crate approved |
| **L3** | The Map view: pins, clusters, selection both ways, filmstrip, the status line; positions read only when needed (§2.7) | L2 |
| **L4** | The Location section in the inspector and the preview's right column, with Show on Map; `latency.ps1` | L3 |
| **L5** | Setting and removing a position on the map: drag and drop, context menu, Set on Map… and Remove Position in the Location section, the batch and its confirmation | L1, L4, L9 |
| **L6** | GPX reading and matching in plain Rust (interpolation, offset, longest gap, time zone), with tests on made-up tracks (L6-Q12) | ADR 0020's corrected time |
| **L7** | The Match GPX Track dialog, its preview and its task; L-Q6's undo if decided | L3, L6 |
| **L8** | Source B: an offline map file (L-Q9) | L2 |
| **L9** | Source C: online tiles, the disk cache, the setting and its text (L-Q2, L-Q7) | New dependencies approved |

Order (owner, 2026-12-12): L1, L2, L3, L4, L9, L5, L6, L7, then L8 as the owner chooses. L9 comes
before L5 because source A does not show streets, so an image cannot be placed on the right spot
with it; source A stays the default and L9's map is turned on by the user (L-Q2). Before that the
order was L1–L7, then L8 and L9. **Placed in the step plan** as order 11a (owner, 2026-12-03),
before ADR 0032 H2, which waits for L7 and not for L8. **ADR 0030 K9 and K10 and ADR 0035's
steps within one drive come between L5 and L6 (owner, 2026-12-14);** H2 still waits for L7.
**L6 moved forward, beside ADR 0030 K10a and without a hand check (owner, 2026-12-23):** it is
calculation only and shows the user nothing. L7's hand check covers the matching too. **L7 moved
forward, before ADR 0030 K10a2 (owner, 2026-12-23);** before that it came after K10.

## 6. Not included

- Place search and reverse geocoding (L-Q4): suggested place names are an item in
  `docs/tasks/backlog.md`, taken up after L5.
- Search by place radius (L-Q21): an item in `docs/tasks/backlog.md`.
- Vector map tiles and a vector renderer.
- Setting Location Shown in the Image from the map; the image direction (GPSImgDirection).
- Track formats other than GPX (for example KML or NMEA logs).
- Writing anything into a manufacturer RAW file (ADR 0007 §4: never).

## 7. Consequences

- **ADR 0007:** §6.3 and §6.7 revised for writing a position, depending on L-Q1 and L-Q3.
- **ADR 0017:** the §7.2 GPS row points here (2026-11-19); §2.3.1's "The GPS coordinates are
  read-only until the GPS ADR" points here (2026-11-21, on acceptance).
- **ADR 0025:** an option to leave the position out of an export (L-Q5, approved 2026-11-21);
  the amendment is written with L1, when the properties that hold a position are settled (ADR
  0025's steps, order 8 when this was written, were moved after this ADR's by the owner on
  2026-11-26, as order 12b).
- **ADR 0022:** the batch reading of values possibly shared (L-Q11).
- **New crate** `pw-map` (working name); new dependencies only with source C (an HTTP client, TLS,
  possibly a PNG decoder) and possibly B (SQLite for MBTiles), each approved by the owner and
  checked against ADR 0002; Natural Earth's data in the program (public domain).
- **Settings:** the map source, the cache size, the offline file, the online provider.
- **Glossary:** the new texts (L-Q13).
- With the Map view closed and the Location section collapsed nothing runs, so V1–V8 are
  unchanged for a user who does not use the function.
