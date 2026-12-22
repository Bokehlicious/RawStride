# ADR 0035 FO5: the chain

Deleting a folder to the Recycle Bin (ADR 0035 §2.10, FO-Q39–FO-Q52; the owner, 2026-12-22). One
step with one hand check: the user notices one thing, Delete Folder…. Written by the reviewer,
2026-12-22.

Built on: the Recycle Bin and its checks (`rawstride-metadata`'s `recycle`: `check_group`,
`delete_group`, the drive decision); a folder's checks (`folder::check`: a link, a drive's root, a
card); FO4a's run in `main.rs` (`FolderRun`, `folder_checks`, the readers' holds, the watches) and
its plain-Rust parts (`folder_change.rs`, `UndoMoves`); the catalog's `RemoveRoot`.

No task number is given until the task before it is Done (`reviewing.md` §6 point 5).

**Approved by the owner, 2026-12-22,** with three additions (FO-Q46–FO-Q48).

**Chain review (2026-12-22, a fresh agent; the reviewer checked the cited code its findings rest
on):** the order holds. Its findings are written below as requirements ("Chain review:") of the
task they concern. The owner decided its three questions the same day (FO-Q49–FO-Q51).

## The tasks

1. **T645. How Windows treats a whole folder: a trial** (`rawstride-metadata`, ignored tests on own
   folders; no production code). The user notices nothing. It comes first because its result is not
   known and task 2 is written after it (FO-Q45). One call on a folder, with the flags `recycle`
   uses, answers:
   - whether the folder goes whole or in part when a file deep inside it is open in another
     program (a file the user may not delete is not tried: it would change permissions);
   - Chain review: the same when no file is open but a subfolder is held, as a watch holds it (list
     access, all sharing) and as a program's working folder; which check finds this beforehand;
   - Chain review: whether `FOF_WANTNUKEWARNING` makes the call fail instead of deleting
     permanently, and whether Windows then shows a window of its own (if so, the owner's question:
     ADR 0018 §2.3 says Windows shows none);
   - whether a junction or folder link inside goes as a link, its target untouched;
   - whether hidden and read-only files go along without a question, and whether the folder
     comes back whole with "Restore" (the owner, by hand).

   Chain review: every trial shows that the contents are **in the Recycle Bin**, not only that the
   path is gone. A path too long is tried only to see what `FOF_WANTNUKEWARNING` does; a folder too
   large for the bin is not tried. FO-Q42 refuses both before the call.

   The tests use the real Recycle Bin, so they are `#[ignore]` (ADR 0018 B-Q15) and run by hand.
   Protects the files: only folders the test made itself, never a path from the user. A result that
   breaks FO-Q40 or FO-Q42 goes to the owner before task 2 is written.
   **T645 showed (2026-12-22, Windows 11 10.0.26300, one run per case; its log has the details):**
   - the folder went whole, or nothing in it went, in every trial; the order "check first, then one
     call" stands, and a partial delete is still handled, since one run each proves no rule;
   - an open file, a watched subfolder and a program's working folder each stop the call, with
     nothing gone. All three are found beforehand: each file opened for reading and each subfolder
     for listing, without sharing, one handle at a time, closed before the call;
   - a junction goes as a link, its target untouched; hidden and read-only files go along without a
     question and come back with "Restore"; no window was seen;
   - a path of 260 units or more inside the folder went into the bin with its contents. FO-Q42 still
     refuses it; restoring one was not tried;
   - not answered: what `FOF_WANTNUKEWARNING` does when Windows would delete for good. Task 2 does
     not rely on it: its own checks are what keeps a delete from being permanent.
2. **T646. The folder's contents, the checks and the delete** (`rawstride-metadata`: `recycle.rs` or a
   module beside it, `worker.rs`). The user notices nothing yet. Two parts:
   - *The look before the question:* the number of images, other files and subfolders, the total
     size and some of the other files' names, hidden files counted (FO-Q40), and the refusals of
     FO-Q42 and FO-Q43. It runs off the UI thread, does not hold back a rating or a metadata write
     while a large folder is counted, and ends when the user cancels. A folder it cannot read
     inside is a refusal, not a lower count.
   - *The delete:* a request to the metadata worker, run after every write already sent. All
     checks are made again right before the one Windows call, now also that no file is open in
     another program.

   Protects the files: nothing is deleted when any check fails; never a permanent delete; links are
   counted as links and never entered. If the contents differ from what the question showed,
   nothing is deleted and the new contents are shown for a new answer. After a failure in Windows'
   own call the answer says what is left. FO-Q43 refuses a protected folder, a folder **holding**
   one (`C:\Users`, or a folder with a relocated Pictures inside), and one inside Windows, the
   program folders or RawStride's data folder; the folder RawStride itself runs from counts as a
   program folder. The protected places are asked from Windows, not built from names, and one that
   cannot be found out refuses the delete.
   - Chain review: a folder holding a file that is only in the cloud is refused with its own sentence
     (FO-Q49); this is read from the file's attributes, without downloading it.
   - Chain review: the last check covers every subfolder as well as every file, in the way task 1
     showed to work.
   - Chain review: "gone" counts only when the parent folder can be read, on the same volume, and no
     longer lists the name; otherwise the answer is "unknown". Today `recycle`'s `is_gone` takes any
     "not found", which an unplugged disk gives too.
   - Chain review: "differ" compares each relative path with its kind, size and write time, not only
     the totals.
   - Chain review: the protected places are asked for without Windows checking that they exist
     (`KF_FLAG_DONT_VERIFY`), so a Pictures folder on a disk not connected does not block every
     delete; both the path given and its resolved form are compared.
   - Chain review: `folder::check` takes a rename or a move and tests the new name; the source's own
     checks (a link, a root, a card, not a folder) are split out for the delete. A folder whose name
     ends in a dot or a space is refused before its path is made absolute, which could name another
     folder.
   - Chain review: the shell's tests of a successful delete use made-up worker answers; the stand-in
     for the Recycle Bin (ADR 0018 §2.6) is not extended to folders.
   - Chain review: `SHGetKnownFolderPath` is in the `Win32_UI_Shell` feature already used;
     `CoTaskMemFree`, which frees its answer, is in `Win32_System_Com`, not used today. T646 uses
     `SHGetFolderPathW` instead, which needs neither, so no new feature is asked for.
3. **T647. The catalog forgets a deleted folder** (`rawstride-catalog`). The user notices nothing yet. In
   one transaction: the rows of the folder and every folder under it are removed, not marked
   Missing (as K-Q47 for images), with their search rows and thumbnails, and every catalog folder
   that is the folder or lies under it leaves the list (FO-Q44). A catalog folder above it stays.
   Today `RemoveRoot` takes only a whole catalog folder. Protects the user's catalog: a folder with
   a longer name beside it (`Sommar 2`) keeps its rows; a failure leaves the catalog as it was. No
   schema change.
   - Chain review: a volume left without catalog folders is removed too, as `RemoveRoot` does.
4. **T648. What follows a deleted folder, and the texts, in plain Rust** (`moves.rs`, `tabs.rs`, the
   favourites and recent folders, a text module of its own, the glossary). The user notices
   nothing yet. For everything at or under the folder:
   - folder tabs, and catalog tabs opened on it, are closed in both modes' tabs; in the other
     catalog tabs (All Photos, a month) its images leave, the current image becomes the following
     one, and an answer read before the delete is thrown away;
   - favourites and recent folders are removed;
   - undo steps are dropped where the folder holds the file or folder now, or the place it would
     go back to (FO-Q41); today `forget_deleted` leaves folder steps alone;
   - ratings, metadata and waiting reads of its images are forgotten (moved to task 5 when T648 was
     written: `metadata.rs` belongs to the program itself, where code without a caller gives a
     warning).

   The import's destination, backup folder and template file keep their paths, so they work again
   after a restore. The texts: the question with singular and plural, one sentence per refusal, the
   waiting line, the result. Protects the user's work: only paths at or under the folder are
   touched, compared as Windows compares them.
5. **Delete Folder… in the menus, the window and the run** (`main.rs`, `shell.rs`,
   `shell_text.rs`). The user notices: "Delete Folder…" in every place Rename Folder… is, without
   a key (FO-Q39); a window that counts first, with Delete greyed meanwhile, then asks, with the
   folder's full path under the question (FO-Q52), Cancel the default; the folder gone from everything in §2.10; the result in the status line, a failure also
   in the Tasks error list. A folder that cannot be deleted opens no question; the reason is said.
   Looks like: the window of today's image delete.

   Protects the files, reusing FO4a's run:
   - refused while an import uses the folder (§2.5); waits in the window, with Cancel, while
     catalog work runs on the disk (FO-Q24, FO-Q30);
   - waiting ratings and other writes are sent first, then the readers are held and the watches of
     the folder and those under it are confirmed ended, then the request is sent;
   - one file operation at a time: an image move or delete, a folder change and this one exclude
     each other, as today;
   - on any failure the holds end, the watches start again and nothing kept is changed. If part of
     the folder went, only what is really gone is forgotten: the open tabs are listed again and the
     catalog checks the folder and every folder under it (Chain review: today's check of one
     folder, `Work::Folder`, leaves out its subfolders);
   - a lost answer from the worker is settled by task 2's rule for "gone". Chain review: with the
     folder still there, its contents are compared with the last look and a difference is handled
     as a partial failure; with "unknown" nothing kept is changed and the user is told;
   - with the catalog closed, its change waits as a rename's does (`deferred_folder_changes`), and
     the index forgets the removed catalog folders (`forget_root`) so nothing is read into them;
   - each following part is done even if another fails;
   - ratings, metadata and waiting reads of the images in the folder are forgotten (from task 4);
   - T648's cold read: the texts that say "renamed or moved" today get their own for a delete: a
     command refused meanwhile, a watch that does not end, RawStride started inside the folder, the
     catalog's change failing.

   Chain review:
   - A running import's source refuses the delete as its destination does, and an import from the
     folder does not start while it is being deleted (FO-Q50); `RunningImport` holds only the
     destination and the backup today. Rename and move are unchanged.
   - From when the request is sent until the following is done, closing RawStride waits and says why
     (FO-Q51); before that, closing drops the delete. Today `on_exit` waits at most 5 s, and only
     for pending writes.
   - The look starts only when no write for the folder is waiting, so RawStride's own sidecars do
     not make the contents "differ". The way back from "differ" to the question: the holds end, the
     watches start again, the new contents are shown, Cancel the default.
   - While the window counts, asks or waits, the folder's images are not locked (`window()`).
   - From the holds until the following is done, no catalog work starts on a catalog folder that is,
     holds or lies in the deleted one (`start_catalog_index` and `add_files` do not look at a
     running folder change today); it is remembered and started afterwards.
   - The watches are left out by comparing path text, so a tab on the folder under another spelling
     (a junction, a `subst` drive) keeps its watch; it is ended too, or the delete is refused.
   - The folder's place in the catalog is read before the request, since `catalog_place` needs a
     folder that exists. It is sent as the catalog spells it (T647's cold read): the catalog compares
     letter case, so another spelling would remove nothing and say nothing. The import's list of catalog folders follows the change
     (`poll_catalog` does it only for `FollowFolderMove`).
   - A change that waited for a closed catalog is dropped if the folder exists again when the
     catalog opens.
   - Tests with the preview and the compare open on an image in the folder, with a tab in the hidden
     set, and with the folder's tab the last one.

   An independent code review comes after this task and covers the chain (`reviewing.md` §8 point
   3, asked for).

## The owner's hand check, after task 5

On copies of folders, never originals:

1. A folder with images, sidecars, a text file and a subfolder: the numbers in the window are
   right; Cancel, and Enter, delete nothing; Delete removes it from the tree, tabs, favourites,
   recent folders and the catalog.
2. "Restore" in Windows brings everything back; an ordinary subfolder is found by Update Catalog.
3. A catalog folder deleted: gone from Settings ▸ Catalog; restored, and added again there.
4. A file open in another program: refused, nothing gone.
5. Pictures itself and a memory card: refused; a folder inside Pictures can be deleted.
6. Ctrl+Z afterwards does nothing to the deleted folder.
