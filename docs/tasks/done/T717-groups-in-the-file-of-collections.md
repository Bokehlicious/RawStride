# T717. K10e: groups in the file of smart collections — Done

- **Why:** ADR 0030 §5.10, K-Q188, K-Q191, K-Q192, K-Q223, K-Q224 and K-Q229: smart collections can lie in groups,
  and groups in groups. This task makes the groups in the list of collections and its file, before
  anything the user sees is built on them (task 1 of [`plans/k10e-chain.md`](../plans/k10e-chain.md)).
- **The user notices:** nothing yet.
- **What must never happen:** a collection or a group is lost, or a collection cannot be opened, because of a
  group, a failed save, a damaged place or another version of RawStride
  (except a file that point 7 says cannot be read, K-Q208: it is left untouched); a change that was not saved
  looks saved.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/smart_collections.rs` with its tests;
  `lib.rs` (exports only); `library_text.rs` and `collection_window.rs` only as far as a new error or the
  name check needs them; `docs/test-inventory.md`.
- **What** (plain Rust, no window):
  1. **A group** has an identity, a name and a place: the top level or another group. A collection has a
     place too. Identities follow T671's rule, from the same series: never changed, never used again,
     and no group has a collection's.
  2. **The names** (K-Q184): trimmed; an empty one is refused. Within one place, two collections cannot
     get the same name, nor two groups, case ignored. In different places they can, and a group and a
     collection can always (K-Q229). A name that is not changed is not checked, as today.
  3. **Making and changing:** make a group in a place; rename it; move a group or a collection to another
     place, also a collection that cannot be opened, whose entry stays exactly as it is in the file. A new
     collection is given its place. Refused, each with an error of its own: a name taken in the new
     place (K-Q224), a place that is no longer there, and a group moved into itself or into one below it.
     A move to the place it already has changes nothing and is not refused.
     - `add`, `change`, `collections` and `CollectionDraft::result` keep their signatures, since `main.rs` and
       other tests call them: `add` puts the collection at the top, and a new function takes a place. A
       `SmartCollection` knows its place, so the window's name check works within its group.
  4. **Removing a group:** its groups and collections move up one level, in the same save, with their names
     as they are although one is already used there (K-Q224). Nothing else is removed.
  5. **Saving** is T671's: one save for the whole change, the list as before when it fails, never over
     another program's file, nothing after closing. A Folder rule follows in every place (K-Q207), and
     places not yet saved by `follow` are kept as today.
  6. **The file:** groups are stored flat, each naming the one above it. A file without groups is read as
     before, with everything at the top, and is not written by being read.
     - A RawStride from before this task opens every collection in a file with groups, and keeps the
       groups when it saves. It keeps unknown data beside the list of collections, but does not open a
       collection with a field it does not know, so a collection's place is not stored in its entry.
     - When that version has removed a collection, what is left of its place does no harm. One that it added is at
       the top.
     - Unknown fields on a group survive every save.
     - The new data lies beside `collections` under keys of its own, not `groups`: two existing tests use
       `groups` as unknown data (`smart_collections.rs`, `main.rs`), and they stay as they are.
  7. **Damaged groups:** a group with no valid identity or name, two with one identity, one with a
     collection's identity, or groups that are no list: the file cannot be read (K-Q208), with an error
     that tells the cause, and is left as it is. So too with place data of the wrong form, or two places for one
     collection. A valid identity is a whole number from 1 to `last_id`, written as a collection's is;
     `last_id` covers groups too, since an older version gives a new collection `last_id` + 1.
     No place given means the top, and a place that names a collection is not in the file. A group or collection whose place is not in the file, and
     groups that lie in each other in a ring, are at the top level; the next save writes them so.
     Of a ring only its own groups go to the top; what lies below them keeps its place.
  8. **Depth:** thousands of groups inside each other are read, saved, moved and removed without a crash.
- **Tests to add** (each in a temporary folder of its own): each refusal in points 2 and 3, and the same
  names where they are allowed; a group with groups and collections removed, with names used above it and with a
  collection that cannot be opened, whose entry is unchanged; each change with a save that fails
  and with a file changed by another program: list and file as before; identities after removals and a new reading;
  a file written here, read by the old reading (kept in the test as what it demands and does:
  four fields in an entry, every collection's identity within `last_id`, everything beside `last_id` and
  `collections` kept, a new collection given `last_id` + 1), with a collection removed and one added; each damaged file of point 7, with the bytes unchanged
  after an attempted change; a ring of one, two and three groups, with a group and a collection below; unknown fields; point 8.
- **Not in this task:** the order in the list, the rows, the tab, numbers and windows (tasks 2–4); what the
  user reads, beyond the reason an unreadable file gives.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md`; no new dependency and no changed feature of one. Existing
  tests keep their assertions.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this
  task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Added, task 1 of the chain (its chain review is in the list). Waits for its cold read |
| 2026-12-29 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code): two things stopped the task and are written in: the key `groups`, which two existing tests use as unknown data, and the signatures that `main.rs` calls. Also written in: a valid identity, damaged places, what lies below a ring, a move to the same place. No question to the owner |
| 2026-12-29 | Ready for review | Points 1–8 built. The file has two new keys beside `collections`: `collection_groups`, a list of `{"id", "name", "group"}` where `group` is the group above and is left out at the top, and `collection_places`, a list of pairs `[collection, group]`; neither is written when it is empty. Run on Linux: `cargo fmt --check`; clippy for the Windows target with the tests, no warning but the known one about rc.exe; in a scratch copy with stand-ins, the crate's `--lib` tests: 2090 passed, 38 failed: 35 known on Linux and 3 of `template_io.rs` that need ExifTool, which was not on the path, and pass with it. 14 new tests; 43 faults put in one at a time each made a test fail. The collection tests of `main.rs` are for Windows only: checked by clippy, not run. `check.ps1` not run (Windows). For the review: a place above `last_id` is not a valid identity by point 7, so the file cannot be read, while a valid one that is not in the file means the top; `null` as a place is the wrong form; `UnknownId` is the thing to change, `UnknownPlace` the place; the refusals have no text of their own yet (tasks 3–4) |
| 2026-12-29 | Done | Review: approved. The reviewer read the program code and all new tests against points 1 to 8 and found no fault. A place above `last_id` making the file unreadable is accepted, since no version writes one. `check.ps1` on GitHub (Windows, run 52618219948) all OK: 6079 passed, 0 failed, 176 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 68f1a509df4de0205938aa10e0f0647aef912fd3<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Leftovers: the refusals' own texts are in the chain's task 4. No line in `CHANGELOG.md`: the user notices nothing yet |
