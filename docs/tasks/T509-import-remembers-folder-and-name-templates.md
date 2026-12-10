# T509. Import: the Folder Template and the file-name template are remembered — Open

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
