# T495. A write or "Open in" on a missing catalog image — Done

- **Why:** ADR 0030 K-Q76's second half and K-Q77 (2) (owner 2026-12-09). An image is also marked
  Missing when a rating, another write or "Open in {name}" fails because its file is gone. An image
  already marked Missing is refused at once, not written. T494 added the check (`missing_change`),
  each catalog tab's `missing` set and the mark.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/lib.rs` (exports only),
  `docs/test-inventory.md`.
- **Model:** Opus — six write paths and their answers in `main.rs`, and T494's check against the
  background index.
- **What:**
  1. **A failed write marks the image (`main.rs`).** In the loop over `take_written`'s answers
     (`main.rs` near 13204, where failed answers are passed over today), for each answer with
     `succeeded: false`:
     - first test the path with `symlink_metadata`. Only `NotFound` goes on, so a file that exists
       costs one `stat` and no folder listing. This also covers capture-time answers (`Unchanged`
       counts as not succeeded) at no further cost;
     - a path whose next write is still pending (`write_pending`) is skipped: the safe write
       renames the original away for a moment;
     - then, if some open catalog tab lists the path (`Tabs::matching_file`, as
       `note_catalog_write` does) and not every such tab has it marked, call T494's `mark_missing`
       with one volume cache for the whole `take_written` call. It marks every tab that lists the
       path and writes once.

     The write's own failure text in the status line and the Tasks list stays as it is.
  2. **An image already marked is refused (`main.rs`).** In a catalog tab, paths in the active
     tab's `missing` set are taken out of the targets before the write starts, at each of these six
     places:
     - `rate` (keys, menus, the right-click menu, the preview and the compare view);
     - `rotate` (also the thumbnail's turn buttons);
     - `rate_window` (the metadata window's star and label buttons and keys);
     - `write_window` (OK and Save and Next);
     - Apply to All Marked's `start_batch`;
     - the template batch's `start_template_batch`.

     `key_targets` itself is not changed: moves and "Open in" use it too. In `rate`, the marked
     paths are taken out at the top, before `before` is computed, so a marked image is not queued
     for the reject move. The metadata window's image is matched to the tab's entry with
     `Tabs::matching_file`. Moving and deleting are not refused here, since their own answers
     already say a file was not found. `restore_rating` (the undo of X) is not refused: it runs
     only after the file was moved back.

     **A file that came back.** Before a path is refused, its file is tested with one
     `symlink_metadata`. If the file is there, the path is taken out of every tab's `missing` set,
     and the write goes on as usual. The catalog clears its own mark at the next change check or
     after this write (K4).

     - **One image:** nothing changes, and the text `missing_refused_text(file)` is shown: "{file}
       is marked Missing: its file was not found."
     - **A batch with some marked images:** the other images are written, and the text
       `missing_skipped_text(count)` is shown: "1 image skipped: its file was not found." /
       "{count} images skipped: their files were not found." A label or reject key decides between
       setting and clearing from the images left. When every image is marked, nothing is written,
       and the same text is shown.
     - **Apply to All Marked and the template batch:** the marked images are left out of the plan
       before its confirmation, so "Apply to {n} Marked" counts only the images that will be
       written. When the metadata window's own image is marked, the whole Apply to All Marked is
       refused with `missing_refused_text`. `start_batch` always writes the window's image first,
       and `metadata.rs` is not changed in this task.
     - **Where the text goes:** in the metadata window, its own status line (`EditorStatus`);
       otherwise the main status line (`self.message`).
  3. **"Open in {name}" (`main.rs`, `follow_open`).** `follow_open` already leaves out every image
     that is not a file, puts `image_gone_text` in the Tasks list for each, and with none left
     shows `nothing_to_open_text` and starts nothing. All of that stays as it is. In addition, each
     image left out there that is listed in an open catalog tab is checked with `missing_change`
     and marked, as in point 1. Paths already in a `missing` set are left out the same way,
     without a new check. No new text.
  4. **Texts (`catalog_text.rs`, exported through `lib.rs`).** `missing_refused_text(file_name:
     &str)` and `missing_skipped_text(count: usize)`, each a whole sentence from one template, the
     plural inside the function (`docs/tasks/README.md` rule 13). The terms are already in the
     glossary.
  5. **A test hook for starting a program (`main.rs`).** `start_program` is called directly in
     `follow_open`. Add a test-only way to replace it in `main.rs` (for example a `#[cfg(test)]`
     field that records the request instead of starting a program). `external.rs` is not changed.
- **Tests to add (`main.rs`, through the shell as the K5 and T494 tests do, with the real ExifTool
  worker and skipped when it is not available, as those tests are; `catalog_text.rs` for the
  texts):**
  - a rating on an image deleted after the query, not yet marked: the write fails, the image is
    marked, and the catalog stores Missing;
  - the same while another catalog tab is active: the image is marked in the tab that lists it;
  - two catalog tabs listing the same deleted image, one marked already by T494 and one not: the
    failed write marks the other, and the hook counts one write in all;
  - a rating on a marked image: nothing is queued, and the status line shows the refusal;
  - a reject key on a marked image that was already rejected: nothing is queued, and no move is
    asked for;
  - a rating on a marked image whose file was put back: the mark is taken away, and the rating is
    written;
  - a star key on three images that are all selected, one of them marked Missing: two are
    written, and the status line shows "1 image skipped: its file was not found.";
  - Apply to All Marked with one of three marked images marked Missing: the confirmation counts
    two, and two are written; with the window's own image marked: refused, nothing written;
  - "Open in {name}" through the test hook, with one deleted and one present image: only the
    present image is passed, and the deleted one is marked;
  - a write that fails for another reason on an image that exists (a read-only file): no mark, and
    no folder listing;
  - a RAW file name (`.arw`) whose image file is deleted while its `.xmp` is left, rated in a
    folder tab: the write fails, and the sidecar's bytes are unchanged. If the write succeeds,
    stop and report it: do not change `rawstride-metadata`;
  - both texts, the plural forms included.
- **Not in this task:**
  - folder tabs (except the sidecar test above);
  - writes already queued or in flight when an image is marked: they are sent and fail with their
    own texts;
  - the batch summary of Apply to All Marked and of a template, which counts a missing image as a
    plain failure;
  - the Missing tab and its refusal of every write (K6c);
  - the Offline refusal "Volume not connected" (K6d);
  - Show in File Explorer on a missing image, which keeps its own text (`explorer_missing_text`).
- **Known limits, written in `known-limits.md` by the reviewer at Done:** a failed move or delete of
  a missing image does not mark it, and its row stays in the catalog; the batch summaries count a
  missing image as a plain failure; writes already queued or in flight when an image is marked are
  sent and fail with their own texts.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency. Do not change
  `rawstride-metadata`, `metadata.rs`, `ratings.rs` or `external.rs`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-09 | Blocked | Written from ADR 0030 K-Q76–K-Q77; waits for T494, the owner's approval of the text and the edge cases |
| 2026-12-09 | Blocked | Cold read: `lib.rs` added (the texts' exports) and `catalog_tab.rs` taken out; "Open in" already leaves out files not found, so point 3 now only adds the mark and no new text; the six places where a write starts named, `key_targets` left unchanged; Apply to All Marked and the template batch leave marked images out before the confirmation, and the whole batch is refused when the window's own image is marked (`start_batch` writes it first); a `stat` before `missing_change`, so capture-time answers and files that exist cost no folder listing; every open catalog tab that lists the path is marked, not only the active one; where the texts go (the metadata window's own status line); a test hook for `start_program` in `main.rs`; in-flight writes and the batch summaries named as not covered. The RAW-with-sidecar write fails at ExifTool's read before anything is written (read from the code, to be shown by the test) |
| 2026-12-09 | Blocked | Chain review (T494–T495): point 1 calls T494's `mark_missing` (every tab marked, one write) and skips a path whose write is pending; in `rate` the marked paths are taken out before `before`, so no reject move is asked for; the window's image matched with `matching_file`; a marked file that came back is unmarked and written, not refused; `restore_rating` not refused; three tests added (two tabs and one write, a rejected marked image, a file put back); the known limits to write at Done listed |
| 2026-12-09 | Open | T494 done. Note from its review: `mark_missing` (`main.rs`) returns `Option<bool>` (`None` while a write to the path is pending) and starts from the **active** tab: it returns `Some(false)` when the active tab does not list the path, and returns at once when the active tab already has it marked. A write answer can come after a switch of tabs, so point 1 widens it to start from any catalog tab that lists the path, within this task's `main.rs` |
| 2026-12-09 | Ready for review | Implemented all six write refusals and filtering before confirmation, mark propagation from failed writes and Open in, and verified the deleted RAW sidecar stays unchanged. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state at start:`; `Tested state: HEAD 0b2ddf9bee7b78c778a2382b8babfb520c8905dd`; `Tested state: files 8f3b40a4978071af4ea681291d94f126a3daa98691470bff0067cb902a8fa0f5`; `Tested state at end:`; `Tested state: HEAD 0b2ddf9bee7b78c778a2382b8babfb520c8905dd`; `Tested state: files 8f3b40a4978071af4ea681291d94f126a3daa98691470bff0067cb902a8fa0f5`; `Tested state: unchanged during the run`. |
| 2026-12-09 | Done | Review: the diff holds only the task's files and does every point. `mark_missing` now starts from every catalog tab that lists the path (the Open note); the thumbnail and preview checks call it only when the active tab is a catalog tab, so T494's behaviour is kept. The refusal is at the six named places through `filter_missing_targets` and `refuse_missing_window`; a file that came back is unmarked in every tab and written; "Open in" marks a left-out image not already marked; the start hook is `#[cfg(test)]` only. The twelve tests asked for are there (13 new tests, 3889 in all); the inactive-tab, two-tab and read-only tests use the test counters `catalog_missing_writes` and `catalog_missing_checks`. Not covered by a test, and not asked for: the refusal in `rotate`, `rate_window`, `write_window` and the template batch. A small cost, not a fault: when a file that exists cannot be read and several catalog tabs list it, `mark_missing` may run the check once per tab. The reviewer's `.\tools\check.ps1`: all OK, clippy without warnings, `Mode: ordinary`, `PW_TESTDATA: set`, HEAD 0b2ddf9, unchanged during the run. Leftovers: the task's three known limits written in `known-limits.md` (catalog, "Rating, moving and deleting in a catalog tab"); CHANGELOG (Added). K6a's tasks are done; its row in `plans/adr-0018-0025-steps.md` awaits the owner's hand check (K-Q77) |
| 2026-12-10 | Done | **K6a's hand check** (owner, 2026-12-10, K-Q77): OK, the points and results in ADR 0030 §5.7. No fault. Seen: images in a tab opened before the delete were marked "Missing" in that tab without F5 or a new search; if their thumbnails had been shown, that is sooner than the known limit "A deleted image keeps its picture" says. Not a fault; the limit is taken up at the backlog sort after K6a |
