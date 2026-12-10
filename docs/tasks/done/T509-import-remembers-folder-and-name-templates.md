# T509. Import: the Folder Template and the file-name template are remembered — Done

- **Why:** The owner found that the import dialog's Folder Template is back at its default after
  the program is restarted; only "Copy new images only" and the metadata template are kept in the
  settings file (`main.rs` `close_import`, startup `last_form`). Owner, 2026-12-10 (ADR 0010 §3.1
  Settings): the Folder Template and the file-name template are remembered too.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/settings.rs`,
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, two code files named, the pattern exists (`import_template`), no
  design choice left.
- **What:**
  1. `settings.rs`: two new `ShellSettings` fields, `import_folder: String` and
     `import_name: String`, with keys `import_folder` and `import_name`, defaults equal to
     `ImportForm::default()`'s `folder` and `name` (`{year}/{date} {job}` and `{name}`).
  2. Reading: the value is taken as it is, after the file's usual trim (`settings.rs` trims each
     line and value, so spaces at either end are not kept; that is accepted). A missing line gives
     the default and no problem. An empty value is kept empty, no problem: an empty template is
     valid (`Template::parse("")`), and the dialog shows what the user last left there. The value
     is not checked as a template: one that does not parse is read back with no problem and shown
     in the dialog with its usual field error.
  3. Writing: both lines are always written by `shell_lines`, just **before** the
     `import_incremental` line (so the tests that check the text after `import_incremental` stay
     as they are).
  4. `main.rs`: `close_import` stores `last_form.folder` and `last_form.name` in the settings, as
     it does `incremental` and `template`; `on_exit` stores the open dialog's `folder` and `name`
     the same way it does `incremental` and `template` (quit with the dialog open, also while an
     import runs); the startup `last_form` takes them from the settings.
- **Tests to add** (`settings.rs`): default values; written and read back (one with a space and a
  `/` inside, one that does not parse, e.g. `{invalid}`, read back with no problem); a file without
  the lines gives the defaults and no problem; an empty value is read back empty.
- **Existing tests extended (allowed, not a rewrite under rule 5):** the expected text of
  `saved_file_has_the_comment_line_and_every_key` gains the two new lines in their place, and
  `changed_shell()` gains the two fields with non-default values. Nothing else in them changes.
- **Not in this task:** the source, destination, backup folder, job, first number and Eject stay
  session-only.
- **Rules:** `README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added. Cold read: added `on_exit` (quit with the dialog open) to point 4; an empty value kept empty (a valid template, owner's "the last change"); trimmed ends accepted; the new lines placed before `import_incremental`; the two existing tests that must be extended named. |
| 2026-12-10 | Ready for review | Remembered the folder and file-name templates on dialog close and exit; restored them at startup. Four new settings tests passed. Ordinary check all OK (3982 passed, 138 ignored). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 1f9af0e280777102c2f53798f9049fa6c6474a9e`<br>`Tested state: files 8c81cccd86fff0713968c3929e2439fb917722380f9293aa451006e4ee4d227d`<br>`Tested state at end:`<br>`Tested state: HEAD 1f9af0e280777102c2f53798f9049fa6c6474a9e`<br>`Tested state: files 8c81cccd86fff0713968c3929e2439fb917722380f9293aa451006e4ee4d227d`<br>`Tested state: unchanged during the run` |
| 2026-12-10 | Ready for review | Review: points 1–4 as written (the two lines before `import_incremental`; read as they are, an empty value kept; `close_import`, `on_exit` and the startup `last_form`); the four tests and the two extended ones as the task says (`{invalid}` fails `Template::parse`: unknown variable). The agent's inventory note put T509's settings tests among those needing a drive with a volume key; corrected by the reviewer. `.\tools\check.ps1` by the reviewer, all OK: 3982 passed, 138 ignored, no clippy warnings (same tested state as the agent's run, `files 8c81cccd…`) |
| 2026-12-10 | Done | Committed. The owner's decision is in ADR 0010 §3.1 and Q5. `CHANGELOG.md`: one line under Changed. Leftovers: none (trimmed ends were accepted in the task's own text) |
