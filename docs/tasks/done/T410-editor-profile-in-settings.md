# T410. Editor profiles: kept on the program's line in `settings.txt` — Done

- **Why:** ADR 0029 step P1 (`docs/adr/0029-editor-profiles.md` §2.1.1, P-Q2, P-Q8, P-Q15). Each
  program in the "Open in" list may carry an editor profile (T409's `EditorProfile`). This task
  keeps it in `settings.txt` on the program's own line, keeps it through the Settings window's
  Save, and adds an active profile's edit file suffix to the companion list. Nothing new is shown;
  P2 adds the profile section to the Settings window.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/settings.rs`,
  `crates/pw-loupe/src/lib.rs`, `crates/pw-loupe/src/main.rs` (two places, point 6),
  `crates/pw-loupe/src/external.rs` (tests only, point 1), `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, the functions, signature and places named, the line format and
  the tests specified; `main.rs` and `external.rs` get only the small changes of points 1 and 6.
- **What:**
  1. **`ExternalProgram`** (`settings.rs`) gets `pub profile: EditorProfile` (T409), with a doc
     comment naming ADR 0029 §2.1.1 and T410. Every place that builds an `ExternalProgram` gives
     it `profile: EditorProfile::default()` unless this task says otherwise: in `settings.rs`
     (`parse_external_program`, `tidied_programs`, the test helper `program()`), in the tests of
     `external.rs` (the helper `program()` and three more, plus `use crate::EditorProfile;` in
     its test module), and in `main.rs` where "Add Program" pushes a new program
     (`programs.push(ExternalProgram { name, path })`). The `settings.rs` test module imports
     `add_profile_suffixes`, `dxo_photolab_profile` and `NamePattern` as it needs.
  2. **Reading an `external_program` line** (`parse_external_program` and its caller in
     `load_settings_and_library`). The value is split at every `|`:
     - **two fields:** as today; the profile is `EditorProfile::default()`;
     - **four fields:** `<name> | <path> | <edit file rule> | <export rule>`. The name and the
       path follow today's rules (a bad name or path makes the whole line bad, as today). Each
       rule is trimmed; an empty rule is `None`; otherwise `NamePattern::parse`. A rule that
       `parse` refuses is `None`, the program is kept, and one problem per refused rule is
       added: `settings file {path}, line {number}: bad {edit file|export} rule "{rule}" for
       external_program, rule ignored`;
     - **any other count** (one, three, five or more fields): the line is bad and ignored with
       one problem, exactly as a bad line is today; the problem's text is not changed (the
       existing test
       `a_bad_external_program_line_gives_one_problem_and_a_good_line_after_it_is_read` checks
       it).
     The signature becomes
     `fn parse_external_program(value: &str) -> Option<(ExternalProgram, Vec<(&'static str, String)>)>`:
     the `Vec` holds one entry per refused rule, `("edit file", <rule text>)` or
     `("export", <rule text>)`, and the `EXTERNAL_PROGRAM` arm formats the problems from it. The
     rules are not looked at when the name or the path is bad (`None`, the one bad-value
     problem). The value is still checked before the count of programs (the comment at the
     `EXTERNAL_PROGRAM` arm); a sixth program gives only the "more than 5" problem, not its rule
     problems; a line with refused rules otherwise counts as a program.
  3. **Writing** (`external_program_lines`): a program whose profile is not active
     (`is_active()`) is written exactly as today, two fields. A program with an active profile is
     written `external_program = <name> | <path> | <edit> | <export>`, each rule as
     `NamePattern::to_text`, an absent rule as an empty text (so `… | <path> |  | {base}_DxO.jpg`
     when only the export rule is set). The round-trip check that leaves out a program
     `parse_external_program` would not give back as it is keeps a program only when it gets
     `Some((p, refused))` with `refused` empty and `p == *program` (so the profile is compared
     too; a hand-built `NamePattern` that does not round-trip drops its program from the file,
     as a bad name or path does today).
  4. **`tidied_programs`** keeps each program's profile unchanged; a program dropped for its name
     is dropped with its profile.
  5. **`pub fn add_profile_suffixes(settings: &mut Settings)`** (`settings.rs`, ADR 0029 P-Q15):
     for each program in the list's order whose profile gives `companion_suffix()` = `Some(s)`,
     `s` is pushed to the end of `settings.shell.companion_suffixes` when it is not already
     there (the list is lower case, so compare as is). Nothing is removed. Called at the end of
     `load_settings_and_library`, after every line is read (not on the early returns, which
     have no programs).
  6. **`main.rs`:** in the Settings window's Save, right after
     `chosen.shell.companion_suffixes = parse_companion_suffixes(&self.suffixes_text);`, call
     `add_profile_suffixes(&mut chosen);` (so a suffix removed from the field while its profile
     is active comes back on Save); add `add_profile_suffixes` and `EditorProfile` to a
     `use pw_loupe::{…}` list. Plus the one line of point 1. Nothing else in `main.rs` changes; the Settings window's
     program rows already move and remove whole `ExternalProgram` values, so the profile follows
     its program.
  7. **`lib.rs`:** `add_profile_suffixes` added to the `pub use settings::{…}` list.
  8. The doc comment of `EXTERNAL_PROGRAM` and of the functions changed above name the new line
     form (ADR 0029 §2.1.1, T410).
- **Tests to add** (`settings.rs` tests, with the file helpers already there; no real user path):
  - a four-field line with the DxO PhotoLab rules (`{file}.dop`, `{base}_DxO.jpg`) loads as
    `dxo_photolab_profile()`, no problem;
  - a four-field line with an empty edit file rule loads with only the export rule; one with an
    empty export rule loads with only the edit file rule; one with both empty loads with no
    profile and is saved back with two fields;
  - a four-field line with a refused rule (`{name}.dop`) keeps the program and the other rule and
    gives exactly one problem naming its line; with both rules refused, two problems;
  - a three-field line and a five-field line are each ignored with one problem naming the line;
  - save then load gives the same programs and profiles for: no profile, the DxO PhotoLab
    profile, only an export rule with a subfolder (`Exports\{base}.jpg`); the saved file's lines
    are exactly `external_program = Editor | C:\Programs\Editor\editor.exe` (two fields, no
    profile) and `external_program = Editor | C:\Programs\Editor\editor.exe | {file}.dop | {base}_DxO.jpg`;
  - the five-program limit still holds with profile lines (a sixth four-field line is ignored
    with the "more than 5" problem);
  - `tidied_programs` keeps a profile (and drops it with its program when the name and path
    give no name);
  - `add_profile_suffixes`: a file with `companion_suffixes = pp3` and a program with the DxO
    PhotoLab profile loads with `pp3, dop`; with `companion_suffixes = dop, pp3` it stays
    `dop, pp3`; a profile with only an export rule, or with the edit file rule
    `Edits\{file}.dop`, adds nothing; two programs whose profiles give `dop` add it once; a
    file without `companion_suffixes` (the default `dop, pp3, on1`) stays the default.
  - The existing tests of the `external_program` lines and of the saved file's text pass
    unchanged (a file without profiles is written as before).
- **Not in this task:** the profile section and the DxO PhotoLab button in the Settings window
  (P2); matching, marks and the age rule (P3); the preview switch (P4). No text the user sees is
  added (the problems are log lines). ADR 0019 is not changed.
- **Rules:** `docs/tasks/README.md` rules 1–12. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. Existing tests are not changed except where a test builds an
  `ExternalProgram` and needs the new field.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
- **The owner's hand check (P1, after T410 is Done):** with RawStride closed, add
  ` | {file}.dop | {base}_DxO.jpg` to the end of DxO PhotoLab's `external_program` line in
  `settings.txt`, and remove `dop` from `companion_suffixes`; start RawStride: Settings ▸ the
  companion field shows `dop` again; Save in the Settings window keeps the line's two rules
  (`settings.txt` read again); removing `dop` in the field and saving brings it back; "Open in
  DxO PhotoLab" works as before.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P1, after T409). Waits for T409 and its cold read |
| 2026-12-03 | Blocked | Cold read: the bad-line problem text is kept as it is (an existing test checks it; the task had changed it); `parse_external_program`'s new signature and the round-trip check named; a sixth program and a bad name or path give only their one problem; `EditorProfile` imported in `main.rs`; `external.rs`'s four test constructions and its import named; `,` refused in a suffix (fixed in T409). Sonnet kept: no design choice left after the fixes. Waits for T409 |
| 2026-12-03 | Open | T409 Done; its `NamePattern`, `EditorProfile`, `dxo_photolab_profile` and `companion_suffix` are as this task uses them (`parse` refuses `|`, so a rule never breaks the line's fields) |
| 2026-12-03 | Ready for review | Editor profiles round-trip on program lines and supply missing companion suffixes on load and Settings Save. Seven settings tests added. `check.ps1` all OK (3308 passed, 122 ignored, 0 failed). `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 420ac408308c7d201ab06db03775403d342b3cf3` and `Tested state: files 706ab787d55c0fba7306fda640aac5745617f43e3278507b2c06170b86eac052` at start and end. `Tested state: unchanged during the run`. |
| 2026-12-03 | Done | Review: every point and test of the task is there; the field split, the round-trip check (profile compared, refused rules drop the program from the file), the order before the five-program count, `add_profile_suffixes` after the early returns and in the Settings window's Save are as written; the window's rows edit `ExternalProgram` in place, so the profile follows its program. The reviewer put back what the rewritten doc comments of `EXTERNAL_PROGRAM`, `external_program_lines` and `parse_external_program` had lost (ADR 0019 §2.1, E-Q1, T200, the list's order, "the file need not exist"); comments only. CHANGELOG line under Added. `check.ps1` all OK (reviewer's run, after the comment fix); no clippy warning. Leftovers: none. Awaiting the owner's hand check (P1) |
