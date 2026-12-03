# T411. Editor profiles: the Settings fields' texts, checks and Save rule — Done

- **Why:** ADR 0029 step P2 (`docs/adr/0029-editor-profiles.md` §2.1.2, P-Q14, P-Q16–P-Q19).
  The Settings window gets two fields per external program, Edit File and Export, a button that
  fills in the DxO PhotoLab profile, and texts that say what is wrong with a pattern. This task
  makes everything of that which can be tested without drawing: the fields' texts as a value, the
  check that greys Save, the rule that puts the fields into the programs at Save, and the texts
  the user sees. T412 draws them. Nothing the user sees changes in this task.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/editor_profile.rs`,
  `crates/pw-loupe/src/settings.rs`, `crates/pw-loupe/src/shell_text.rs`,
  `crates/pw-loupe/src/lib.rs`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, pure functions with their names, signatures and texts given, the
  tests specified, no design choice left.
- **What:**
  1. **`ProfileTexts`** (`editor_profile.rs`), with doc comments naming ADR 0029 §2.1.2 and T411:
     `#[derive(Clone, Debug, Default, PartialEq, Eq)] pub struct ProfileTexts { pub edit_file:
     String, pub export: String }`, the two fields' texts as the user types them, and:
     - `pub fn from_profile(profile: &EditorProfile) -> Self`: each rule as
       `NamePattern::to_text`, an absent rule as an empty text;
     - `pub fn dxo_photolab() -> Self`: `from_profile(&dxo_photolab_profile())`;
     - `pub fn check(text: &str) -> Result<Option<NamePattern>, PatternError>` (an associated
       function): a text that is empty after `trim()` is `Ok(None)` (no rule); otherwise
       `NamePattern::parse(text).map(Some)`;
     - `pub fn profile(&self) -> Result<EditorProfile, PatternError>`: both fields through
       `check`; the edit file field's error first when both are bad;
     - `pub fn is_dxo_photolab(&self) -> bool`: `self.profile() == Ok(dxo_photolab_profile())`
       (so surrounding spaces or `/` in a subfolder do not matter, any other difference does).
  2. **`pub fn apply_profile_texts(programs: &mut [ExternalProgram], texts: &[ProfileTexts]) ->
     Result<(), PatternError>`** (`settings.rs`, doc comment naming ADR 0029 §2.1.2, P-Q16 and
     T411): first checks every text (`profile()`), a text without a program too; if any is bad, returns its error (the first in
     the list's order) and changes nothing. Otherwise gives program `i` the profile of `texts[i]`
     for each `i` both slices have (with `zip`, no indexing); a program without a text keeps its
     profile, a text without a program is not used. It does not touch the companion suffixes;
     the caller calls `add_profile_suffixes` after it (T412), and calls it before
     `tidied_programs`, so the texts are still in step with the rows.
  3. **Texts** (`shell_text.rs`, ADR 0029 §2.1.2; `docs/tasks/README.md` rule 13). New
     `SettingsText` variants, each with a doc comment naming T411, and their texts in
     `settings_text`:
     - `EditFileRule` → `Edit File` (the label of the first field);
     - `ExportRule` → `Export` (the label of the second field);
     - `UseDxoProfile` → `Use DxO PhotoLab Profile` (the button, P-Q17);
     - `DxoSyncNote` → `DxO PhotoLab's setting "Synchronize metadata with XMP sidecar files" must
       be on, or it can write its own values over RawStride's.` (P-Q18);
     - `ProfileNote` → `Edit File and Export name the files a program leaves beside an image:
       {file} is the image's file name, {base} the name without its extension, {ext} the
       extension, and a subfolder may come first, as in Exports\{base}.jpg. An edit file's suffix
       is added to Companion File Suffixes on Save.` (P-Q19; the braces are literal text, not
       `format!` placeholders; the `\` and the `"` of `DxoSyncNote` need escaping or a raw
       string literal, `r#"…"#`, so that the text shown is exactly as written here);
     - `PatternInvalid` → `A pattern on the page External Programs is not valid.` (the tooltip of
       the greyed Save, P-Q16).
     And `pub fn pattern_error_text(error: PatternError) -> &'static str`, one whole sentence per
     variant:
     - `Empty` → `The pattern is empty.`
     - `EmptyPart` → `A folder or file name in the pattern is empty.`
     - `ForbiddenCharacter` → `A name in the pattern holds a character not allowed in file names, or starts or ends with a space, or ends with a dot.`
     - `BadFolderName` → `A subfolder cannot be . or .. or hold braces.`
     - `NamesTheImage` → `The pattern names the image itself.`
     - `BadPlaceholder` → `Only {file}, {base} and {ext} can stand in braces.`
     - `NoFileOrBase` → `The file name needs {file} or {base}.`
     `shell_text.rs` imports `PatternError` from `crate::editor_profile`.
  4. **`lib.rs`:** `ProfileTexts` added to `pub use editor_profile::{…}`, `apply_profile_texts`
     to `pub use settings::{…}`, `pattern_error_text` to `pub use shell_text::{…}`.
  5. **`docs/glossary.md`**, §6, after the row "At most {n} programs": one row each for
     "Edit File", "Export" (the two fields of a program row on the page External Programs, ADR
     0029 §2.1.2), "Use DxO PhotoLab Profile" (the button, P-Q17), and one row with the term
     cell `pattern errors` whose meaning lists the seven sentences of `pattern_error_text` and
     says they show under a bad field, and names the notes `DxoSyncNote`, `ProfileNote` and the
     tooltip `PatternInvalid` by their texts; each row ends "added by T411", in the table's form
     (`| – | <term> | <meaning> |`).
- **Tests to add:**
  - `editor_profile.rs`: `from_profile` of `dxo_photolab_profile()` gives `{file}.dop` and
    `{base}_DxO.jpg`, of the default profile two empty texts; `check("")` and `check("   ")` are
    `Ok(None)`, `check("{name}.dop")` is `Err(BadPlaceholder)`, `check("Exports/{base}.jpg")`
    gives a pattern whose `to_text` is `Exports\{base}.jpg`; `profile()` of two empty texts is the
    default profile, of an empty edit file and `{base}.jpg` only the export rule, of the edit
    file `{name}.dop` and the export `_DxO.jpg` `Err(BadPlaceholder)` (the edit file's error, not
    the export's `NoFileOrBase`); `is_dxo_photolab` is true for `dxo_photolab()` and for
    ` {file}.dop ` / `{base}_DxO.jpg`, false when either text differs or is empty;
    `ProfileTexts::from_profile(&p).profile() == Ok(p)` for the DxO profile, a subfolder export
    rule and the default.
  - `settings.rs` (with the test helper `program()`): program 0 without a profile and program 1
    with the DxO profile; texts `dxo_photolab()` and two empty texts give program 0 the DxO
    profile and program 1 none; texts `dxo_photolab()` and an edit file `{name}.dop` return
    `Err(BadPlaceholder)` and both programs keep their old profiles; with one text
    (`dxo_photolab()`) for the two programs, program 1 keeps its profile; with three texts for
    the two programs, the third bad, it returns the error and changes nothing.
  - `shell_text.rs`: the six new `SettingsText` texts exactly as above, and
    `pattern_error_text` for all seven variants exactly as above (one test each, or tables like
    `the_external_programs_section_has_the_texts_of_t200`).
- **Not in this task:** drawing the fields, the button, the notes and the greyed Save, and the
  window's state (T412). `main.rs` is not changed. No change to `NamePattern::parse` or to the
  `settings.txt` format. `PatternError::Empty` never comes out of `ProfileTexts` (an empty text
  is no rule); its text is there so the `match` is whole.
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. Existing tests are not changed.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Open | Added (ADR 0029 P2, first of T411 → T412; P-Q16–P-Q19 decided by the owner the same day). Cold read: the string literals' `\` and `"` named; the tests' inputs for two bad texts and for `apply_profile_texts` (start states, more texts than programs) given; a text without a program still blocks; suffixes and the order before `tidied_programs` left to T412 and said; the glossary's error row named. Sonnet kept: six files, but four are code in one crate, names and tests given, no gap left |
| 2026-12-03 | Ready for review | Added the profile field model, validation and Save rule, exact Settings and error texts, public exports, glossary entries and ten tests. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 6cb9321823ed80b57d4e30216f89558c85822a71`; `Tested state: files 8d28c248cfa630f4c9a16f6172b1e7f57ad023187b4c1b111816667e1d427795`; `Tested state: unchanged during the run`. `cargo fmt --all --check: OK`; `personal data: OK`; `cargo audit: OK` (five allowed warnings); `cargo test --workspace: OK` (3318 passed, 122 ignored, 0 failed); `cargo clippy --workspace --all-targets: OK`. |
| 2026-12-03 | Done | Reviewed: points 1–5 and every listed test are there; `profile()` returns the edit file's error first, `apply_profile_texts` checks every text (a text without a program too) before it changes anything, pairs with `zip`, and leaves the suffixes alone; the texts match the task word for word (raw strings for `\` and `"`); no panic paths outside tests. The API is the one T412 calls. The reviewer's `.\tools\check.ps1` all OK: 3318 passed, 0 failed, 122 ignored; no clippy warning; `Mode: ordinary`, same `Tested state` as above, unchanged during the run. Reviewer's fixes: the glossary row "pattern errors" in straight quotes like the rest of the table, and `Exports\{base}.jpg` in backticks (Markdown read `\{` as an escape); `docs/test-inventory.md`'s total line (T411 added, 3308 → 3318). Nothing the user sees changes, so no `CHANGELOG.md` line (T412 gets it). No leftovers. T412 set Open |
