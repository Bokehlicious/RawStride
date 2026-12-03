# T417. Editor profiles: the export's confirmation and which exports are hidden — Done

- **Why:** ADR 0029 step P4 (`docs/adr/0029-editor-profiles.md` §2.2, §2.3.2, P-Q26, P-Q27).
  P3 links an export to its original by name only. P4 confirms the link by the export's
  `xmpMM:PreservedFileName` and hides an export in the image's folder under its original. This
  task writes the rules as plain data and functions beside T413's matching; nothing reads a file
  and nothing is wired into the shell yet: T418 reads the value, T419 makes the commands, T420
  hides the exports and confirms the marks, T421 shows the export in the preview. The first task
  of the chain T417 → T418 → T419 → T420 → T421.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/editor_files.rs`,
  `crates/pw-loupe/src/lib.rs` (the `pub use editor_files::{…}` list), `docs/test-inventory.md`
  (the `pw-loupe` unit-test row and the task list at the top; the file is over 100 kB, so it is
  changed by a script, never read whole).
- **Model:** Sonnet — one layer, three files, the types, functions and tests named, no design
  choice left.
- **What** (all in `editor_files.rs` unless named otherwise):
  1. **`Preserved`** (`#[derive(Clone, Debug, PartialEq, Eq)]`), what a file's
     `xmpMM:PreservedFileName` said: `Unread` (not read yet), `Absent` (read: no value, or the
     read failed, or the file's kind has no metadata support) and `Name(String)` (the value).
  2. **`ExportLink`** (`#[derive(Clone, Copy, Debug, PartialEq, Eq)]`), how an export found by
     name belongs to one original:
     - `Unread`: the value is not read yet; linked by name, and hidden (P-Q27: "until the value
       is read, a name match hides the export");
     - `ByName`: no value or a failed read; linked by name, not hidden (P-Q26, P-Q27);
     - `Confirmed`: the value is the original's file name; linked and hidden;
     - `Broken`: the value names another file; not linked (P-Q26).
     Two methods: `pub fn linked(self) -> bool` (all but `Broken`) and
     `pub fn hides(self) -> bool` (`Unread` and `Confirmed`).
  3. **`export_link(preserved: &Preserved, image_name: &str) -> ExportLink`:** `Unread` →
     `Unread`; `Absent` → `ByName`; `Name(value)` → `Confirmed` when `value.trim()` and
     `image_name` are equal after `to_lowercase()` (case ignored, as T413's matching), otherwise
     `Broken`. `image_name` is the original's `file_name()` (no folder).
  4. **`confirmed_matches(matches: Vec<ProfileMatch>, image_name: &str, preserved_of: impl
     Fn(&FoundFile) -> Preserved) -> Vec<ProfileMatch>`:** for each match with an export,
     `export_link(&preserved_of(export), image_name)`; when it is `Broken` the match's `export`
     becomes `None`. A match left with neither an edit file nor an export is dropped. The order
     is kept. (`edit_marks` and the inspector take the result as they take `image_matches`'.)
  5. **`hidden_exports(names: &[&str], programs: &[ExternalProgram], files: &EditorFiles,
     preserved_of: impl Fn(&str) -> Preserved) -> HashMap<String, String>`:** `names` are the
     file names (no folder) of one tab's files in one folder; the result maps each name hidden
     under its original to that original's name, both `to_lowercase()` (P-Q33: the shell makes
     the original current when the current image becomes hidden). When an export has several
     originals that are no candidates (a RAW+JPEG pair before the value is read), the first of
     them in `names`' order is given. `preserved_of` is asked with an export's name as found on
     disk (`FoundFile::relative`, which has no subfolder here, taken with `file_name()` and
     `to_str()`; an export whose name is not valid Unicode is skipped, which cannot occur since
     the names are read as `String`). The two closures of points 4 and 5 differ on purpose:
     `confirmed_matches` may see an export in a subfolder (`FoundFile`), `hidden_exports` only
     names of the folder. Both may be called more than once for the same export (a RAW+JPEG
     pair); they are pure lookups. The rule (P-Q27):
     - for each name, `image_matches(name, programs, files)`; each match's export that has **no
       subfolder** (`relative` has exactly one component) and whose name is among `names`
       (compared after `to_lowercase()`) is a **candidate** of that name when
       `export_link(&preserved_of(<export name>), name).hides()`;
     - **a hidden export is not matched as an original itself:** a candidate is hidden exactly
       when at least one of the names it is a candidate of is not itself a candidate (of any
       name), names compared after `to_lowercase()`;
     - an export in a subfolder is never hidden (it is never a tab file); an export whose
       original is not in `names` is never hidden.
     No program with an active profile, or empty `names`, gives an empty map. (`HashMap` is
     added to the module's `use std::collections::…`.)
  6. **`first_export(matches: &[ProfileMatch]) -> Option<&ProfileMatch>`:** the first match, in
     the list's order, whose `export` is `Some` (P-Q30: with several programs' exports, the first
     program in the list is shown).
  7. **`lib.rs`:** `Preserved`, `ExportLink`, `export_link`, `confirmed_matches`,
     `hidden_exports` and `first_export` added to the `pub use editor_files::{…}` list.
  8. **Doc comments** on each public item name ADR 0029 §2.3.2, the question (P-Q26, P-Q27 or
     P-Q30) and T417.
- **Tests to add** (in `editor_files.rs`' `#[cfg(test)] mod tests`, with the programs and
  `EditorFiles` built as T413's tests build them (`program`, `rules`, `dxo`, `names`, `found`,
  about lines 281–316), no disk access; in each `hidden_exports` test `files` is
  `EditorFiles::in_folder` of exactly the `names`, plus the subfolder in the subfolder test):
  - `export_link`: `Unread` → `Unread`; `Absent` → `ByName`; `Name("IMG_1.ARW")` for
    `IMG_1.ARW` → `Confirmed`, also as `Name("img_1.arw")` and `Name(" IMG_1.ARW ")`;
    `Name("IMG_1.JPG")` for `IMG_1.ARW` → `Broken`; `linked()` and `hides()` for all four;
  - `confirmed_matches` with the DxO PhotoLab profile and a folder holding `IMG_1.ARW`,
    `IMG_1.ARW.dop` and `IMG_1_DxO.jpg`: a value naming `IMG_1.ARW` keeps the export; a value
    naming `IMG_2.ARW` takes the export out and keeps the match with its edit file; the same
    without the `.dop` drops the match; `Unread` and `Absent` keep the export;
  - `hidden_exports`, the DxO PhotoLab profile:
    - `IMG_1.ARW` and `IMG_1_DxO.jpg`: hidden for `Unread` and for a value naming `IMG_1.ARW`
      (the result is `{"img_1_dxo.jpg": "img_1.arw"}`); not hidden for `Absent` or a value naming
      another file;
    - the pair `IMG_1.ARW`, `IMG_1.JPG` and `IMG_1_DxO.jpg`, all `Unread`, `names` in that
      order: the export's original is `"img_1.arw"` (the first of the two);
    - a RAW+JPEG pair `IMG_1.ARW`, `IMG_1.JPG` and `IMG_1_DxO.jpg`, `preserved_of` giving
      `Name("IMG_1.ARW")` for `IMG_1_DxO.jpg`: hidden, its original `"img_1.arw"` (the ARW confirms; the JPG's link is broken, which does not unhide it);
    - `IMG_1_DxO.jpg` alone (no original among the names): not hidden;
  - `hidden_exports` with an export rule `{base}.jpg` and `IMG_1.ARW`, `IMG_1.JPG`: the camera's
    JPEG is hidden while `Unread`, not hidden for `Absent` (P-Q27: a rule such as `{base}.jpg`
    never hides a camera's JPEG once read);
  - a hidden export is not an original: with `rules("", "{base}_DxO.jpg")`, names `IMG_1.ARW`,
    `IMG_1_DxO.jpg` and `IMG_1_DxO_DxO.jpg`, all `Unread`: `img_1_dxo.jpg` is hidden with
    the original `"img_1.arw"` (no candidate) and `img_1_dxo_dxo.jpg` is not (its only original is
    a candidate);
  - an export rule with a subfolder (`Exports\{base}.jpg`) hides nothing, also when a name in
    the folder equals the export's file name: `files` is
    `EditorFiles::in_folder(IMG_1.ARW, IMG_1.jpg).with_subfolder(&["Exports".to_owned()], IMG_1.jpg)`,
    and the test first asserts that `image_matches("IMG_1.ARW", …)[0].export` is
    `Exports\IMG_1.jpg`, then that the map is empty;
  - no active profile: empty map;
  - `first_export`: two programs, the first with only an edit file and the second with an
    export, gives the second; none with an export gives `None`.
  `docs/test-inventory.md`: the `pw-loupe` unit-test row (about line 21: the description and
  the count) and T417 added to the task list at the top (about line 4).
- **Not in this task:** reading the value (T418); the commands, keys and setting (T419); hiding
  in the tab, the counts and the marks' confirmation in the shell (T420); the preview (T421). No
  text the user sees is added.
- **Rules:** `docs/tasks/README.md` rules 1–12. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. T413's functions and types are not changed. No change to
  `editor_profile.rs` or `settings.rs`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (and this task's file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P4, first of T417 → T418 → T419 → T420 → T421). Waits for its cold read and the chain review |
| 2026-12-03 | Blocked | Cold read: doable with the named files; every test's result traced through point 5 and T413's code and found as written. Fixed: "hidden exactly when"; `file_name()` and `to_str()` without `unwrap`; why the two closures differ and that they are pure lookups; the tests build `files` from exactly `names`; the RAW+JPEG test's value named; the chain test's `rules(…)`; the subfolder test first asserts the export is found, so it cannot pass for the wrong reason; the test inventory's lines. Sonnet kept. Waits for the chain review |
| 2026-12-03 | Blocked | Chain review (T417–T421, one fresh agent): every name a later task uses comes from an earlier one with the same signature; P-Q29 follows from `refilter`, since Select All, Delete, Open in and the moves go through `visible` and the marks; every bullet of ADR §2.3.2 has a task. Most findings were already fixed after the cold reads (one read per parent folder, `fail_loading`, the compare closing, the badge, the Histogram, `hold_in_second_core`, the relative name). Fixed now: T418 keeps the values at a reload (the current image would otherwise move) and gives `Absent` when the paths cannot be made absolute; T418 `read_values_again` and T420 read again, after names read anew, the subfolder exports and the folder's `Absent` exports (an export listed while still being written); T420's subfolder read also with Show Exports as Own Images on, `cwd` only when a match has an export, `shown_total` without hashing; T421 builds the export list once per folder and only while Show Export is on, a third `latency.ps1` run with Show Export on. Accepted: a whole folder read failing shows the exports. Open, for the owner: a folder opened on an export file (from Explorer, a drop or the command line) hides that file at once and the current image moves to a neighbour; proposal in the report. No write chain, so `reviewing.md` §6's check question does not apply |
| 2026-12-03 | Blocked | The owner answered P-Q33 as proposed (ADR 0029 §2.3.2, §4): when the current image becomes a hidden export, its original becomes current. `hidden_exports` now returns a map from each hidden export to its original (the first non-candidate original in `names`' order); its tests assert the originals. T420 and T421 changed to match. |
| 2026-12-03 | Open | Cold read and chain review done, P-Q33 written in; T418–T421 stay Blocked until the task before each is Done |
| 2026-12-03 | Ready for review | Added the preserved-name link, hiding and first-export rules and ten unit tests. Ordinary check outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`: all five steps OK, 3361 passed, 122 ignored, 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 762b28f7ff282ff4b6d0785bb590dbcb833d54c1`<br>`Tested state: files 5cee8f9c0c41108852d853ab0981733316b0a9ab9536c96410fc822189fe7b5d`<br>`Tested state at end:`<br>`Tested state: HEAD 762b28f7ff282ff4b6d0785bb590dbcb833d54c1`<br>`Tested state: files 5cee8f9c0c41108852d853ab0981733316b0a9ab9536c96410fc822189fe7b5d`<br>`Tested state: unchanged during the run`. |
| 2026-12-03 | Done | Reviewed: points 1–8 and every listed test as written; the hiding rule (a candidate is hidden when one of its originals is no candidate, the first such in `names`' order) traced through `hidden_exports`, and the RAW+JPEG case with the JPG's link broken. `docs/test-inventory.md`: the `pw-loupe` row (1893 → 1903), its T417 sentence and the total (3351 → 3361). Reviewer's `.\tools\check.ps1` (ordinary, `PW_TESTDATA` set, same `files` state as the agent's run): all five steps OK, 3361 passed, 122 ignored, 0 failed; warning lines only the incremental cache's hard-link notes. No text the user sees, so no change-log line. Nothing left over. T418 next |
