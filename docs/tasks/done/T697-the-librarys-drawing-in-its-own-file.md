# T697. The library's drawing in a file of its own — Done

- **Why:** ADR 0034 Q-Z10, step 1 of splitting `main.rs` (owner, 2026-12-24: steps 1 and 2 now). The user notices nothing. `main.rs` has over 82,000 lines; the code that draws the library is one area that can be read by itself. Tasks (the rows and progress of imports and writes) stays in `main.rs`: L7 has just changed it and waits for its hand check.
- **Crates:** `rawstride`. **Files:** `src/main.rs`, a new `src/library_view.rs`; `docs/test-inventory.md`.
- **What:**
  1. A new module of the program, `mod library_view;` in `main.rs` beside `mod inspector;`, with a `//!` comment that says what it holds. It gets these three blocks of `main.rs`, in their order, with their comments and attributes:
     - from `enum LibrarySection` through `const LIST_HEIGHT_SHARE`;
     - from `enum FolderKey` through `fn draw_collection_rows`, with the `impl Loupe` that holds `library_pointer` and `finish_library_pointer`;
     - from `fn tree_row_layout` through `fn draw_folder_list`.
  2. What stays in `main.rs`: the section bands between the first two blocks (`BandSection` through `draw_band_with`, with `library_focus_outline` and `with_field_border`), which the inspector and the metadata window also use; and everything from `enum TaskAction` through `fn draw_positions_row`.
  3. **Nothing but the move:** no name, body, comment, order or behaviour changes. The only differences allowed are `pub(crate)` on what `main.rs` or its tests use (also fields and methods, and a type in the signature or a field of such an item; not on anything else), the `use` lines, and what `rustfmt` does because of these.
  4. The new file names what it uses, as `match_gpx_window.rs` does; no `use super::*` or `use crate::*`. `main.rs` drops the imports it no longer needs. A name that only the tests need from `main.rs` is imported there under `#[cfg(test)]`, each such `use` on one line after `rustfmt` (several if needed): the check for Swedish letters in `info_panel.rs` skips the code after a longer one.
- **Tests to add:** none. **Tests to change:** none; not one line of `main.rs`'s test module changes, so the same tests show that the same code runs. They stay in `main.rs`: most draw the whole window with helpers the other tests share.
- **Not in this task:** moving tests; Tasks; the bands; anything that could be written better. Report it instead.
- **Rules:** no new dependency, no `#[allow(…)]` that was not there. In `docs/test-inventory.md` only the new file's name is added to the list in the `rawstride` row, by script; the counts stay.
- **Done when:** `.\tools\check.ps1` is all OK with the same counts as on `origin/l7/match-gpx-track` (the reviewer runs it on GitHub), and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-24 | Blocked | Written from the map of 2026-12-02 (its step 1) and the code as it is on L7's branch; waits for its cold read |
| 2026-12-24 | Open | Cold read (one fresh agent for T697 and T698, read only): ready after two additions, which the reviewer checked in the code and wrote in. `non_test_code` in `info_panel.rs` blanks a `#[cfg(test)]` item from a line ending in `{` to the next line that is only `}`, so a longer import would hide code from the check for Swedish letters (point 4); and a type in the signature of a moved item needs `pub(crate)` too (point 3). The two tests that read source files read all of `src`, so the new files are covered |
| 2026-12-24 | Ready for review | The three blocks are in `src/library_view.rs`; `main.rs` goes from 82,474 to 81,060 lines. Compared by script with the commit before: the test module is identical byte for byte, the moved lines differ only by `pub(crate)`, and the rest of `main.rs` only by its `use` lines and `mod library_view;`. Run: only `cargo clippy` for the Windows target (`-p rawstride --all-targets -- -D warnings`, no warnings from the code) and `rustfmt --check`, on Linux with stand-ins for the C libraries. No test was run and `check.ps1` was not, so there are no `Mode`, `PW_TESTDATA` and `Tested state` lines |
| 2026-12-24 | Done | Review: approved. The reviewer cut the blocks out of `main.rs` as it was with a script of their own and compared: the moved text is the same but for `pub(crate)` and line breaks, the test module byte for byte, and the rest of `main.rs` differs only in imports and the `mod` line. `check.ps1` on GitHub (Windows, run 51658918089) all OK: 5640 passed, 0 failed, 172 ignored, the same as L7's last run (51648865272).<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD f75234ee7fd4e9dc658f18d1f76aeed0706e5a11<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Not tried: the program on a screen. The owner looks at the library when L7 is hand-checked. Tasks stays in `main.rs` until then (ADR 0034) |
| 2026-12-26 | Done | The library looked at by the owner: approved |
