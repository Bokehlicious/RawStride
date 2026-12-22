# T649. Delete Folder… in the menus, the window and the run — Done

- **Why:** ADR 0035 step FO5 (§2.10, FO-Q39–FO-Q54), the last task of `docs/tasks/plans/fo5-chain.md`.
  T646 looks at a folder and deletes it in the metadata worker, T647 makes the catalog forget it, T648
  decides what follows and has the texts. This task joins them in the shell.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `metadata.rs` (the
  worker's answer passed on; what is kept for the images), `shell.rs` and `shell_text.rs` (the menu
  item, no key), `folder_change.rs` (a running import's source), `folder_change_text.rs` and
  `folder_delete_text.rs` (texts), `lib.rs`; `docs/glossary.md`; `docs/test-inventory.md`.
- **Looks like:** the menu items as "Rename Folder…" (`folder_items`); the window as today's image
  delete (`draw_delete_window`): heading, lines, Delete and Cancel, Cancel the default.
- **What the user notices:** "Delete Folder…" wherever "Rename Folder…" is, greyed with the same
  reasons. A window counts first, with Delete greyed, then asks. After Delete the folder is in the
  Recycle Bin and gone from the tree, tabs, favourites, recent folders and the catalog, and the status
  line says so. A folder that cannot be deleted gives no question: the status line says why.
- **What:**
  1. **Before the question.** A folder a running import uses is refused (destination, backup and, for a
     delete only, source: is, holds or lies in it), compared by the path as written and by the resolved
     path, as `check_folder_cwd` does; a path that cannot be resolved is compared as written. The writes waiting for the folder are sent and
     answered first, so RawStride's own sidecars do not make the contents differ; then the look runs on
     a thread of its own. Cancel, Esc and closing the window stop it.
  2. **The question** has T648's lines in their order. While the window counts or asks it takes every
     key, as the image delete's does; Enter deletes only with Delete focused. While it waits for
     catalog work the rating keys work, as for a rename (FO-Q30); a sidecar written then makes the
     contents differ, and the question is asked again. The folder's images are not locked before the
     run starts.
  3. **After Delete,** the order a rename has (`folder_step`): the import asked again; the wait in the
     window, with Cancel, for catalog work on the disk; the waiting writes; the holds of every reader;
     the watches of the folder and those under it confirmed ended; the checks again; then the request,
     with the look the user answered to. One file operation at a time: an image move or delete, a
     folder change and this exclude each other. RawStride started inside the folder refuses it. A tab
     that reaches the folder by another spelling (a junction, a `subst` drive) has its watch ended too,
     or the delete is refused.
  4. **While it runs,** from the holds until everything has followed: writes, X, P, Delete and Ctrl+Z in
     the folder are refused as during a rename; no import starts that has the folder, one under it or
     one above it as destination, backup or source; no catalog work starts on a catalog folder that
     is, holds or lies in it, and what was asked for is remembered and started afterwards.
     **Closing RawStride** waits from when the request is sent until everything has followed, and says
     why (FO-Q51); before that, closing drops the delete.
     RawStride then closes by itself only when the folder is gone and every part has followed;
     otherwise the close is dropped and the message or the question is shown (FO-Q54).
     It holds also for a minimised window, where eframe calls only `App::logic` and closes unless
     `CancelClose` is sent there: the run goes on and the close is held back there too. A catalog
     change already sent is waited for; one that waits for a closed catalog is not, and is lost at
     exit, as a rename's is.
  5. **The answer:**
     - *gone:* point 6;
     - *differs:* the holds end, the watches start again, the new contents are shown with the line that
       they changed, and the question is asked again, Cancel the default (FO-Q46);
     - *refused, or still there whole:* the holds end, the watches start again, nothing kept is changed;
     - *still there in part:* only what is gone is forgotten: the tabs on the folder and under it are
       listed again, a tab on a subfolder that is gone is closed, and the catalog folders it lies in or
       holds are checked with their subfolders. Favourites, recent folders and undo steps stay;
     - *not known:* nothing kept is changed, and the user is told;
     - *no answer, because the worker stopped:* always as "not known" (FO-Q53); the disk is not asked.
     Every failure is in the status line and in the Tasks error list.
  6. **After "gone",** each part done even if another fails: T648's `folder_deleted` for the tabs (held
     answers for the ids it gives thrown away), favourites, recent folders and undo steps; ratings,
     metadata, capture times and waiting reads of every image in the folder, which are thrown away also
     when they come later; the list of favourites saved; the tree read again; the catalog. The import's
     destination, backup folder and template file keep their paths (FO-Q48).
  7. **The catalog.** The folder's place is read before the request, while the folder exists. The catalog
     compares letter case and says nothing when no row matches, so its own spelling of its folders and
     catalog folders is looked up without regard to case when the change is sent (for a closed catalog,
     when it opens), and a change is sent for each spelling found. `RemoveFolder` is sent; its catalog folders
     are forgotten by the index first (`forget_root`), so nothing is read into them, and the import's
     list of catalog folders and the library follow. With the catalog closed the change waits, and is
     dropped if the folder exists again when the catalog opens.
  8. **Texts** still missing (`README.md` rule 13): a command refused while a folder is being deleted, a
     reader or a watch that does not end, RawStride started inside the folder, a catalog change that
     failed. The rename's say "renamed or moved" and are not used for a delete.
- **What must never happen:** a request without the user's Delete on the contents shown; a request
  after a refused check, a hold or watch that did not end, or Cancel; anything kept forgotten when the
  folder is not known to be gone; a hold or a missing watch left behind after any end.
- **Tests to add,** through the menu, the window and the frames, each on folders the test makes. **No
  test may reach the Recycle Bin:** in test builds the delete's request goes to a recorder, never to
  the worker, and the test gives the answer, or a stopped worker; for "gone" it removes its own folder
  first. The look's answer comes through a channel the test can hold back. The stand-in of ADR 0018
  §2.6 is not extended.
  - the item in every menu, greyed with each reason; counting with Delete greyed; Enter without Delete
    focused, Esc and Cancel send nothing; Delete sends one request, with the look shown;
  - each refusal and wait of points 1 and 3, before the question and again before the request;
  - a rating waiting when the item is chosen, and one given during the wait for catalog work;
  - an import's folder reached by another spelling;
  - every answer of point 5, the holds ended and the watches back after each; "differs" twice;
  - after "gone": the preview and the compare open on an image in the folder, a tab in the hidden set,
    the folder's tab the last one, a read that comes late, a favourite and an undo step;
  - catalog work and an import asked for during the run; the catalog closed, with the folder gone and
    with it back when the catalog opens; the folder's name in another letter case;
  - closing before the request and after it, also minimised; after it, with each answer.
    No test waits by sleeping (`docs/TESTING.md` §4.8).
- **Not in this task:** undo of a delete (FO-Q41), a key, more than one folder. Rename and move keep
  their behaviour; a running import's source does not refuse them.
- **Rules:** `AGENTS.md` §3 and §5; `README.md` rules 13 and 14; no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file. Then an independent code review of the chain and the owner's hand check.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (ADR 0035 FO5, chain task 5). Waits for its cold read |
| 2026-12-22 | Blocked | Cold read (a fresh agent). Written in: no test may reach the Recycle Bin; closing a minimised window held back; an import's folders compared resolved too; a closed catalog's change does not hold closing; the keys in each stage of the window; the catalog's spelling looked up when the change is sent. Waits for the owner: what a stopped worker means (the rule for "gone" is private in `rawstride-metadata`, so point 5 stops at the named files), and what a held-back close does when the delete does not end in "gone" |
| 2026-12-22 | Open | The owner decided both (FO-Q53, FO-Q54, ADR 0035): a stopped worker is "not known"; a held-back close closes only after "gone" with everything followed. Written into points 4 and 5 |
| 2026-12-22 | Ready for review | All eight points and their tests: the item in every menu, the window, the run, the answers, and what follows a deleted folder in the shell and the catalog. 36 new tests; no test sends a request to the Recycle Bin. The two lists of every menu item and key in `shell_text.rs` have the new item. Not tried by hand. `check.ps1` all OK: 5155 passed, 0 failed, 169 ignored. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD dac77dab9fa31473bed92b96a2f481ea450eafe8. Tested state: files f2fc608315c58764145ebbf5ca30b14d5f6fb652acce66a14ef7f0a01056a02f. Tested state: unchanged during the run |
| 2026-12-22 | Open | Review: `check.ps1` all OK on the same tested state (5155 passed, 0 failed, 169 ignored; no warnings). Independent code review of T645–T649 (a fresh agent), its findings checked by the reviewer. **Sent back; the uncommitted work stays and three things are left:** (1) **The wrong folder.** `open_folder_delete` calls `folder_spelling`, which makes the path absolute, and Windows then drops a dot or a space at the end of a name (checked: `D:\Photos\Sommar.` and `D:\Photos.\Sommar` both become `D:\Photos\Sommar`). With `Sommar` and `Sommar.` side by side, Delete Folder… on `Sommar.` asks about `Sommar` and deletes it. The path as the user chose it is to be refused with the text of `Reason::InvalidPath` before it is made absolute (the chain review's point under T646), also when the dot or the space is on a folder above. `folder_delete.rs` and `recycle.rs` in `rawstride-metadata` may be changed only to let the shell use T646's rule. Test: both folders side by side, from a library menu; no window opens, the text is shown, nothing is counted or sent. (2) **A waiting catalog change and a disk that is not connected.** `catalog_opened` sends the removal when `try_exists` gives `Ok(false)`, which a missing drive gives too, so a folder that was restored loses its catalog rows. It is sent only when the folder is known to be gone: its parent can be read and does not hold it; otherwise it is dropped. Test: the parent missing too. (3) **A false "not found".** When the catalog is turned on in Settings, `save_catalog_page` starts the index on every catalog folder in its list, also one whose waiting removal `catalog_opened` has just sent. Test: no such line in the Tasks error list. Not a fault: the review suspected that a `subst` drive gives the catalog a wrong place; on Windows 11 10.0.26300 `GetVolumePathNameW` gives `Z:\2024\` for folders below such a drive, so `catalog_place` refuses the path and only the resolved place is used |
| 2026-12-22 | Ready for review | The review's three points. (1) `open_folder_delete` asks T646's `is_plain_path` (now public in `recycle.rs`, otherwise unchanged) before the path is made absolute, and refuses with the text of `Reason::InvalidPath`; `.` and `..` in a path are still allowed. (2) `catalog_opened` sends a waiting removal only when the parent can be read and does not hold the folder; the parent must also be on the volume the folder was on, so another disk on the same letter does not count. (3) `save_catalog_page` does not index a stored catalog folder whose removal has just been sent. 4 new tests; the three for these points were seen to fail without their fix. Not tried by hand. `check.ps1` all OK: 5159 passed, 0 failed, 169 ignored. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD dac77dab9fa31473bed92b96a2f481ea450eafe8. Tested state: files 8158884199f63c2f5f66136b9a69b4e3ec6719c547a2106e27a839ae834d29fd. Tested state: unchanged during the run |
| 2026-12-22 | Done | Review: approved. The three points sent back are done, each with a test. The reviewer's `check.ps1` all OK (5159 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings. Files outside the list: `recycle.rs` in `rawstride-metadata`, allowed by the review's row, only makes `is_plain_path` public. The owner's decisions (FO-Q39–FO-Q54) are in ADR 0035. Left: Rename Folder… and Move Folder To… take a name ending in a dot or a space for its neighbour's, as the delete did (`known-limits.md`, "Renaming and moving folders"). Theoretical, stay here: the catalog's summary is read on the UI thread once after a delete, and a tab on a network drive that does not answer is resolved there when the delete starts (neither measured). CHANGELOG: Added. Waits for the owner's hand check (FO5) |
