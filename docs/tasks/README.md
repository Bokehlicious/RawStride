# Agent tasks

Small, well-defined tasks for coding agents. Each task is reviewed by the project owner together
with a reviewer before it is merged. Read `AGENTS.md`, `CLAUDE.md` and `docs/TESTING.md` first; they
take precedence over this folder.

**An agent reads this README and its own task's file, nothing else in this folder** unless the task
names another file. Finished tasks are in `done/`; reading them is not needed to do a new task.

| Where | What |
|---|---|
| `T<nnn>-<name>.md` (this folder) | Open tasks, one file each |
| [`backlog.md`](backlog.md) | Not for agents yet: needs a decision, a dependency or an ADR first |
| [`known-limits.md`](known-limits.md) | Accepted limits and leftovers, by area; a task only if seen in use |
| [`known-limits-accepted.md`](known-limits-accepted.md) | Known limits accepted for good: not asked about again, read only when an item is seen in use |
| [`reviewing.md`](reviewing.md) | The reviewer's own working rules; not for task agents |
| [`plans/`](plans/) | Step lists for ADRs that have none of their own (ADR 0007 milestone 8, ADR 0017, the other ADRs in one order, in `adr-0018-0025-steps.md`), and making the repository public (`public-release.md`, accepted) |
| [`done/`](done/README.md) | Finished tasks T1–T203, and the log they were kept in until 2026-11-13 |


## How to work on a task

1. **Branch:** work on `feature/gui-workspace` only. Never commit to `main`; the owner
   moves `main` forward after review.
2. **One task at a time.** Change only the files the task names. If another file must change, stop
   and explain why instead of changing it.
3. **No new dependencies** and no changes to any `Cargo.toml` `[dependencies]` unless the task says
   so.
4. **Rust rules:** `AGENTS.md` §3 (no panic paths in non-test code; no clippy warnings).
5. **Tests:** every behaviour change gets a test. Never weaken, delete or rewrite an existing test
   to make it pass; if a test seems wrong, stop and explain.
6. **Before you report back,** run `.\tools\check.ps1` and keep `test-output.txt` from that run
   (it must be newer than your last change). Which `cargo` commands you may run besides it is in
   `AGENTS.md` §5.
7. **Build only in the project's own `target` folder**, never with another target directory or in a
   temporary folder (`AGENTS.md` §5, which also says what to do when `target` is locked).
8. **Do not commit.** Leave the changes uncommitted so they can be reviewed with `git diff`.
   Do not create checkpoint commits or refs in this repository.
9. **Report:** list every file changed, what changed and why, and paste the exact output of the
   summary of `test-output.txt` from step 6. The log row also holds the `Mode`, `PW_TESTDATA` and
   `Tested state` lines of that run, and of the ignored run when the task needs one
   (`docs/TESTING.md` §5.1). Then mark the task "Ready for review" in its file.
10. **Do the whole task as written in its file.** Read your task's file under `docs/tasks/` as it is
    in your working tree when you start, and do every numbered point under **What** and every test
    under **Tests to add**. If a point seems wrong, unclear or impossible, stop and ask; do not leave
    it out, shorten it or replace it with your own version.
11. **`docs/tasks/` is the owner's.** An agent may change exactly two things, both in its own task's
    file:
    - the status at the end of the file's heading (for example `— Open` → `— Ready for review`);
    - one new row at the **end** of the file's Log table.

    Never rewrite, shorten or move task text (your own task included), never touch other files in
    `docs/tasks/` (other tasks, this README, `backlog.md`, `plans/`, `done/`), and never write the
    file from another copy or from memory. Edit it in place. Check with `git diff docs/tasks/`
    before you report: the diff must show only those two changes.
12. **Other documentation:** update `docs/test-inventory.md` (counts and the description of the
    crate's tests) when you add tests; it is the only other file under `docs/` an agent changes, unless
    the task names one.
13. **Texts the user sees** (so another language can be added later in one place). This rule applies
    to every task that adds or changes a text shown to the user, whichever rules the task lists:
    - **the language is English** (`docs/GUI_REQUIREMENTS.md` GR14), with the
      terms of `docs/glossary.md`; a term the glossary lacks is added to it in the same task and
      named in the report;
    - each such text is made by a function in its area's text module (for example `info_panel.rs`
      or `editor.rs`, as the task names); drawing code (egui) holds no user-visible string literals;
    - each text is a whole sentence built from one template with placeholders (`format!` with the
      values filled in), never joined from separately made pieces, so another language can change
      the word order; numbers that need singular/plural are formatted inside the same function;
    - property names come only from `property_label`;
    - layout does not assume a fixed text width (texts wrap or the area grows).

    Existing hard-coded texts (for example `UNSUPPORTED_TEXT` and the loupe's texts) stay where they
    are unless the task says to move them. If a text the task needs has no function in a file the
    task names, do not write it in drawing code: stop and ask.
14. **The interface's own style** (owner, 2026-12-10). A new view, panel or row uses the existing
    drawing functions and palette of its nearest kind (for example the library's rows, the
    metadata window's fields); it does not use egui's default widgets where RawStride has its own.
    The task's **Looks like** line names that kind. If none fits, stop and ask.

## Status legend

| Status | Meaning |
|---|---|
| Open | Not started, or sent back after a review (the log says what is left) |
| In progress | An agent is working on it |
| Ready for review | Done by the agent, waiting for review |
| Done | Reviewed and committed |
| Blocked | Needs a decision from the owner first |

## Open tasks

| Task | Title | Status | Model |
|---|---|---|---|
| [T610](T610-folders-catalog-switch.md) | ADR 0030 K9: two sets of tabs, every walk over both | Blocked: waits for its second cold read | Opus |
| [T624](T624-catalog-answers-by-id.md) | ADR 0030 K9: catalog answers find their tab by id, in either set | Blocked: waits for T610 | Opus |
| [T619](T619-the-switch-folders-catalog.md) | ADR 0030 K9: the switch Folders \| Catalog drawn, and when it is held | Blocked: waits for T624 | Opus |
| [T620](T620-mode-at-start-search-view-menu.md) | ADR 0030 K9: the mode at start, Search the Catalog, the View menu's Folders and Catalog | Blocked: waits for T619 | Opus |
| [T611](T611-show-in-folders-and-catalog.md) | ADR 0030 K9: Show in Folders and Show in Catalog | Blocked: waits for T620 | Opus |
| [T621](T621-opening-from-outside-in-catalog.md) | ADR 0030 K9: in Catalog, a folder opened from outside opens as a catalog tab | Blocked: waits for T611 | Opus |
| [T622](T622-import-in-catalog-mode.md) | ADR 0030 K9: in Catalog, an import into a catalog folder opens Last Import | Blocked: waits for T621 | Opus |
| [T613](T613-delete-rejected-in-catalog-tab.md) | ADR 0030 K9: Delete Rejected Images in a catalog tab | Blocked: waits for T622 | Opus |
| [T623](T623-recycle-bin-capacity-whole-delete.md) | ADR 0030 K9: the Recycle Bin's capacity checked for the whole delete | Blocked: waits for T613 and the owner's decision | Opus |
| [T617](T617-tab-change-value.md) | ADR 0028 L-Q22: a tab tells cheaply that its shown images or positions changed | Blocked: waits for T623 | Opus |
| [T618](T618-map-pins-without-per-frame-work.md) | ADR 0028 L-Q22: the Map view over 500,000 without work over every pin in each frame | Blocked: waits for T617 | Opus |

## Writing a task (owner and reviewer)

- **Number:** the next free number after the highest in this folder and `done/` (T625 next).
- **Everything else** about writing, checking, finishing and committing tasks (among them "Edge
  cases before the tasks" and "Known limits after an ADR", and the task skeleton) is in
  [`reviewing.md`](reviewing.md) §6. A task agent does not need it.
