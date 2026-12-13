# T550. The position's lines in the metadata window — Done

- **Why:** ADR 0028 L1-Q1, L1-Q4, L1-Q6, L1-Q8, L1-Q10, L1-Q11 (ADR 0028 §2.3 lifts ADR 0017
  §2.3.1's "read-only until the GPS ADR"). Two lines under Location Created: the coordinates, and
  the altitude in metres. Today the window shows no position: it lies hidden in the first entry
  of Location Created (`ListEntry::base`); an image with only a position shows an empty place
  entry; and Remove on the first entry takes the position away with the place.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/editor.rs`,
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/lib.rs` (the `allow(dead_code)` of T549
  removed), `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — the window's form, its edits for the safe write, and copy and paste.
- **Looks like:** the window's single-line text fields (City, Country …), drawn with
  `with_field_border` as `draw_window_field` draws them, with their label and field error.
- **What:** (find functions by name; line numbers move). "The position" is T546's
  `Metadata::position()`; the parse and display functions are T549's (`position_text.rs`).
  1. **The form's state (`editor.rs`).** `EditorForm` gets the position's state: the start texts
     of the two lines, the exact texts behind them (T546's `Position`, with its source), and the
     two lines' current texts. `from_read` fills it from `read.reconciled.metadata.position()`;
     `empty()` (the template window's form) has none. The two lines are **not** `EditorField`s
     (that would change `editor_layout.rs` and `EditorField::ALL`): they have their own error
     path, as the lists have (`list_error`, `has_list_error`, `lists_with_errors`), and
     `edits()`, `batch_edits()` and the "not saved" texts name them through it.
  2. **The position-only entry.** When the first entry of Location Created holds only position
     fields, `from_read` leaves it out of the form's entries **and** out of the list's start
     value in the form, so an untouched list is still no change and no empty place is shown;
     the indices of the drawn entries, Remove and Add Location then need no special case.
  3. **Location Created's edit keeps the position (L1-Q10).** Whenever the window's image gets a
     `Set` or `Clear` of Location Created, the position fields of the first entry of the list as
     read (`list_start`'s read value, before point 2's leaving out) go into the first entry of the
     new list, replacing that entry's own position fields, or into an entry of their own when the
     list is empty, so Remove of the first entry no longer takes the position away. Not when the
     position's source is `Camera`: then the position fields are taken **out** of the new list's
     first entry (they came from the camera through `ListEntry::base` or a paste), so the camera's
     position is not written to XMP by a place edit; it is read again from the camera (L1-Q4, as
     T547 point 5 for the other images). Use or extend `put_location_position`; it must not
     leave two of the same field in an entry. The test
     `apply_to_all_marked_counts_location_created_without_places_as_emptied` changes with
     L1-Q10: the window's image gets a `Set` with an entry holding only the latitude instead of
     a `Clear`, and the other images an `Edit::Locations` with that entry, which `Edit::Locations`
     reduces to the same result as no entries (T544); the confirmation lines stay. Change those
     assertions and say so in the report, old against new.
  4. **The lines (`main.rs`).** "Position" (both coordinates on one line) and "Altitude" (metres)
     are drawn in the metadata window only, after Location Created's entries and their button
     row, before Location Shown: in `draw_structure_list` (the window's wrapper), never in
     `draw_structure_list_body`, which the template window uses too (L1-Q6). They are shown and
     hidden with Location Created's item of the layout
     (`layout.is_shown(EditorItem::List(LOCATION_CREATED))`). Their labels, hover texts and field
     errors are made in `editor.rs` (`EditorText`) and entered in `docs/glossary.md`. They are
     not property names (one line stands for two fields), so they are not taken from
     `property_label`. The names are "Position" and "Altitude" (ADR 0028 L1-Q12). Location Shown
     gets no such lines.
  5. **Start texts:** `coordinates_text` and `altitude_text` of the position, any source; empty
     without one. The camera's position is shown as the image's (L1-Q4).
  6. **Errors:** `parse_coordinates`'s and `parse_altitude`'s errors are the line's error, shown
     under it as the other fields' errors are; Save and Apply to All Marked are refused while one
     is shown. An altitude with empty coordinates is the altitude line's error (L1-Q11). The
     lines' errors do not refuse Save as Template, which never takes the position. When Location
     Created is read-only (`list_read_only`, for example while an open conflict on it is not
     decided), the two lines are read-only too.
  7. **The edit.** `edits()` (the window's own image) ends with T547's `Edit::Position`
     (`keep_other: false`) only when a line's text, trimmed, differs from its start text; after
     every Location Created edit. It is added in `edits()` itself, not in `list_edits_at`, so
     `batch_lists` never passes it to the other images. Coordinates whose text is unchanged are
     sent as the exact texts, not re-parsed from the rounded display, also when only the
     altitude changed; an unchanged altitude is sent as its exact text. Empty coordinates send
     `position: None` (the altitude goes with them, L1-Q11). A line set back to its start text is
     no change. The unsaved question (`has_unsaved_edits` uses `edits()`) then counts a changed
     line by itself.
  8. **Copy All Fields and Paste All Fields (L1-Q8).** `copy_shown` copies the two lines' texts
     (and the exact texts behind them when unchanged), counted as one field in
     `CopiedFields::count`, when Location Created's item is shown. `paste_shown` puts them in only
     when the target's two lines are both empty as they are shown now; otherwise the target keeps
     its own. The hidden position in the copied entries of Location Created stays left out (T544,
     T545).
  9. **Apply to All Marked** never sends the position to the other images in this task: it is not
     in `BatchEdits::others` (T552 adds it), and a change of only the position does not enable the
     button (`apply_allowed`). The window's own image gets it as in point 7, and the confirmation
     says so: the position counts as one changed field (`BatchEdits::field_count`) and is named on
     the "Changed:" line, or the "Emptied:" line when emptied, with the coordinates line's name;
     this replaces the arm T547 gave `lists()`.
  10. **Save as Template** never takes the position (L1-Q6): `window_template_values` and
      `template_form.rs` filter Location Created on `LOCATION_FIELDS`, so nothing changes there;
      add the test below. With point 2, an image whose first entry was position-only now gives
      the template the first place entry; say so in the report.
- **Tests to add:** in `editor.rs`, with metadata built by T546's `Metadata::insert_position`:
  start texts for each source and none; a position-only first entry is not shown, is no change
  untouched, and is kept by a place added after it; each error and the altitude without
  coordinates; no edit when nothing changed, when a line is set back, or when the rounded text is
  left; only the altitude changed keeps the exact coordinates; emptied coordinates send `None`;
  `Edit::Position` comes last and never in `others`; Remove of the first entry keeps the
  position with sources `Xmp` and `LocationCreated`; with `Camera` a place edit writes no
  position; no duplicate position field; the lines read-only with Location Created; copy counts
  one field, paste fills only empty lines, and pasting places into an image whose first entry is
  position-only keeps its position; Apply to All Marked is not enabled by a position change
  alone, and with a city changed too the confirmation names the position for the window's
  image; Save as Template has no position; the unsaved question after a changed
  line. In `main.rs`, with `measured()` (T395) around `draw_structure_list`: the two lines come
  after Location Created's button row; and `draw_structure_list_body` alone (the template
  window) draws no position line.
- **Not in this task:** the other marked images (T552); the inspector's Location section (L4);
  the map (L3, L5).
- **Rules:** `AGENTS.md`; `README.md` rules 13 and 14.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (waits for T549) |
| 2026-12-13 | Blocked | Cold read: the lines get their own error path, not `EditorField`s (layout untouched); the position-only entry is left out of the form's entries and start value; Remove goes through `remove_entry`, so the rule is on every Location Created edit; the camera's position is not put back; no duplicate fields; `Edit::Position` added in `edits()`, not `list_edits_at`; the lines drawn in `draw_structure_list` only (the template window shares the body); the named test's both assertions; tests through `insert_position` and `measured()`; the label names wait for the owner |
| 2026-12-13 | Open | T549 is done; the cold read and the chain review (T546's log) are done |
| 2026-12-13 | Ready for review | Added Position and Altitude to the metadata window and 14 regression tests. All seven checks passed, with 4324 tests passed, 141 ignored and 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d8ffaeace0794a05e806461761c8b114bca99e88<br>Tested state: files 4708cf1d6b14b0123b4f240f85e335d8d5e91bb0988c59766974965de1add2ad<br>Tested state at end:<br>Tested state: HEAD d8ffaeace0794a05e806461761c8b114bca99e88<br>Tested state: files 4708cf1d6b14b0123b4f240f85e335d8d5e91bb0988c59766974965de1add2ad<br>Tested state: unchanged during the run |
| 2026-12-13 | Done | Review: points 1–10 and every test of "Tests to add" are there (11 new tests in `editor.rs`, 3 in `main.rs`). The lines are drawn as `draw_window_field` draws a single-line field (bold label with hover text, `with_field_border`, error under it, a plain label when read-only), only in `draw_structure_list`. `Edit::Position` comes last in `edits()` and overrides the position the Location Created `Set` keeps; `apply_position` writes both Location Created and `exif:GPS*`. The named test changed as point 3 says: the window's image gets a `Set` with an entry holding only the latitude instead of `Clear`; `others` and the confirmation lines unchanged. The error texts and hover texts are the agent's wording (no ADR text), entered in `docs/glossary.md`. Noted, theoretical, kept here: after choosing a side of an open Location Created conflict, the kept position is the reconciled read's first entry's, not the chosen side's. The reviewer's `.\tools\check.ps1` on the same files (`4708cf1d…`): all OK, 4324 passed, 0 failed, 141 ignored, no clippy warnings. No ignored run: the task names none. No extra code review: one crate, six files. One line in `CHANGELOG.md`. T551 set Open. No leftovers |
