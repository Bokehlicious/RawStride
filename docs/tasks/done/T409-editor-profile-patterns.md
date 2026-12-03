# T409. Editor profiles: the name pattern and the profile as data — Done

- **Why:** ADR 0029 step P1 (`docs/adr/0029-editor-profiles.md` §2.1, §2.1.1, P-Q1, P-Q8,
  P-Q14, P-Q15). An editor profile tells which files an editing program leaves beside an image,
  as two name patterns. This task adds the pattern and the profile as plain data, with no
  settings, window or folder listing yet; T410 keeps them in `settings.txt`.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/editor_profile.rs` (new),
  `crates/pw-loupe/src/lib.rs`, `docs/test-inventory.md` (the `pw-loupe` row gets
  `src/editor_profile.rs` in its file list, its tests and the counts; the file is over 100 kB,
  so it is changed by a script, never read whole).
- **Model:** Sonnet — one layer, three files, the types, functions and tests named, no design
  choice left.
- **What:**
  1. **`NamePattern`** in the new `editor_profile.rs` (`#[derive(Clone, Debug, PartialEq, Eq)]`),
     with two public fields: `pub folders: Vec<String>` (the subfolder names, outermost first,
     possibly empty) and `pub template: String` (the file name template), as read. Only values
     that `parse` gives are valid; nothing else in this task builds one by hand except point 7.
  2. **`NamePattern::parse(text: &str) -> Result<NamePattern, PatternError>`.** The text is
     trimmed; then split at every `\` and `/`. The last part is the file name template; the parts
     before it are subfolder names. `PatternError` (`#[derive(Clone, Copy, Debug, PartialEq,
     Eq)]`) has exactly these variants; the checks run **in this order**, and the first that
     fails is returned:
     1. `Empty`: the trimmed text is empty;
     2. `EmptyPart`: a part is empty (for example `a\\{file}.x`, `\{file}.x`, `Exports\`);
     3. `ForbiddenCharacter`: a part holds a control character (below U+0020, line breaks
        included) or one of `< > : " | ? *`, or starts or ends with a space, or ends with a `.`
        while being neither `.` nor `..` (Windows drops such spaces and dots), checked part by
        part from the left;
     4. `BadFolderName`: a subfolder name is `.` or `..`, or holds `{` or `}`;
     5. `NamesTheImage`: the pattern has no subfolder and its template, compared without regard
        to case, is `{file}` or `{base}.{ext}` (it would name the image itself);
     6. `BadPlaceholder`: the template holds a `{…}` other than `{file}`, `{base}` and `{ext}`
        (matched as written, lower case, so `{FILE}` is unknown), or a lone `{` or `}`;
     7. `NoFileOrBase`: the template holds neither `{file}` nor `{base}`.
     No `Display` is added: no text the user sees comes from this task (T410 writes the log
     line; P2 the window's text).
  3. **`NamePattern::to_text(&self) -> String`:** the subfolder names and the template joined with
     `\`. For every pattern `p` that `parse` gives, `parse(&p.to_text()) == Ok(p)`.
  4. **`NamePattern::fill(&self, image_name: &str) -> PathBuf`:** the relative path for one
     image's file name (the caller passes `file_name()`, no folder): `{file}` is the whole name,
     `{base}` the name up to its last `.`, `{ext}` what follows that `.`; a name without a `.` has
     itself as `{base}` and an empty `{ext}` (so `.hidden` gives `{base}` empty and `{ext}`
     `hidden`, `a.` gives `{base}` `a` and `{ext}` empty). The image name's case is kept. The
     template is filled in **one pass from the left**: text taken from the image name is never
     scanned for placeholders again (an image may be called `a{ext}.ARW`), so no chain of
     `str::replace`. The subfolder names come first, as path components. Example: `{file}.dop`
     with `IMG_1.ARW` gives `IMG_1.ARW.dop`; `Exports\{base}.jpg` gives
     `Path::new("Exports").join("IMG_1.jpg")`.
  5. **`NamePattern::companion_suffix(&self) -> Option<String>`:** `Some(s)` in lower case only
     when the pattern has no subfolder and the template is `{file}.<s>` or `{base}.<s>` (the
     placeholder compared as written), where `<s>` is not empty and holds no `{`, `}`, `.`, `,`,
     `/`, `\`, `:` or space (the rule of `settings::parse_companion_suffixes`, plus `,`, which
     separates that line's entries, and the braces). Otherwise `None`.
     Example: `{file}.dop` and `{base}.DOP` give `dop`; `{base}_DxO.jpg`, `Edits\{file}.dop`
     and `{file}.dop.bak` give `None`.
  6. **`EditorProfile`** (`#[derive(Clone, Debug, Default, PartialEq, Eq)]`):
     `edit_file: Option<NamePattern>` and `export: Option<NamePattern>`.
     - `is_active(&self) -> bool`: at least one of the two is `Some` (§2.1.1).
     - `companion_suffix(&self) -> Option<String>`: the edit file rule's, `None` without one.
  7. **`dxo_photolab_profile() -> EditorProfile`:** edit file `{file}.dop`, export
     `{base}_DxO.jpg` (P-Q3, P-Q14). Built without `unwrap`/`expect`: either from
     `NamePattern { … }` values directly, or with `parse(…).ok()`; a test checks that both rules
     are `Some` and equal `parse` of those texts.
  8. **`lib.rs`:** `mod editor_profile;` and
     `pub use editor_profile::{EditorProfile, NamePattern, PatternError, dxo_photolab_profile};`.
  9. **Doc comments** on each public item name ADR 0029 §2.1.1 and T409.
- **Tests to add** (in `editor_profile.rs`, `#[cfg(test)] mod tests`):
  - `parse` accepts `{file}.dop`, `{base}_DxO.jpg`, `{base}.{ext}.xmp`, `Exports\{base}.jpg`,
    `Exports/Web/{base}.jpg` (two subfolders), and `  {file}.dop  ` (trimmed);
  - `parse` refuses, one assertion each with the variant named: `""` and `"   "` → `Empty`;
    `a\\{file}.x`, `\{file}.x`, `Exports\` → `EmptyPart`; `C:\x\{file}.dop`, `{file}.d?p`,
    `{file}.dop` followed by a line break and more text, `Exports \{file}.dop`, `{file}.` →
    `ForbiddenCharacter`; `..\{file}.dop`, `.\{file}.dop`, `a{b\{file}.dop` → `BadFolderName`;
    `{file}`, `{base}.{ext}`, `{BASE}.{EXT}` → `NamesTheImage`; `{name}.dop`, `{file.dop`,
    `{file}}.dop`, `{FILE}.dop` → `BadPlaceholder`; `_DxO.jpg`, `{ext}.jpg` → `NoFileOrBase`;
  - `Exports\{file}` is accepted (it has a subfolder);
  - `to_text` and `parse` round-trip for every accepted pattern above, and `Exports/Web/{base}.jpg`
    comes back as `Exports\Web\{base}.jpg`;
  - `fill` for `IMG_1.ARW`, for `a.b.NEF` (`{base}` = `a.b`), for `README` (no `.`), for
    `.hidden` and `a.`, for `a{ext}.ARW` with `{base}_{ext}.jpg` (gives `a{ext}_ARW.jpg`), and
    with a subfolder (compared with `Path::join`);
  - `companion_suffix` for every example of point 5, and `None` for `{file}.a,b`;
  - `EditorProfile::default()` is not active and has no suffix; a profile with only an export rule
    is active and has no suffix; `dxo_photolab_profile()` is active, its suffix is `dop`, and its
    rules are as point 7.
- **Not in this task:** `settings.txt` and `ExternalProgram` (T410); the Settings window and the
  button that fills in the DxO PhotoLab profile (P2); matching against a folder listing, marks,
  the age rule (P3). No text the user sees is added. Windows' reserved names (`CON`, `NUL` …)
  are not refused (the rule is then simply never matched). A pattern such as `{base}.arw` may
  name the image itself on a disk that ignores case; `parse` cannot see that, so P3's matching
  must never link an image to itself.
- **Rules:** `docs/tasks/README.md` rules 1–12. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. The module does no file access.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P1, with T410). Waits for its cold read |
| 2026-12-03 | Open | Cold read: the `PatternError` variants were unnamed and the rules overlapped (`{BASE}.{EXT}` was both an unknown placeholder and the image's own name); now seven named variants checked in a fixed order, each test input with its variant. Added: the public fields of `NamePattern`; `fill` in one pass (an image may hold `{ext}` in its name) and its edge cases; trailing spaces and dots and control characters refused; `,` refused in a suffix (from T410's cold read); reserved names and a case-only self-match noted for P3; the `test-inventory.md` row. Sonnet kept: no design choice left after the fixes |
| 2026-12-03 | Ready for review | Added name patterns, the editor profile and the shipped DxO PhotoLab rules, with five tests. All check steps OK outside the sandbox (3301 passed, 122 ignored, 0 failed). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>Start and end:<br>`Tested state: HEAD fd6702cd929bf650140556b2b158e59a14f53313`<br>`Tested state: files 1d61f76c0f6454dd64f0914464be01e2c558c054219ea75d17268343f0aa0b34`<br>`Tested state: unchanged during the run` |
| 2026-12-03 | Done | Reviewed: points 1–9 and every listed test are there; `parse` runs the seven checks in the stated order (extra test inputs check the order), `fill` fills in one pass from the left, `companion_suffix` follows `settings::parse_companion_suffixes` plus `,` and the braces, no panic paths outside tests, no file access. The reviewer's `.\tools\check.ps1` all OK: 3301 passed, 0 failed, 122 ignored; no clippy warning (only the incremental cache's hard-link notes); `Mode: ordinary`, same `Tested state` as above, unchanged during the run. No change log line (nothing a user sees). Leftovers: Windows' reserved names and the case-only self-match go to P3's row in `plans/adr-0018-0025-steps.md`. T410 set Open |
