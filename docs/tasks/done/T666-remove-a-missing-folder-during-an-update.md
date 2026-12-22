# T666. A missing folder can be removed from the catalog while the catalog is being updated — Done

- **Why:** the owner's hand check of T663 (2026-12-22): Remove from Catalog… on a folder that is not
  found was greyed. The catalog is checked at every start (`poll_catalog` in `main.rs`), and T663
  greys the item while that runs or is paused. That is just when the user wants to tidy up.
- **What the user notices:** the item can be chosen while the catalog is being updated, and while the
  update is paused. The question and the result are as today, and the folder leaves the Catalog section
  at once; the update goes on.
- **What must never happen:** what T663 says: a file or folder on a disk is touched, or a folder that
  exists, or cannot be known to be gone, leaves the catalog. The update must not put the removed
  images back, stop, or report an error because of a removal that succeeds. A removal whose write
  fails is handled as today, as any failed write to the catalog.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`; `docs/test-inventory.md`.
- **What:**
  1. `remove_folder_blocked` no longer asks whether the catalog's index is running. Everything else
     that holds the item back stays: Locate Folder…, This Volume Moved to…, a folder's change on its
     way to the catalog, images or a folder being moved, renamed or deleted, and a count or a removal
     of this kind already under way.
  2. The check that the folder is gone (`known_missing_folder`), before the question and again at
     Remove, stays as it is.
  3. **Why this is safe** (the reviewer's reading; confirm it before the change, and stop and report if
     it is wrong). The index and the removal write through the same writer, in order. An image is
     stored only if its file is on the disk, unchanged, when its batch is handed over
     (`local_stamp` in `catalog_index.rs`), so a batch handed over before the removal is removed with
     the folder, and none for the missing folder comes after it. The index's other changes (missing,
     links, preserved name, thumbnail, last import) do nothing for an image the catalog does not hold
     (`writer.rs` in `rawstride-catalog`). Remove from Catalog… in the Missing tab already works during
     an update.
- **Tests:** `the_item_is_greyed_and_remove_refuses_while_the_catalog_is_updated` says the opposite for
  the update and the pause; those parts are replaced by the first two below, its other parts stay. Each
  waits for the write's or the update's own answer (`docs/TESTING.md` §4.8).
  - the item is chosen and Remove confirmed while the update waits in the read of an image in another
    folder, and once while it is paused: the folder's images are gone from the catalog before the
    update goes on, its neighbour's are left, and the update then ends without an error;
  - the update has begun to read an image in the folder, the folder is deleted from the disk and
    removed from the catalog, and the read then answers: when the update has ended, the catalog holds
    no image of the folder. `block_update` only waits for some read to begin, and the first is in
    `Photos`, whose `image.jpg` the catalog does not have: run one whole update first, or let the
    test's reader say which file it was asked for, so the wait is for an image in the folder;
  - the update starts while the window is open: Remove removes;
  - the folder is made again on the disk while the window is open during an update: nothing is
    removed, with T663's text.
  The helper `remove` checks that no update runs; it may be split for these tests, and keeps that
  check for the tests that use it today.
- **Not in this task:** Locate Folder… and This Volume Moved to… during an update (K-Q114); a removal
  that waits for something.
- **Rules:** `AGENTS.md` §3 and §5; no new text, no schema change, no new dependency. Not at the same
  time as T665, which changes the same tests' fixtures.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (the owner's hand check of T663). The owner asked for a task where the removal waits for the update; the code shows that it need not wait, so the task removes at once. Waits for its cold read and the owner's yes to that |
| 2026-12-22 | Blocked | Cold read (a fresh agent): point 3 holds; no order of events was found that puts removed images back. Written in: a removal whose write fails; how the second test waits for the right image; the helper `remove`. Accepted: a folder that is removed and comes back during the same update gets its images back in the catalog at the next check, without their place in Last Import. Waits only for the owner's yes to removing at once |
| 2026-12-22 | Open | The owner's yes: the folder is removed at once (ADR 0030 K-Q178) |
| 2026-12-22 | Ready for review | Point 3 confirmed in the code before the change. `remove_folder_blocked` no longer asks whether the index is running; four new tests; the old test keeps its other parts, now named `the_item_is_greyed_and_remove_refuses_during_another_change`, and its refusal at Remove is checked with a catalog folder being located. `check.ps1`: all OK, 5182 passed, 0 failed, 169 ignored, no clippy warnings. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD 5acd4e042a35802627a2d54fc5520622afa4326c, files 9ee66edc489dd88a31ecffd4f792384fe94895cd3f71ae03f1e9a4fcd36c9f18, unchanged during the run |
| 2026-12-22 | Done | Review: approved. The diff read against every point and test, and point 3 read again in the code; no file outside the list; no independent code review (one crate, no safe write). The reviewer's first `check.ps1` failed on one test this task does not touch, `after_gone_the_preview_and_the_compare_close_and_the_next_tab_is_loaded` (T649): "used by another process" when the test removes its folder. The rerun on the same code: all OK, 5182 passed, 0 failed, 169 ignored, no code warnings; `Tested state` in both as in the row above. That test is now in `known-limits.md`, "Tests that fail now and then". The cost of K-Q178 is in `known-limits-accepted.md`. No line in `CHANGELOG.md`: the feature is unreleased, and its line there still holds. Waits for the owner's hand check, with T663 |
