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
| [`plans/`](plans/) | Step lists for ADRs that have none of their own (ADR 0007 milestone 8, ADR 0017, ADR 0018–0031 in one order, in `adr-0018-0025-steps.md`), and making the repository public (`public-release.md`, accepted 2026-11-19) |
| [`done/`](done/README.md) | Finished tasks T1–T203, and the log they were kept in until 2026-11-13 |


## How to work on a task

1. **Branch:** work on `feature/gui-workspace` only. Never commit to `main`; the owner
   moves `main` forward after review.
2. **One task at a time.** Change only the files the task names. If another file must change, stop
   and explain why instead of changing it.
3. **No new dependencies** and no changes to any `Cargo.toml` `[dependencies]` unless the task says
   so.
4. **Rust rules:** no `.unwrap()`, `.expect()`, `panic!`, `unreachable!` or unchecked indexing in
   non-test code. Return errors instead.
5. **Tests:** every behaviour change gets a test. Never weaken, delete or rewrite an existing test
   to make it pass; if a test seems wrong, stop and explain.
6. **Before you report back,** run `.\tools\check.ps1` and keep `test-output.txt` from that run
   (it must be newer than your last change). Do not run `cargo test -p <crate>` or
   `cargo clippy -p <crate>` on their own (`AGENTS.md` §5). While working you may run
   `cargo build --workspace` or `cargo test --workspace`.
7. **Build only in the project's own `target` folder** (`AGENTS.md` §5). Do not set `CARGO_TARGET_DIR` or
   `--target-dir`, and do not build in a temporary folder (for example under `%TEMP%`); a
   development machine may exclude only `target` from antivirus scanning.
   If the program is running and `target` is locked, ask the owner to close it.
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
    - **the language is English** (owner, 2026-11-13; `docs/GUI_REQUIREMENTS.md` GR14), with the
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
| [T425](T425-golden-files-for-the-metadata-seam.md) | ADR 0032 H1a: golden files for the metadata seam | Open | Opus |
| [T426](T426-the-metadata-backend-trait.md) | ADR 0032 H1b: the `MetadataBackend` trait | Blocked: waits for T425 | Opus |
| [T427](T427-the-write-pool-over-the-backend.md) | ADR 0032 H1c: the write pool over the backend | Blocked: waits for T426 | Opus |
| [T428](T428-the-metadata-worker-over-the-backend.md) | ADR 0032 H1d: the metadata worker over the backend | Blocked: waits for T427 | Opus |
| [T429](T429-the-import-over-the-backend.md) | ADR 0032 H1e: the import over the backend | Blocked: waits for T428 | Opus |
| [T430](T430-the-shell-chooses-the-backend.md) | ADR 0032 H1f: the shell chooses the backend in one place | Blocked: waits for T429 | Sonnet |

## Writing a task (owner and reviewer)

- **Number:** the next free number after the highest in this folder and `done/` (T431 next).
- **File:** `docs/tasks/T246-<a-few-words>.md`; three digits, lower case, words joined by `-`.
- **Index:** add a row to "Open tasks" above and keep its status in step with the file's heading.
- **Size (owner, 2026-11-15, after T142):** one task is one layer (a C++ shim or a core crate, or
  the shell in `pw-loupe`), about eight files at most, and gives one result the owner can check by
  hand or a test can show. A step that needs more (for example new statistics in `pw-libraw`, the
  view core asking for them, and a panel drawing them) is split. A latency measurement and a new
  panel are not in the same task. If a task's agent must change files outside the task's list, the
  task was too big or its list was guessed: note it in the log, and split the next one.
- **Model (owner, 2026-11-25):** every task has a `Model:` line, `Sonnet` or `Opus` with a one-line
  reason, set by the reviewer when the task is written (with the cold read) and repeated in the
  "Open tasks" row. **Sonnet** only if all hold: one layer, at most about four files, files and
  functions named in the task, the tests to add specified, no design choice left, the cold read
  found no gaps, and none of the Opus cases below. **Opus** if any holds: the C++ shim or FFI; the
  safe write in `pw-metadata`; concurrency, cancellation or state machines (T327 and T328 are the
  type); more than one crate or more than about eight files; the cold read or chain review found
  contradictions with the code; or the work is a review, an ADR, or a cold read or chain review
  rather than an implementation. If a Sonnet task needs files outside its list, or `check.ps1`
  fails twice on the same thing, it is moved to Opus and the log says so.
- **Codex tasks (owner, 2026-11-25, after T330; changed the same day):** the owner may give a task
  to Codex. It has the same `Model:` line as any other task, `Sonnet` or `Opus`; the owner picks
  the Codex model that matches it, and the task names no Codex model. Codex works in this
  worktree (`C:\Development\PhotoWorkflow-GUI`) on `feature/gui-workspace`, like any task agent,
  and never in a worktree of its own (a separate worktree was dropped: a change had to be rolled
  back because its review was missed). **One agent at a time:** no Codex task runs while the
  reviewer or another agent edits files, and none starts before the previous task is committed.
  The task's Rules also forbid `git commit`, `add`, `stash`, `reset` and `checkout` and new
  branches (rule 8). The reviewer runs `.\tools\check.ps1` (Codex's own run may fail in its
  sandbox, for example ExifTool not starting), reviews the diff and commits; the reviewer also
  updates `docs/test-inventory.md`, which the task tells Codex not to touch. **Codex's sandbox
  (owner, 2026-12-03, seen in T384, T417, T418 and T424):** in it ExifTool does not start and
  `cargo audit` cannot take its lock, so `check.ps1` fails there; Codex runs it outside the sandbox
  with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` for the process, and says so in its log row.
- **Chains:** a split step is written as a chain at once (for example T146 → T147 → T148), the later
  tasks "Blocked: waits for T146" until the one before is Done. The step's row in `plans/` names
  the whole chain. Writing the last task's file first is how a gap is found before code is written
  (T142's inspector part was found only after T142 was done).
- **A cold read before Open (owner, 2026-11-15):** before a task is set to Open, the reviewer has
  a fresh agent, with none of the reviewer's history, read only `AGENTS.md`, this README and the
  task's file, and answer: can the task be done with only the named files and points; what is
  missing, unclear or contradicts the code; which other files would have to change. The reviewer
  fixes the task's text (or asks the owner) and notes the cold read in the log ("Cold read: …",
  what was changed). The fresh agent changes nothing.
- **A review of the whole chain (owner, 2026-11-17, after U9b needed T177 and T178):** a chain
  whose tasks work together across layers or in time (the metadata worker and the shell, moving
  or deleting files, the safe write, anything that runs while the user keeps working) is read as
  a whole by a fresh agent before its first task is set to Open, after each task's own cold read.
  It reads `AGENTS.md`, this README and every task file of the chain, and answers: what happens
  between the tasks (order, two things at once, a step that fails halfway, an undo), and what no
  single task covers. The reviewer fixes the tasks (or asks the owner) and notes it in the first
  task's log ("Chain review: …").
- **An extra code review for large or risky tasks:** a task that changes the C++ shim, the safe
  write (`pw-metadata`), more than one crate, or more than about eight files gets, besides the
  reviewer's own review, an independent review of the diff (`/code-review` or a fresh review
  agent) before the owner is asked to approve. Its findings and what was done with them go in
  the log's review row.
- **The ignored tests are not run twice on the same code (owner, 2026-11-30, T383):** the reviewer
  compares the log row's `Tested state` lines for the ignored run with `.\tools\test-state.ps1`
  before changing anything. The code is the same when `files` is equal and `HEAD` is equal; if
  `HEAD` differs, only when `files` is equal and
  `git diff <the log's HEAD> HEAD -- . ':(exclude)docs' ':(exclude)*.md'` is empty. If the code is
  the same and the run was `Mode: ignored`, `PW_TESTDATA: set`, all OK and
  `unchanged during the run`, the reviewer does not repeat the whole ignored run, only the ignored
  tests the task adds or changes, by name. If the code differs, or the state is `unknown`, missing
  or `CHANGED`, the ignored tests of the changed parts are run again, and the whole ignored run when
  the safe write in `pw-metadata` is touched. The ordinary `.\tools\check.ps1` is always run by the
  reviewer.
- **When it is Done and committed:** `git mv` the file to `done/`, move its row to `done/README.md`.
- **The change log (owner, 2026-11-20, ADR 0031 RL-Q3):** at the Done of a task that changes what
  a user sees or gets (a feature, a fix, a changed file format, a new requirement on the PC), the
  reviewer adds one line for users, in English, under `## [Unreleased]` in `CHANGELOG.md`
  ("Keep a Changelog" groups: Added, Changed, Fixed, Removed), in the same commit. Tasks that change
  only tests, tools, CI or documents get none. At a release the section is renamed
  (`docs/distribution.md`, "Making a release").
- **The README's Planned list (owner, 2026-11-22):** `README.md`'s "Planned" section lists the
  features with an accepted ADR and a place in `plans/adr-0018-0025-steps.md`, in the plan's
  order. When an ADR is accepted and placed there, the reviewer adds its item, in the same commit.
  When the owner's hand check finishes an item's last step, the reviewer removes the item, and
  adds it to "What it does" or the status box if it is worth naming, in the commit that records
  the hand check.
- **Leftovers:** before a task is set to Done, everything its log calls left, not covered, noted
  or not changed gets a home: a new task; a step's row or notes in `plans/` (something a planned
  step must take up); an item in `known-limits.md` (accepted, a task only if it is seen in use),
  under its area; an item in `backlog.md` (an idea or work that needs the owner's decision, an ADR
  or a dependency); or a line in `docs/test-inventory.md`. The Done row of the log says where. A
  done task's log is not read again when the next task is written, so nothing may live only there.
- **Hand check:** a step's row in `plans/` says "done" only after the owner's hand check
  (ADR 0017 §7); until then it says "awaiting the owner's hand check". A fix found in the hand check
  is a log row in the task it belongs to.
- **The backlog is sorted after each hand check (owner, 2026-11-17):** when the owner has
  hand-checked a step, the reviewer goes through the items that step's tasks added to
  `known-limits.md` and `backlog.md`, and anything the hand check found, with the owner: each
  becomes a task, stays where it is, or is removed. A removed or finished item is deleted, not
  struck and left (git history and `done/` keep it), and `known-limits.md` is not read through
  again at every hand check, only its area when a task there is written. The result is one
  commit, `Backlog: sorted after <step>`. (Changed by the owner on 2026-11-21, when the backlog
  was split into `backlog.md` and `known-limits.md`.)
- **Parallel tasks:** two tasks may run at the same time only if they change different functions
  (as T142 and T143 did); `.\tools\check.ps1` is run by one at a time, and each task is reviewed
  and committed on its own, one commit per task.
- **Pull requests from outside (owner, 2026-11-20, public-release plan PR-Q11):** they are opened
  against `main`; nobody presses Merge on GitHub. The reviewer reviews the pull request against
  `CONTRIBUTING.md` and `AGENTS.md` §3–§8 (every commit signed off), fetches it
  (`git fetch origin pull/<n>/head:pr-<n>`), merges it into `feature/gui-workspace` with
  `git merge --no-ff pr-<n>` (the commits kept as they are, so GitHub sees them in `main` later),
  runs `.\tools\check.ps1`, and commits only after the owner's approval. `main` is fast-forwarded
  and pushed by the push routine; GitHub then marks the pull request merged. A change that needs a
  hand check gets it before `main` moves.
- **Owner decisions** (decisions, approved Q proposals) are written into the ADR or requirement
  they change before the task is Done, not only into the task's log (`AGENTS.md` §6).
- **Edge cases before the tasks (owner, 2026-11-24, after U13-Q9 and U13-Q21 were amended during
  their chains):** when the reviewer proposes an ADR part's questions, each proposal also answers,
  where it applies: one image and many marked images (a batch); the import; a file without the
  value used (for example no capture time); a write that fails halfway, for one image and in a
  batch; a value read from the file versus one the user typed; and what the user sees when it goes
  wrong. A case that needs the owner's choice becomes a question of its own, so the decisions are
  settled before the tasks are written, not at a cold read or a review.
- **Known limits after an ADR (owner, 2026-11-24):** when the owner's hand check finishes an ADR's
  (or an ADR part's) last step, the backlog sort also goes through every item of that ADR's area in
  `known-limits.md` with the owner, not only the new ones. Each becomes a task, is accepted for
  good (marked "Accepted for good, <date>"; not taken up again unless seen in use), or is removed.
  An item already accepted for good is not asked about again, and it moves to
  `known-limits-accepted.md` under the same area in the sort's commit (owner, 2026-12-01).
- **Commit messages (owner, 2026-11-24):** the first line is a short subject of at most about
  72 characters (for example `T304 done: the metadata window in two columns`), then an empty line,
  then the details as a body, wrapped at about 100 characters: the files and what changed, the
  check's result, the personal-data search. The subject names the task or step and what happened
  (Open, done, hand-checked, written, decided); `git log --oneline` must read as a list. Messages
  written before 2026-11-24 stay as they are (they are pushed and referred to by their ids).

Skeleton (the fields recent tasks use; leave out those that do not apply):

```markdown
# T195. <Title> — Open

- **Why:** …
- **Crates:** … **Files:** …
- **Model:** Sonnet | Opus — <the rule that decided it>
- **What:**
  1. …
- **Tests to add:** …
- **Not in this task:** …
- **Rules:** …
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| YYYY-MM-DD | Open | Added |
```
