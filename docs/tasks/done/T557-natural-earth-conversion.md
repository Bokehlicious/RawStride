# T557. ADR 0028 L2: Natural Earth's data converted and built in — Done

- **Why:** ADR 0028 step L2, §2.5 (source A), L2-Q3, L2-Q4 and L2-Q5 (decided by the owner
  2026-12-13, ADR 0028 §4.5). A tool in `tools/` converts Natural Earth's files once into T556's
  format; the result is committed in `rawstride-map` and built into the program from L3 on.
  Natural Earth is named in `THIRD-PARTY-NOTICES.txt`. Chain: T555 → T556 → T557 → T558 → T559.
- **What the reviewer checked (2026-12-13):**
  - The root `Cargo.toml` lists each tool as a workspace member by name (`members = ["crates/*",
    "tools/rea-probe", …]`); `tools/raw-engine-bench/Cargo.toml` is the pattern for a tool
    (`publish = false`, `[lints] workspace = true`).
  - Natural Earth gives its files as zip archives of shapefiles (`.shp`, `.shx`, `.dbf`, `.prj`,
    `.cpg` and a `VERSION.txt`). L2-Q5 allows `serde_json` in the tool for GeoJSON, but the files
    from naturalearthdata.com (L2-Q4) are shapefiles, so the tool reads them itself and gets **no
    dependency** besides `rawstride-map`.
  - `tools/check.ps1`'s personal-data step uses `git grep -I`, which skips files git sees as
    binary; `.gitattributes` marks binary types by extension.
  - `tools/third-party-notices.ps1` writes its sections from here-strings (`$iptc` is the pattern)
    and needs cargo-about 0.9.3 and the vcpkg packages (`tools/README.md`).
- **Before the task:** the owner (or an agent with the owner's yes, L2-Q4) has fetched these zip
  files from naturalearthdata.com ("Downloads") and unpacked each into a folder of its own name
  under `D:\PhotoWorkflowData\natural-earth\`, the zip kept beside it:
  `ne_10m_land`, `ne_10m_lakes`, `ne_10m_admin_0_boundary_lines_land`,
  `ne_10m_populated_places`, `ne_110m_land`, `ne_110m_lakes`,
  `ne_110m_admin_0_boundary_lines_land`. If one is missing, stop and ask; do not fetch anything.
- **Crates:** the tool `natural-earth-convert` (new), `rawstride-map`. **Files:**
  `tools/natural-earth-convert/Cargo.toml` (new), `tools/natural-earth-convert/src/main.rs` (new),
  `tools/natural-earth-convert/src/shapefile.rs` (new, `.shp` and `.dbf`),
  `crates/rawstride-map/data/natural-earth.rsmap` (new, written by the tool),
  `crates/rawstride-map/data/natural-earth.txt` (new), `Cargo.toml` (the root: one member, point
  1), `Cargo.lock` (written by cargo), `.gitattributes` (one line), `tools/third-party-notices.ps1`,
  `THIRD-PARTY-NOTICES.txt` (written by the script), `tools/README.md`, `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log). Of these, `Cargo.lock`, the `.rsmap` file
  and `THIRD-PARTY-NOTICES.txt` are written by tools, not by hand.
- **Model:** Opus — a reader of a binary file format, a new tool and more than eight files.
- **What:**
  1. **The tool.** `tools/natural-earth-convert/Cargo.toml` as `raw-engine-bench`'s, `name =
     "natural-earth-convert"`, `description = "Converts Natural Earth's shapefiles into the
     built-in map data of rawstride-map (development tool, ADR 0028 L2)"`, one dependency:
     `rawstride-map = { path = "../../crates/rawstride-map" }`. Added to the root `members` after
     `tools/raw-engine-bench`. Command line: `natural-earth-convert <input folder> <output file>`;
     it prints what it read and wrote and returns a non-zero exit code with a message on any error
     (no panic paths, `AGENTS.md` §3, also in a tool).
  2. **The shapefile reader** in `shapefile.rs`, only what these files need. The input folder
     holds `<name>\<name>.shp`, `.dbf` and (where present) `.cpg` and `<name>.VERSION.txt` for each
     of the seven names.
     - `.shp`: the 100-byte header: file code 9994 at byte 0 and the file length in 16-bit words
       at byte 24 are **big-endian**; the version 1000 at 28, the shape type at 32 and the
       bounding box are little-endian. Each record: a big-endian header (record number, content
       length in 16-bit words), then little-endian content. Shape types Point (1), PolyLine (3)
       and Polygon (5), and Null (0) skipped; any other type is an error naming the file and the
       record. Every length and every part index (against the point count) checked; no panic on
       any bytes.
     - Polygons: the parts are rings. The orientation is decided by the signed area **in the
       file's longitude and latitude, before projecting** (the projection turns `y` downwards and
       so reverses it): a clockwise ring starts a new polygon, a counter-clockwise ring is a hole of
       the polygon before it (the shapefile rule); a hole with no polygon before it is an error.
       The repeated closing point is dropped (T556's rings).
     - `.dbf` (dBASE III): the record count (`u32` at byte 4), the header length (`u16` at 8), the
       record length (`u16` at 10), the 32-byte field descriptors up to 0x0D (names zero-padded to
       11 bytes, type, length), the records in the same order as `.shp`'s, and the end byte 0x1A; a
       record marked deleted (`*`) is skipped in both. A text field is read only from the places
       file, and only when its `.cpg` says `UTF-8` (case and spaces ignored); otherwise an error.
       Number fields (types `N` and `F`) are parsed from their trimmed text; a blank value or one of
       `*` is missing.
  3. **Projection:** each point with `rawstride_map::to_world` (latitude clamped by it); a point
     it refuses is an error naming the file and the record.
  4. **The levels** (L2-Q3), each as a `LevelIn` for T556's `write`:
     | Min zoom | Data | Simplified | Grid zoom |
     |---|---|---|---|
     | 0 | the three `ne_110m_*` files | no | 2 |
     | 4 | the three `ne_10m_*` area and line files | `simplify_ring`/`simplify_line` with the tolerance of 1 point at zoom 7 (`1/(256·2⁷)`) | 5 |
     | 8 | the same, not simplified | no | 7 |
     Land polygons become `Land` fills and their rings (each closed again with its first point)
     `Coast` lines, **without** the segments that are not coast: a segment whose two ends both
     lie on longitude −180 or both on +180 (Natural Earth cuts land there), or both at a latitude
     at or below −`MAX_LATITUDE` (Antarctica's edge, clamped by the projection); a ring so cut
     gives several lines. Lake polygons become `Lake` fills and `Shore` lines; boundary lines
     become `Border` lines. Every feature of the seven files is used (no filter on feature class;
     no other Natural Earth file, L2-Q3). When `write` returns `TooManyPoints`, the tool raises
     that level's grid zoom by one and tries again, up to 9, and prints the grid zooms used; still
     too many at 9, or a `Triangulation` error, is printed with the level and feature, and the
     task stops and reports it (the owner decides).
  5. **The places** from `ne_10m_populated_places`: the fields `NAME`, `MIN_ZOOM`, `SCALERANK`
     and `POP_MAX` (names matched without regard to case); a missing field is an error (then stop
     and ask). `rank` is `SCALERANK` (a value outside 0–65535 or missing is an error), `min_zoom`
     is `MIN_ZOOM` as `f32` (missing or not finite is an error), `population` is `POP_MAX` (a
     negative or missing value as 0). A name longer than 255 bytes is an error.
  6. **The size** (L2-Q4): the tool prints the size of each level and of the places, and the
     total, before it writes. **Above 15 MB (15,728,640 bytes) it writes nothing and the task
     stops and reports it**; the owner decides (the level of zoom 4 left out, or another
     tolerance).
  7. **The data files.** Build with `cargo build --workspace` (not `-p`, `AGENTS.md` §5) and run
     `.\target\debug\natural-earth-convert.exe D:\PhotoWorkflowData\natural-earth crates\rawstride-map\data\natural-earth.rsmap`.
     `natural-earth.txt` says, in English: that the `.rsmap` file is made from Natural Earth
     (public domain, naturalearthdata.com) by `tools/natural-earth-convert`; the command above
     with `<input folder>` in place of the drive path; for each of the seven zips its name, the
     version from its `<name>.VERSION.txt` and its SHA-256 (`Get-FileHash -Algorithm SHA256`); the grid
     zooms and sizes the tool printed. `.gitattributes`: `*.rsmap binary` with the other binary
     types.
  8. **The notice:** in `tools/third-party-notices.ps1` a here-string `$naturalEarth` with "RawStride's
     built-in map background is made with Natural Earth. Free vector and raster map data @
     naturalearthdata.com. Natural Earth's data is in the public domain.", and in the `$sections`
     array, after the `IPTC and PLUS` entry,
     `(Get-Section 'Natural Earth' (ConvertTo-LfText $naturalEarth)),`. Run
     `.\tools\third-party-notices.ps1` and keep its output; if it cannot run here (cargo-about or
     the vcpkg packages missing), stop and ask. The diff of `THIRD-PARTY-NOTICES.txt` should hold
     the new section; anything more (the version in its header, for example) is kept, not
     reverted, and reported.
  9. **`tools/README.md`:** a paragraph on `natural-earth-convert`: what it reads, where the files
     come from, the command of point 7, that the result is committed and the tool is run again
     only when the data is to be renewed.
  10. **Tests** of the tool in `tools/natural-earth-convert/src/shapefile.rs` (`#[cfg(test)]`),
      on bytes made in the test, not on Natural Earth's files.
- **Tests to add:**
  - The `.shp` reader: a made-up file with one Point, one PolyLine of two parts and one Polygon
    with an outer ring (clockwise) and a hole (counter-clockwise) reads to the expected shapes, the
    closing points dropped and the hole under its outer ring; a Null record skipped; a PolygonZ
    (15) is an error; the file cut at every length is an error, never a panic.
  - The `.dbf` reader: a made-up file with a text field holding "Göteborg" and a number field
    reads both; a deleted record is skipped; without a `UTF-8` `.cpg` the text field is an error.
- **Not in this task:** using the data (`built_in` and the shapes, T559); rivers, roads,
  provinces (L2-Q3: none); places from the 110m file (the 10m file's `MIN_ZOOM` covers every
  zoom).
- **Rules:** `docs/tasks/README.md` rules 1–12; no dependency besides `rawstride-map` in the
  tool; no change in any shipped crate's `Cargo.toml`; nothing is fetched from the network.
- **Done when:** `.\tools\check.ps1` is all OK, the size and grid zooms are in the log, and
  `git status` and `git diff --stat` show only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (ADR 0028 L2, L2-Q3–L2-Q5); waits for T556 and Natural Earth's files |
| 2026-12-13 | Blocked | Cold read: the `.shp` header's and records' byte order, part indices checked; ring orientation decided before projecting; no Coast along ±180° and Antarctica's clamped edge; `<name>.VERSION.txt` and the input folder's layout; `.cpg` only for the places; the `.dbf` layout; `SCALERANK` and `MIN_ZOOM` checked; a triangulation error or too many points at grid zoom 9 stops the task; nothing written above 15 MB; the notice's `$sections` line; a wider notices diff kept and reported; no feature filter |
| 2026-12-13 | Blocked | T556 done; still waits for Natural Earth's files under `D:\PhotoWorkflowData\natural-earth\` ("Before the task"). T556's review noted for this run: overlapping holes are not detected, and the inside check of a large hole may be slow |
| 2026-12-13 | Open | The seven zips fetched by the reviewer with the owner's yes, from Natural Earth's download server `naciscdn.org/naturalearth/` (the site's own download address answered with an error), each tested and unpacked under `D:\PhotoWorkflowData\natural-earth\`, the zip beside it. Versions: `ne_10m_land` 5.1.1, `ne_10m_lakes` 5.0.0, `ne_10m_admin_0_boundary_lines_land` 5.1.0, `ne_10m_populated_places` 5.1.2, `ne_110m_land` 4.1.0, `ne_110m_lakes` 5.0.0, `ne_110m_admin_0_boundary_lines_land` 5.1.0; every `.cpg` says `UTF-8` |
| 2026-12-13 | Open | The owner approved rounding within 1e-10 degrees of ±180° longitude and ±90° latitude in the converter. All seven datasets were read. Conversion stopped before writing at minimum zoom 4, `ne_10m_land.shp` record 1, polygon 2 (fill 1 in level 1). The prescribed simplification introduced crossing edges in the outer ring. The original ring and the ring simplified with one eighth of the tolerance both triangulated in isolation. No level sizes were produced. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state at start:` and `Tested state at end:` both `Tested state: HEAD e7a2623548ebf0f267bbb0fab4ab66c5297a802b` and `Tested state: files e1d3924f8a034260eed563907cbd36f4ba5e9bf58dbb288fa2a3a6275ff50385`; `Tested state: unchanged during the run`. All check steps OK (4368 passed, 142 ignored, 0 failed). |
| 2026-12-13 | Ready for review | The owner approved halving the zoom-4 tolerance for each polygon that fails triangulation and using its original geometry after the retries, attaching each hole to the smallest enclosing outer ring in the same record, and using a one-point tolerance at zoom 17 only when original zoom-8 geometry fails. Zoom 4 retries through a one-point tolerance at zoom 12 before using the original. The zoom-8 fallback was used once, for `ne_10m_land.shp` record 1, polygon 1. Minimum zoom 0/grid 2: 98678 bytes; zoom 4/grid 5: 4711708 bytes; zoom 8/grid 7: 10661710 bytes; places: 200001 bytes; header: 14 bytes; total: 15672111 bytes, 56529 below the limit. A second conversion had identical SHA-256, and the map reader decoded 8720 cells and 7342 places. Regenerated notices add only the Natural Earth section. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state at start:` and `Tested state at end:` both `Tested state: HEAD e7a2623548ebf0f267bbb0fab4ab66c5297a802b` and `Tested state: files ef0f8499a1d8b191e4f98f4db443433be382746ca202ebf815ff856893fca67a`; `Tested state: unchanged during the run`. All check steps OK (4372 passed, 142 ignored, 0 failed). |
| 2026-12-13 | Open | Review (the reviewer's `check.ps1` all OK, 4372 passed, 142 ignored, 0 failed; an extra code review by a fresh agent, `reviewing.md` §8.3): no bugs in the code; the owner's four decisions kept and written into ADR 0028 §4.5 (the zoom-8 fallback is Antarctica, whose 772 points south of `MAX_LATITUDE` the projection puts on one line). The optional `.dbf` end marker (`ne_110m_land` lacks it) is accepted. **Left to do:** (1) the `.shp` truncation test fails at the header's length check for every cut, so it never reaches the records: for every cut length, also test a copy whose header length (bytes 24–28, big-endian 16-bit words) is set to the cut length; a cut not at a record boundary is an error, a cut at a boundary reads the records before it, and none panics (an odd length stays an error at the header). (2) `natural-earth.txt`: one sentence that the tool retries the zoom-4 tolerance and uses the zoom-8 fallback (ADR 0028 §4.5), and the polygons the tool printed for each. (3) `tools/README.md`: the files are fetched from Natural Earth's download server `naciscdn.org/naturalearth/` when the site's own download address fails. The `.rsmap` file is not written again unless the tool's code changes. Noted for Done: the file is 56,529 bytes below the 15 MB limit (renewed data may exceed it); a ring cut at ±180° whose fill is simplified away at zoom 4 keeps a coast piece of under a point; a hole touching its outer ring stops the conversion with an error; `****` in a `.dbf` number field is an error, not missing. |
| 2026-12-13 | Ready for review | The shapefile test now tries every cut with the original header and with its file length adjusted to the cut. At record boundaries it verifies the complete record prefix, at non-boundaries it expects an error, and odd lengths with a complete header fail the length check. The provenance file lists all 43 zoom-4 tolerance retries and the one zoom-8 fallback. The tools README names the alternate Natural Earth download server. The map was not regenerated and its SHA-256 is unchanged. Minimum zoom 0/grid 2: 98678 bytes; zoom 4/grid 5: 4711708 bytes; zoom 8/grid 7: 10661710 bytes; places: 200001 bytes; header: 14 bytes; total: 15672111 bytes, 56529 below the limit. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state at start:` and `Tested state at end:` both `Tested state: HEAD e7a2623548ebf0f267bbb0fab4ab66c5297a802b` and `Tested state: files e4b1461bf837d805ca9690c4bb990e692ed07674c425e6350ac37c372234e381`; `Tested state: unchanged during the run`. All check steps OK (4372 passed, 142 ignored, 0 failed). |
| 2026-12-13 | Done | Reviewed: the truncation test now also cuts with the header length corrected (every record boundary reads the records before it, every other cut is an error); `natural-earth.txt` lists the 43 zoom-4 retries and the one zoom-8 fallback; `tools/README.md` names `naciscdn.org`. The reviewer's `check.ps1` all OK (4372 passed, 142 ignored, 0 failed; clippy without warnings), tested state files `e4b1461b…`, unchanged during the run. Owner decisions in ADR 0028 §4.5. Leftovers: the 15 MB margin to `known-limits.md`, "For developers", "The map (ADR 0028)"; the coast piece under a point at ±180° at zoom 4, a hole touching its outer ring, and `****` in a `.dbf` number field stay in this log (theoretical, not in the current data). No `CHANGELOG.md` line: the data is used from L3 on. T558 set Open. |
