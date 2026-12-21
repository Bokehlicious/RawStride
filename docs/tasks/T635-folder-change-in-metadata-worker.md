# T635. A folder rename or move, and its undo, as a request to the metadata worker — Open

- **Why:** ADR 0035 FO4a, §2.6 (FO-Q10); task 1 of `plans/fo4a-chain.md`. T632 built the file
  part (`folder::apply`, `FolderChange::undo`, `Refusal`), but nothing runs it in order with the
  writes. FO4a's shell sends the rename or move of one folder, and its undo, to the metadata worker,
  so that it runs only after every write already sent, as an image move does (T170). Nothing in
  the program uses it yet.
- **Crates:** `rawstride-metadata`, `rawstride` (one match only). **Files:**
  `crates/rawstride-metadata/src/worker.rs`, `crates/rawstride-metadata/src/lib.rs`,
  `crates/rawstride/src/metadata.rs`, `docs/test-inventory.md`.
- **Model:** Opus — it moves a whole folder of the owner's images; a fault in the order or the
  paths sends a write or the shell's paths to the wrong place.
- **What the user will notice (with FO4a):** nothing yet; the later tasks show it.
- **What:**
  1. **Two new requests** on `MetadataWorker`, queued without blocking as `move_image` is:
     - **the change:** a folder (the path as the shell has it) and either a new name (rename) or a
       target folder (move). It runs `folder::apply` once; nothing is overwritten (T632).
     - **the undo:** the old path, the new path and the kind (rename or move), as plain paths. It
       builds the inverse change itself and runs it through `folder::apply` on the new path: a
       rename gets the old path's name back, a move goes back to the old path's parent. It does not
       keep or rebuild a `FolderChange`, which cannot follow a later rename of a parent
       (`folder.rs:79`, `folder.rs:241`).
     - Neither needs a `WriteSetup`: they release nothing (point 3) and use no ExifTool.
  2. **The answer** names which request it is (change or undo, with its id) and gives the old and
     new path, or the `Refusal`. The paths are built **from the paths the shell sent**, never
     `FolderChange`'s canonical `\\?\` paths (the catalog refuses those as a network path,
     `rawstride/src/catalog_volumes.rs:54-55`, and the tabs would not match them), in the same
     way as the inverse is built:
     - a rename: the sent folder's parent joined with the new name;
     - a move: the sent target joined with the sent folder's name;
     - an undo of a rename: old is the sent new path; new is the sent new path's parent joined
       with the sent old path's name;
     - an undo of a move: old is the sent new path; new is the sent old path's parent joined with
       the sent new path's name.

     A refusal gives the paths as sent, so the shell can name the folder. A sent path (folder,
     target, old or new) that is not absolute or has a `..` component is refused with
     `Refusal::Other` before anything is looked at on disk, since the answer's paths are built
     from it.
  3. **The order:** both run after every write sent before them, with one write process and with
     several (the worker already makes a request that is not a write wait for every earlier
     write's event, `worker.rs:929-931`); they are not classed as writes. They release nothing in
     the view cores: the shell holds the folder first (FO4a task 3).
  4. **The delete listing:** a delete sent after either request reads its folder anew
     (`Command::invalidates_delete_listing`).
  5. **Windows only:** the folder module and `Refusal` exist only on Windows (`folder.rs:53-57`).
     The new requests, their event variants, their tests and the new arms in `rawstride` are all
     behind `cfg(windows)`.
  6. **`rawstride/src/metadata.rs`:** its `apply` matches every worker event without a catch-all
     arm (`metadata.rs:2349`). Add arms for the new events that do nothing; FO4a's later tasks
     handle them. Nothing else in `rawstride` changes.
- **Tests to add** (in `worker.rs`'s tests, behind `cfg(windows)`, each in a temporary folder on the
  test machine's own drive; each refusal test shows that both folders and their files are as
  before):
  - a rename and a move to a sibling folder: the folder is at its new place with its files; the
    answer's paths are as point 2 says and do not start with `\\?\`;
  - a rename that changes only the letter case: done;
  - a rename to a name already taken, and a move into a folder already holding one of that name:
    `Refusal::Taken`, nothing moved;
  - an undo of a rename and of a move: the folder is back, the answer's paths as point 2;
  - a move, then a rename of the moved folder, then the move's undo sent with the renamed path as
    new: the folder goes back to the old parent under its current name, and the answer says so;
  - an undo whose old name is taken meanwhile: `Refusal::Taken`, the folder stays where it is;
  - a relative path and a path with `..`: refused, nothing moved;
  - with one and with two write processes (the slow fake ExifTool, as
    `a_move_and_a_read_after_a_write_come_after_its_event`): a rating write to an image in the
    folder, sent before the change, has its event before the change's, and the change is not run
    before it;
  - `every_command_classifies_whether_it_drops_the_delete_listing` lists both new requests as
    dropping it.
- **Not in this task:** anything else in `rawstride` (the shell, the holds, the following of paths,
  the texts: FO4a tasks 2–5); `folder.rs` itself; a move to another drive (FO2).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11 and 12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 1; its chain review's two points are in points 1 and 2). Waits for its cold read |
| 2026-12-21 | Open | Cold read (fresh agent): `rawstride/src/metadata.rs` matches every worker event without a catch-all, so it is added with arms that do nothing (point 6); the undo's answer paths are built as the inverse is, not swapped, so a rename after a move still gives the real place (point 2, a test added); relative and `..` paths refused, since the answer is built from them; everything behind `cfg(windows)`; no `WriteSetup` needed. Noted, not changed: a rename undo to a name `check_name` refuses (made outside RawStride) is refused with nothing moved, as `FolderChange::undo` already does. Nothing for the owner |
