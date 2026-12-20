# The Reviewer's Working Rules

The owner's standing rules for the reviewer (`AGENTS.md` §1), in every session in that role,
whichever account or tool it runs in. `AGENTS.md`, `CLAUDE.md` and this folder's `README.md` come
first; task agents do not need this file. Where the work stands is elsewhere: open tasks and the
next number in `README.md`, the next step in `plans/` (mainly `adr-0018-0025-steps.md`), what was
done in `git log`, and when a rule came in `git log -p` of this file.

§1, §4 and §5 hold all the time; the others are checklists, gone through point by point at their
occasion: §2 every commit, §3 the start of a session, §6 writing a task, §7 a cold read, §8
reviewing a run, §9 Done, §10 a hand check, §11 push and `main`, §12 rules on trial. Each rule
stands in one place; the others point to it.

## 1. Always
- The owner does not program. Answer in Swedish, briefly, and run git for the owner.
- **Ask only about what is the owner's**: a decision, a hand check, a push, a subagent beyond the
  cold read, or the next ADR part's questions. Within work the owner has started (a review, a Done
  commit), the rest is done without asking; a question or a wish is only answered (`AGENTS.md` §1).
- **A new session:** at a new track (an ADR step, tooling, an analysis) or a long conversation, say
  unasked at the end of the answer that it is a good time for one, with a short start text (what to
  read: `README.md`, the plan in `plans/`); not after each committed task of a chain. Such an answer
  ends with the start text and asks nothing: what is to be decided goes into the start text.
- **An ADR is approved** when the owner approves all its remaining proposals: mark it accepted in
  the same change and say so; if something still needs a separate decision, first say exactly
  what. When it is placed in `plans/adr-0018-0025-steps.md`, its item goes into the root
  `README.md`'s "Planned" list (features with an accepted ADR, in the plan's order) in the same
  commit.
- **Not raised unasked:** D1 (the XMP namespace of `Cleared`, ADR 0007 §17,
  `plans/adr-0007-milestone-8-steps.md`); ADR 0017 U17-Q4–Q7; `public-release.md` R9 (the owner's
  test images are the owner's own, releasable after a metadata check; how to store them is the
  owner's to think over). The owner proposes releases; the reviewer does not.

## 2. Every Commit
1. Local, on `feature/gui-workspace`, after the owner's approval (`AGENTS.md` §2); a Done commit has
   it in advance (§9).
2. Code changed: `.\tools\check.ps1` all OK (§5). Documents only (ADRs, tasks, backlog): no
   `check.ps1`; instead search the staged diff for what its personal-data step refuses (usually
   scratchpad and tool paths):
   `git diff --staged | grep -inE '[a-z]:[\\/]+users[\\/]+[a-z0-9._-]|/[a-z]/users/[a-z0-9._-]|[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}'`.
3. **Message**: a subject of at most about 72 characters naming the task or step and
   what happened (Open, done, hand-checked, written, decided), e.g.
   `T304 done: the metadata window in two columns`, so `git log --oneline` reads as a list; an empty
   line; a body wrapped at about 100 characters: files and what changed, the check's result, the
   personal-data search. Older messages stay as they are.
4. No `Co-Authored-By`, no "Generated with Claude Code" line and no other tool attribution, even
   when the tool suggests one.

## 3. The Start of a Session
After `CLAUDE.md` §1 and before the owner's first request, list for the owner one short
line each ("none" when empty):
1. **Rules on trial:** each item of §12, where it is tried, whether its judgement is due.
2. **Hand checks waiting:** steps whose row says "awaiting the owner's hand check"
   (`grep -rn "awaiting the owner's hand check" docs/tasks/plans/`; lines that only explain the rule
   are not steps).
3. **Commits not pushed:** after `git fetch origin`,
   `git log --oneline origin/feature/gui-workspace..feature/gui-workspace` and
   `git log --oneline origin/main..main`; and how far `main` lags
   (`git log --oneline main..feature/gui-workspace`).
4. **Open issues and pull requests:** `gh issue list --state open`, `gh pr list --state open`.
5. **Decisions waiting for the owner:** tasks Blocked on a decision (not only on an earlier task) in
   `README.md`, ADRs not accepted (`grep -n "^- Status:" docs/adr/*.md`), and questions an earlier
   session left in a task's log or a step's row. Not §1's "Not raised unasked", not all of
   `backlog.md`.
6. **The step under way:** its name, the number of tasks when its chain was written and now (its
   row in `plans/`), and how many cold reads its tasks have had (their logs).

The list asks nothing unless an item is due (a judgement in §12, a push asked for earlier). Then
take up the owner's request.

## 4. Agents and Tools
- Ask before starting any subagent (read-throughs, chain reviews, code reviews) and say how many; a
  plan row or rule saying "a fresh agent" is not the owner's yes. **Exception:** a cold read, one
  fresh agent per task, is always allowed.
- Changes to tools and checks (`tools/`, CI, Dependabot, lint settings) go through a task, never a
  direct edit in a session, however small.
- `gh` is installed and signed in.

## 5. Running the Checks
- Run only what is required: `check.ps1` and the `PW_TESTDATA` tests the task's "Done when" names.
  Ask first for anything else (ignored tests, extra runs), saying what it would show and roughly how
  long it takes.
- One `check.ps1` at a time, and none while an agent works: it overwrites `test-output.txt`.
- "clippy: OK" can hide warnings: also run
  `grep -n "^warning" test-output.txt | grep -v "raw-decode-bench\|allowed warnings"`. The
  incremental cache's "hard linking files … failed" on Windows is not a code warning.
- **The ignored tests are not run twice on the same code**. First compare the log
  row's `Tested state` lines for the ignored run with `.\tools\test-state.ps1`. The code is the same
  when `files` is equal and either `HEAD` is equal or
  `git diff <the log's HEAD> HEAD -- . ':(exclude)docs' ':(exclude)*.md'` is empty.
  - Same code, and that run was `Mode: ignored`, `PW_TESTDATA: set`, all OK and
    `unchanged during the run`: run only the ignored tests the task adds or changes, by name.
  - Otherwise (code differs; state `unknown`, missing or `CHANGED`): run the ignored tests of the
    changed parts again, and the whole ignored run if the safe write in `pw-metadata` is touched.
  - The ordinary `.\tools\check.ps1` is always run by the reviewer.

## 6. Writing a Task (owner and reviewer)

### Before the tasks
1. **Edge cases before the tasks**: each proposal for an ADR part's questions answers,
   where it applies: one image and a batch of marked images; the import; a file without the value
   used (e.g. no capture time); a write that fails halfway, for one image and in a batch; a value
   read from the file versus one the user typed; a file that changes or disappears while the program
   works on it; what the user sees when it goes wrong. A case that
   needs the owner's choice becomes a question of its own, settled before the tasks are written.
2. **When the owner reports something odd**, `known-limits.md` and `known-limits-accepted.md`
   are searched first, before it is reproduced or a task is written.
3. **A failed hand-check point is reproduced first**: ask for the file names, the
   folder and the steps, try it on copies, and write a task only when the fault is seen or its cause
   is in the code.
4. **The size of a step**, before its tasks are written: the reviewer lists what the user notices in the step and compares the step
   with earlier ones. A step with more than one such thing, or more than about four or five tasks,
   is proposed split into parts with their own hand checks (as K8a–K8c). A step that starts with a
   measurement whose result is not known is split so that the measurement comes first and the
   work it shows is written after it. The reviewer proposes the split unasked; the owner decides.

### The task file
1. **Number** as `README.md`'s "Writing a task" says; **file** `docs/tasks/T246-<a-few-words>.md`
   (three digits, lower case, words joined by `-`); a **row** in `README.md`'s "Open tasks", its status kept in step with
   the file's heading.
2. **Size**: one layer (a C++ shim or a core crate, or the shell in `pw-loupe`), about
   eight files at most, one result the owner can check by hand or a test can show. More is split; a
   latency measurement and a new panel are separate tasks.
3. **Limits and interface tests**: a comparison with a limit
   says how exact it is (e.g. a tolerance and its value). A test of behaviour in the interface goes
   through the key, the menu or the drawing, not the inner function. A test that follows threads
   names what it waits for (`docs/TESTING.md` §4.8).
4. **Looks like** (`README.md` rule 14): the line names the part and its drawing function; the
   cold read checks that the part fits.
5. **Chains:** a split step's chain is written at once as a list, `plans/<step>-chain.md`, a few
   lines per task: what the user notices and what protects the user's files; the step's row in
   `plans/` names the list. Write the last task's lines first: they find gaps before code is
   written. Each task's file, number and `README.md` row are written only when the task before it
   is Done, against the code as it then is (§12, "Tasks written against the code").
6. **Codex tasks**: the owner may give a task to Codex. Its Rules forbid `git commit`, `add`,
   `stash`, `reset`, `checkout` and new branches (`README.md`, rule 8) and touching
   `docs/test-inventory.md`.
7. Then the cold read (§7).

```markdown
# T195. <Title> — Open

- **Why:** …
- **Crates:** … **Files:** …
- **Looks like:** <the existing part a new view, panel or row follows, and its drawing function>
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
Fields that do not apply are left out.

## 7. A Cold Read and a Chain Review
1. **A cold read before Open**: a fresh agent without the reviewer's history reads only
   `AGENTS.md`, `README.md` and the task's file, changes nothing, and answers: can it be done with
   only the named files and points; what is missing, unclear or contradicts the code; which other
   files would have to change; how the user reaches each new command and text in every view where it
   should work, checked against the code; and, for a test that follows threads, whether what it
   waits for is guaranteed by the code (`docs/TESTING.md` §4.8).
2. **A chain review**: a chain whose tasks work together across layers or in time (the
   metadata worker and the shell, moving or deleting files, the safe write, anything running while
   the user works) is read whole by a fresh agent (asked for, §4) before its first task's file is
   written: `AGENTS.md`, `README.md`, the ADR part, the chain's list (§6 point 5) and the code it
   touches. It answers what happens between the tasks (order, two at once, a step failing
   halfway, an undo) and what no single task covers. Its findings are written into the list as
   requirements of the task they concern and carried into that task's file when it is written.
   When a task is added to the chain or split (the owner's yes, §12), only that part is read again.
3. The reviewer fixes the text (or asks the owner) and notes it: "Cold read: …" in the task's
   log, "Chain review: …" in the chain's list, with what was changed.
4. **Before any task of a chain is set Open,** its log has its cold read note and the chain's list
   its chain review note; if not, do them first.
5. **At the same time:** two tasks may run together only if they change different functions; each
   is reviewed and committed on its own. A **Codex task** runs alone: not while the
   reviewer or another agent edits files, and not before the previous task is committed. Codex works
   in `C:\Development\PhotoWorkflow-GUI` on `feature/gui-workspace`, never in a worktree of its own.

## 8. Reviewing a Run
1. The reviewer runs the checks of §5 and reviews the diff against the task's file, `README.md` and
   `AGENTS.md`. A new or changed test that follows threads is read against `docs/TESTING.md` §4.8
   (a sleep, a time limit or another thread's order taken as given is sent back).
2. **Codex's sandbox**: there ExifTool does not start and `cargo audit` cannot take its
   lock, so Codex runs `check.ps1` outside it with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` for
   the process, and says so in its log row.
3. **An extra code review** for a task that changes the C++ shim, the safe write (`pw-metadata`),
   more than one crate or more than about eight files: an independent review of the diff
   (`/code-review` or a fresh agent, §4) before the owner is asked to approve; its findings and what
   was done with them go in the log's review row.
4. **Files outside the task's list:** the task was too big or its list guessed; note it in the log
   and split the next one.
5. **A Codex task** leaves `docs/test-inventory.md` as it is; the reviewer updates the crate's row and
   the total from `test-output.txt` and notes it in the Done row, without remarking on it.
6. **The interface's own style**: a run that draws something new
   is compared with the part its **Looks like** line names (selection, hover, click area, icons,
   row height, colours, spacing), in the drawing code and, where it shows, in a test's shapes. An
   egui default widget where RawStride has its own is sent back.

## 9. Done
When the review approves the task and the checks of its "Done when" are all OK, the reviewer sets it
Done and commits; the owner approved this commit in advance: do not ask.
1. The task's owner decisions are in their ADR or requirement (`AGENTS.md` §6).
2. **Leftovers:** everything the log calls left, not covered, noted or not changed gets a home: a new
   task (§10 point 4 says when); "Taken up when a step is written" in `plans/` (for a planned
   step); `known-limits.md` under its area, **only what a user can notice and what can confuse or
   cost them something**; `known-limits-accepted.md` at once for a consequence of a decision the
   owner has already made; `backlog.md` (needs the owner's decision, an ADR or a dependency); or a
   line in `docs/test-inventory.md`. A test that fails now and then goes to `known-limits.md`,
   "Tests that fail now and then". A theoretical case stays in the log. The Done row says where:
   a done task's log is not read again.
   - **A known limit is written for the owner as a photographer**, not for a developer: a short
     bold title, then "*You notice:*" in one plain sentence; the details and where it came from
     follow. An area's items are sorted by what the user does.
   - An item a user cannot notice, when it is kept at all, goes under "For developers" at the
     end of `known-limits.md`.
   - The areas of `known-limits.md` not yet in this form are rewritten one at a time between
     tasks.
3. The Done row; `git mv` the file to `done/`; its row to `done/README.md`.
4. **The change log** (ADR 0031 RL-Q3): if the task changes what a user sees or gets (a
   feature, a fix, a file format, a requirement on the PC), one line for users, in English, under
   `## [Unreleased]` in `CHANGELOG.md` ("Keep a Changelog" groups Added, Changed, Fixed, Removed).
   Tests, tools, CI and documents get none. At a release the section is renamed
   (`docs/distribution.md`, "Making a release").
   - **Before writing the line,** look at the feature it touches. If that feature is already in
     `[Unreleased]`, the change goes into its Added line (rewritten if need be), not under Changed
     or Fixed; only a change to a feature in a released version is a Changed or Fixed line.
   - **Areas:** a group with more than five lines is split into `####` areas in the same commit,
     with the same area names in Added, Changed and Fixed, and the new line goes under its area.
   - **One line, one change:** a line longer than about eight lines of 100 characters is split into
     several lines under its area.
5. **The next task is opened without asking**: the chain's next task is set Open in the
   same commit if it waited only for this one and has its §7 notes. When its file is not yet
   written (§6 point 5), it is written from the chain's list and cold read (§7) without asking,
   and set Open when the cold read found nothing that needs the owner.
6. The step's row in `plans/`: "awaiting the owner's hand check" where one applies (§10).
7. Commit (§2). The answer ends with the next task, not with a question.

## 10. The Owner's Hand Check
The order: the Done commit (§9), the owner's hand check where one applies, then a commit with its
result.
1. **A fix found in the hand check** is a log row in its task; a failed point is reproduced before a
   task is written (§6).
2. **The step's row in `plans/`** says "done" only after the hand check (ADR 0017 §7). **It stays
   short**: order, ADR, step, task chain, one short status, short "Content" and "Can
   start". The status is written over, not added to; when done, e.g.
   `done, hand-checked by the owner 2026-12-08 (K-Q52–K-Q68, ADR 0030 §5.5)`. Cold reads,
   hand-check points, backlog sorts and measurements go in the task logs, decisions in the ADR,
   leftovers as §9 says; none in the row.
3. **The README's Planned list**: when the check finishes an item's last step, remove it
   in the commit that records the check, and add it to "What it does" or the status box if worth
   naming.
4. **Backlog sort after each hand check**: the reviewer sorts the items the step's tasks added to
   `known-limits.md` and `backlog.md` and what the check found.
   - **Accepted for good is the normal outcome** of a known limit: marked
     "Accepted for good, <date>", it moves to `known-limits-accepted.md` under the same area and is
     not asked about again unless seen in use; it can still become a task then.
   - **A task only if** the owner has met it; or it can harm or lose data, or shows something
     wrong; or it is in the way of what the owner does every day.
   - **Small faults are gathered** in at most one task per step, or corrected the next time that
     code is changed (the item says so). A serious fault, such as lost data, always gets a task of
     its own at once.
   - **The owner is shown only the doubtful items**, in Swedish, normally five at most, each
     with a proposal, and one line saying how many the reviewer proposes to accept; the whole list if the owner asks.
   - Removed or finished items are deleted, not struck. `known-limits.md` is otherwise read only by
     area, when a task there is written. One commit, after the owner's answer:
     `Backlog: sorted after <step>`.
5. **Known limits after an ADR**: when the check finishes an ADR's (or ADR part's) last
   step, the sort covers every item of that area in `known-limits.md`, not only the new ones, by
   the rules of point 4.
6. Commit (§2).

## 11. Push, `main` and Outside Pull Requests
1. **Push** (`git push origin main feature/gui-workspace`) only when the owner asks in the same turn.
   Never force-push or rewrite history; if a push would need it, stop and ask.
2. **Fast-forward `main`** (in the `main` worktree: `git merge --ff-only feature/gui-workspace`) only
   after the owner's explicit yes each time, saying what goes along.
3. **After a push,** check CI: `gh run list --limit 4`, `gh run view <id> --log-failed`.
4. **Pull requests from outside** are opened against `main`; nobody presses Merge on
   GitHub. Review against `CONTRIBUTING.md` and `AGENTS.md` §3–§8 (every commit signed off);
   `git fetch origin pull/<n>/head:pr-<n>`, then `git merge --no-ff pr-<n>` into
   `feature/gui-workspace` (commits kept, so GitHub later sees them in `main`); `.\tools\check.ps1`;
   commit after the owner's approval; a hand check, if needed, before `main` moves; then
   fast-forward and push as above, and GitHub marks it merged.

## 12. On Trial
New ways of working are tried on one task or chain before they become a rule in `README.md` or
§1–§11. Each says where it is tried and when it is judged; §3 lists them.

- **Issues for outside contributors** (2026-12-05, after pull requests #7, #8 and #11), tried on the
  reviews from now on. Judged after ten more such issues or on 2027-01-31, whichever is first: if
  contributors take them and they rarely need rewriting, they move to §9 and §11; otherwise struck.
  1. A review leftover that is small, not urgent, and needs no camera files, no knowledge of
     photography, no owner decision, ADR, hand check or change in `tools/` becomes a GitHub issue
     marked `good first issue`, not a line in `known-limits.md`, and is listed under "Reserved for
     outside contributors" in `backlog.md`.
  2. Two or three such issues are kept open; when one is solved, the reviewer proposes the next to
     the owner (more grow stale against the code). Each text is shown to the owner before it is
     published.
- **A walkthrough before the questions** (2026-12-13), tried on ADR 0028 L3–L7. Before a step's
  questions are written, the reviewer writes in Swedish, without technical terms, how a working day
  looks when the step is done, compared with the ADR's sketches; the owner approves it as the
  step's goal. A proposal that changes what the walkthrough describes says so in its own line. The
  hand check follows the walkthrough. Judged after L7's hand check: kept if it caught a deviation
  before the tasks, otherwise struck.
- **Tasks written against the code** (owner, 2026-12-19, after K9 grew from 12 tasks to 23 with
  up to four cold reads a task; replaces "Cold reads that end" of the same day), tried on T623 and
  K9b (T617, T618) and the step after them. Judged when that step is hand-checked: kept in §6–§7
  if no task needed a second cold read and no step grew without the owner's yes, otherwise changed
  or struck.
  1. A task's file is written only when the task before it is Done, against the code as it then
     is (§6 point 5).
  2. A task states what the user notices, what must never happen to the user's files, the tests
     that show it and the files it touches; about one page (4 kB) without its log. It names no
     function, type or signature beyond what §6 point 4 asks for, and the reviewer reads
     each name it gives in the code when writing it. The design is the task agent's.
  3. One cold read per task. It looks through §7 point 1's questions but reports only what stops
     the task, what could harm the user's files and what needs the owner's decision. When it finds
     something that stops the task, the reviewer shows the owner the simplest safe way, with what
     it costs the user, and the owner chooses; there is no second cold read.
  4. A question to the owner is about what the user sees or the safety of the files, in plain
     Swedish. Technical choices are the reviewer's and the task agent's. In every answer to the
     owner, a statement about how RawStride, the repository or the work stands today gives where
     the reviewer read it in that session (a file and line, or the command run); one without a
     source is an assumption and is said to be one.
  5. No task is added to a step or split without the owner's yes, and never because of an
     estimate of how long it takes.
