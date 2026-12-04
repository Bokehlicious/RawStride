# T434. The text-literal check reads every file of the program — Done

- **Why:** ADR 0034 Q-Z10, step 0 of splitting `main.rs` (owner, 2026-12-03: "`main.rs` split
  area by area, its step 0 first"). The test
  `the_drawing_code_passes_no_string_literal_to_a_text_call` reads only `main.rs`
  (`include_str!("main.rs")`), so code moved out of `main.rs` stops being checked and no test
  fails. The other 65 files in `crates/rawstride/src/` (`editor.rs`, `grid.rs`, `shell.rs`, …) are
  not checked today either. This task closes that gap before any code is moved.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (its test module only),
  `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, two files, the function and tests named, no design choice left.
- **What:** all in `main.rs`'s test module, around `TEXT_CALLS` and `literal_text_calls`.
  1. `literal_text_calls` takes the file's name as well as its text,
     `literal_text_calls(file: &str, source: &str)`, and each finding begins with that name
     instead of the fixed `main.rs:` (`"{file}:{line}: a string literal is passed to `{call}`"`).
  2. A match of a name from `TEXT_CALLS` counts only when the byte before it is not part of an
     identifier (an ASCII letter, digit or `_`), or the match is at the start of the text. Today
     `label(` also matches inside `property_label(`, and run over every file the check reports 19
     such places (`capture_time_text.rs`, `editor.rs`, `filter_text.rs`, `info_panel.rs`), all of
     them `property_label("…")`, which README rule 13 requires. `.label(`, `egui::Button::new(`
     and a call at the start of a line still count.
  3. So that point 2 does not narrow the check, add `small_button(`, `menu_button(` and
     `colored_label(` at the end of `TEXT_CALLS`, in that order. Today they are caught only because they contain `button(`
     or `label(` (7, 5 and 11 calls in `main.rs`); `selectable_label(` already has its own entry.
     With points 2 and 3 the check over every file finds nothing (checked before the task was
     written).
  4. The code checked ends at the file's test module: the first `\n#[cfg(test)]\nmod tests` **or**
     `\n#[cfg(test)]\npub(crate) mod tests` (`metadata.rs` writes the second). Other
     `#[cfg(test)]` items outside a test module (`capture_window.rs`, `template_io.rs`,
     `watcher.rs`, `main.rs`) are still checked; they give no finding.
  5. `the_drawing_code_passes_no_string_literal_to_a_text_call` checks every `.rs` file under
     `crates/rawstride/src/`, subfolders included, read at test time from
     `concat!(env!("CARGO_MANIFEST_DIR"), "/src")` with `std::fs`, so a file added later is checked
     without a change to the test. It names each file by its path relative to `src/` with `/`
     (`main.rs`, `editor.rs`, later for example `shell/menu.rs`), collects the findings of all
     files and fails with all of them, one per line, as today. `info_panel.rs` already does such a
     walk in its tests (`rust_sources`, and the `strip_prefix` and `.replace('\\', "/")` near it):
     copy the way, since `main.rs`'s tests are in the binary target and cannot call it.
  6. The test also fails if the files it read do not include `main.rs`, `lib.rs` and `editor.rs`,
     so a wrong folder cannot pass by reading nothing.
  7. Update the doc comments of `TEXT_CALLS` and `literal_text_calls` to say what they check now.
- **Tests to add:**
  - `the_check_ignores_a_longer_name_that_ends_in_a_text_call`: for the source
    `"fn f() {\n    property_label(\"dc:title\", Language::En);\n    my_button(\"x\");\n    ui.colored_label(red, \"x\");\n    ui.label(\"x\");\n}\n"`,
    `literal_text_calls("a.rs", …)` gives exactly, in the order of `TEXT_CALLS` as the function
    collects them,
    `["a.rs:5: a string literal is passed to `label(`", "a.rs:4: a string literal is passed to `colored_label(`"]`.
  - `the_check_names_the_file_it_reads`: `literal_text_calls("shell/menu.rs", "ui.button(\"x\");\n")`
    gives exactly `["shell/menu.rs:1: a string literal is passed to `button(`"]`.
  - In `the_check_finds_a_literal_passed_to_a_text_call`, only the call (`"main.rs"` as the new
    first argument) changes; its source and its expected findings stay as they are.
- **If the check finds something:** no finding is expected after points 2–4. If the finished test
  still reports a place, do not change that code and do not narrow the check: stop and report the
  list. Moving a text is a decision for the owner (README rule 13, "Existing hard-coded texts …
  stay where they are").
- **Not in this task:** moving any code out of `main.rs` (the later steps of Q-Z10); moving the
  check into a file of its own; names in `TEXT_CALLS` other than the three of point 3; other
  crates.
- **Rules:** `docs/tasks/README.md`. Test code may use `unwrap`/`expect` (`AGENTS.md` §3 covers
  non-test code). `docs/test-inventory.md` is changed by script (`CLAUDE.md` §4): the `rawstride`
  row's passed count goes up by two, and its sentence on `main.rs` passing no string literal
  straight to `label(` … says that the check now reads every file under `src/`.
- **Done when:** `.\tools\check.ps1` is all OK with two more passed tests than before, and
  `git diff --stat` shows only the two files above besides this task file and changes that were
  there before the task started.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-04 | Blocked | Added; waits for the cold read. The 19 `property_label(` places were found by running the same check over every file of `src/` before writing the task |
| 2026-12-04 | Open | Cold read: no other file needed. Fixed: the identifier rule would have dropped `small_button(`, `menu_button(` and `colored_label(` (23 calls in `main.rs`), so they are added to `TEXT_CALLS` (point 3; with them the check over every file finds nothing); the test module also ends at `pub(crate) mod tests` (point 4); `info_panel.rs`'s file walk named as the way to copy; exact expected findings in the new tests; "Done when" allows the task file and earlier changes |
| 2026-12-04 | Ready for review | The scanner reads all Rust sources under `crates/rawstride/src/` and reported no findings. Both new tests passed, bringing the `rawstride` total to 1964. All five steps of `check.ps1` passed.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD e0594aeb0ffc4d5cb9995aae64aa5dfaf391a054`<br>`Tested state: files 1b0a8af978c769a43b57b4b4ec3c20699723e2ff89193eb4bd2613810f8a236a`<br>`Tested state at end:`<br>`Tested state: HEAD e0594aeb0ffc4d5cb9995aae64aa5dfaf391a054`<br>`Tested state: files 1b0a8af978c769a43b57b4b4ec3c20699723e2ff89193eb4bd2613810f8a236a`<br>`Tested state: unchanged during the run` |
| 2026-12-04 | Done | Review: points 1–7 and both tests as written; `literal_text_calls` skips a match after an identifier byte, the walk copies `info_panel.rs`'s, and the check over every file of `src/` finds nothing. `docs/test-inventory.md`: the `rawstride` row 1962 → 1964 and its sentence on the check. Reviewer's `.\tools\check.ps1` all OK (same `files` state as the agent's run), only the incremental cache's hard-link warnings. No leftovers. The later steps of splitting `main.rs` stay with ADR 0034 Q-Z10 |
