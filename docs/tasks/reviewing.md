# The Reviewer's Working Rules

Standing rules the owner has given the reviewer (`AGENTS.md` §1), for every session in that role,
whichever account or tool it runs in. `AGENTS.md`, `CLAUDE.md` and this folder's `README.md` come
first. A task agent does not need this file.

Where the work stands is not written here: open tasks and the next free number are in `README.md`,
the next step in `plans/`, mainly `adr-0018-0025-steps.md`, and what was done in `git log`.

**How to use this file** (owner, 2026-12-07): §1, §2, §4 and §5 hold for the whole session. The
other sections are checklists, one per occasion; at that occasion, go through its list point by
point. §3 is done at the start of every session.

| Occasion | Section |
|---|---|
| Every session, all the time | §1 Always, §4 Agents and tools, §5 Running the checks |
| Every commit | §2 |
| The start of a session | §3 |
| Writing a task | §6 |
| A cold read, a chain review | §7 |
| Reviewing a run | §8 |
| Done | §9 |
| The owner's hand check | §10 |
| Push, `main`, outside pull requests | §11 |
| A rule on trial | §12 |

## 1. Always
- The owner does not program. Answer in Swedish, briefly, and run git for the owner.
- **A new session:** when the next request is a different track (a new ADR step, tooling, an
  analysis) or the conversation has grown long, say unasked at the end of the answer that it is a
  good time for a new session, with a short start text (what to read: `README.md`, the plan in
  `plans/`). Not after every committed task within a chain (owner, 2026-12-03). Such an answer ends
  with the start text and asks no question of its own: what is to be decided goes into the start
  text, so it is clear that the owner moves to the new session at once (owner, 2026-12-07).
- **Asking:** ask only about what is the owner's: a decision, a hand check, a push, a subagent
  beyond the cold read, or the next ADR part's questions (owner, 2026-12-03). The rest is done
  without asking, as the checklists say.
- **An ADR is approved** when the owner approves all its remaining proposals: mark it accepted in
  the same change and say so. If something still needs a separate decision, first say exactly what
  (owner, 2026-11-11). When an accepted ADR is placed in `plans/adr-0018-0025-steps.md`, its item is
  added to the root `README.md`'s "Planned" list in the same commit (§10, owner, 2026-11-22).
- **Owner decisions** (decisions, approved Q proposals, changed requirements) are written into the
  ADR or requirement they change, with the date, before the task is Done, not only into the task's
  log (`AGENTS.md` §6).
- **Not raised unasked:** D1 (the XMP namespace of `Cleared`, ADR 0007 §17,
  `plans/adr-0007-milestone-8-steps.md`); ADR 0017 U17-Q4–Q7; and `public-release.md` R9 (test
  images: all in the owner's test data folder are the owner's own and may be released after their
  metadata is checked; the owner is thinking about how to store them). The owner proposes releases;
  the reviewer does not suggest one (2026-11-27).

## 2. Every Commit
- [ ] The commit is local, on `feature/gui-workspace`, after the owner's approval (`AGENTS.md` §2).
      A Done commit has that approval in advance (§9).
- [ ] Code changed: `.\tools\check.ps1` is all OK, checked as §5 says.
- [ ] Documents only (ADRs, tasks, backlog): no `check.ps1`. Search the staged diff for what
      `check.ps1`'s personal-data step refuses (`AGENTS.md` §2); session scratchpad paths and tool
      paths are the usual hits:
      `git diff --staged | grep -inE '[a-z]:[\\/]+users[\\/]+[a-z0-9._-]|/[a-z]/users/[a-z0-9._-]|[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}'`.
- [ ] **Message form** (owner, 2026-11-24): a subject of at most about 72 characters naming the task
      or step and what happened (Open, done, hand-checked, written, decided), for example
      `T304 done: the metadata window in two columns`, so `git log --oneline` reads as a list; an
      empty line; then a body wrapped at about 100 characters: files and what changed, the check's
      result, the personal-data search. Older messages stay as they are.
- [ ] No `Co-Authored-By` or other tool attribution line (owner, 2026-11-11), even when the tool
      suggests one.

## 3. The Start of a Session
Before the owner's first request is taken up (owner, 2026-12-07), after `CLAUDE.md` §1:

- [ ] List for the owner, in Swedish, one short line each, what is open ("none" when nothing is):
  1. **Rules on trial:** each item of §12, where it is tried, and whether its judgement is due.
  2. **Hand checks waiting:** the steps whose row says "awaiting the owner's hand check"
     (`grep -rn "awaiting the owner's hand check" docs/tasks/plans/`; the lines that only explain
     the rule are not steps).
  3. **Commits not pushed:** after `git fetch origin`,
     `git log --oneline origin/feature/gui-workspace..feature/gui-workspace` and
     `git log --oneline origin/main..main`; and how many commits `main` lags
     (`git log --oneline main..feature/gui-workspace`).
  4. **Open issues and pull requests:** `gh issue list --state open` and `gh pr list --state open`.
  5. **Decisions waiting for the owner:** tasks in `README.md`'s "Open tasks" that are Blocked on a
     decision (not only on an earlier task), ADRs not yet accepted
     (`grep -n "^- Status:" docs/adr/*.md`), and questions an earlier session left for the owner
     in a task's log or a step's row. Not the items of §1 "Not raised unasked", and not the whole
     of `backlog.md`.
- [ ] Then take up the owner's request. The list is information; it asks nothing unless one of its
      items is due (a judgement in §12, a push the owner asked for earlier).

## 4. Agents and Tools
- Ask before starting any subagent (read-throughs, chain reviews, code reviews) and say how many. A
  plan row or a rule that says "a fresh agent" is not the owner's yes. **Exception:** a cold read of
  a task, one fresh agent per task, is always allowed (owner, 2026-11-20).
- Changes to tools and checks (`tools/`, CI, Dependabot, lint settings) go through a task in this
  folder, never a direct edit in a session, however small (owner, 2026-11-14).
- `gh` is installed and signed in (used in §3 and §11).

## 5. Running the Checks
- Run only the required tests: `check.ps1` and the `PW_TESTDATA` tests the task's "Done when" names.
  Ask first for anything else (ignored tests, extra runs), saying what it would show and roughly how
  long it takes (owner, 2026-11-28).
- One `check.ps1` at a time, and none while an agent is working: it overwrites the shared
  `test-output.txt`.
- `check.ps1` can say "clippy: OK" with warnings left. Also run
  `grep -n "^warning" test-output.txt | grep -v "raw-decode-bench\|allowed warnings"`; the
  incremental cache's "hard linking files … failed" on Windows is not a code warning.
- **The ignored tests are not run twice on the same code** (owner, 2026-11-30). Before changing
  anything, compare the log row's `Tested state` lines for the ignored run with
  `.\tools\test-state.ps1`. The code is the same when `files` is equal and either `HEAD` is equal or
  `git diff <the log's HEAD> HEAD -- . ':(exclude)docs' ':(exclude)*.md'` is empty.
  - Same code, and the run was `Mode: ignored`, `PW_TESTDATA: set`, all OK and
    `unchanged during the run`: run only the ignored tests the task adds or changes, by name.
  - Code differs, or the state is `unknown`, missing or `CHANGED`: run the ignored tests of the
    changed parts again, and the whole ignored run if the safe write in `pw-metadata` is touched.
  - The ordinary `.\tools\check.ps1` is always run by the reviewer.

## 6. Writing a Task (owner and reviewer)

### Before the tasks
- [ ] **Edge cases before the tasks** (owner, 2026-11-24): each proposal for an ADR part's
      questions also answers, where it applies: one image and many marked images (a batch); the
      import; a file without the value used (for example no capture time); a write that fails
      halfway, for one image and in a batch; a value read from the file versus one the user typed;
      and what the user sees when it goes wrong. A case that needs the owner's choice becomes a
      question of its own, so it is settled before the tasks are written.
- [ ] **A failed hand-check point is reproduced before a task is written** (owner, 2026-12-03): ask
      for the file names, the folder and the steps, try it on copies, and write a task only when the
      fault is seen or its cause is in the code.

### The task file
- [ ] **Number:** the next free number (`README.md`, "Writing a task").
- [ ] **File:** `docs/tasks/T246-<a-few-words>.md`; three digits, lower case, words joined by `-`.
- [ ] **Index:** a row in "Open tasks" in `README.md`, its status kept in step with the file's
      heading.
- [ ] **Size** (owner, 2026-11-15): one task is one layer (a C++ shim or a core crate, or the shell
      in `pw-loupe`), about eight files at most, with one result the owner can check by hand or a
      test can show. A step that needs more is split. A latency measurement and a new panel are not
      in the same task.
- [ ] **Model** (owner, 2026-11-25): a `Model:` line, `Sonnet` or `Opus` with a one-line reason, set
      when the task is written (with the cold read) and repeated in the "Open tasks" row.
  - **Sonnet** only if all hold: one layer; at most about four files; files and functions named;
    tests to add specified; no design choice left; the cold read found no gaps; no Opus case.
  - **Opus** if any holds: the C++ shim or FFI; the safe write in `pw-metadata`; concurrency,
    cancellation or state machines; more than one crate or more than about eight files; the cold
    read or chain review found contradictions with the code; or the work is a review, an ADR, a
    cold read or a chain review rather than an implementation.
- [ ] **Limits and interface tests** (owner, 2026-12-07, after T435, T436 and T445): a task that
      compares numbers with a limit says how exact the comparison is, for example a tolerance and
      its value. A test of behaviour in the interface goes through the key, the menu or the drawing,
      not by calling the inner function.
- [ ] **Chains:** a split step is written as a chain at once, the later tasks "Blocked: waits for
      T<nnn>" until the one before is Done. The step's row in `plans/` names the whole chain.
      Writing the last task's file first finds gaps before code is written.
- [ ] **Codex tasks** (owner, 2026-11-25): the owner may give a task to Codex. It has the usual
      `Model:` line; the owner picks the matching Codex model, and the task names none. The task's
      Rules also forbid `git commit`, `add`, `stash`, `reset` and `checkout` and new branches
      (`README.md`, rule 8), and tell Codex not to touch `docs/test-inventory.md`.
- [ ] Then the cold read (§7), before the task is set Open.

Skeleton (leave out the fields that do not apply):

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

## 7. A Cold Read and a Chain Review
- [ ] **A cold read before Open** (owner, 2026-11-15): a fresh agent, with none of the reviewer's
      history, reads only `AGENTS.md`, `README.md` and the task's file and answers: can the task be
      done with only the named files and points; what is missing, unclear or contradicts the code;
      which other files would have to change; and how the user reaches each new command and text in
      every view where it should work, checked against the code (owner, 2026-12-07). It changes
      nothing. One agent per task needs no question (§4).
- [ ] The reviewer fixes the task's text (or asks the owner) and notes it in the log ("Cold read:
      …", what was changed). The `Model:` line is set or checked now (§6).
- [ ] **A review of the whole chain** (owner, 2026-11-17): a chain whose tasks work together across
      layers or in time (the metadata worker and the shell, moving or deleting files, the safe
      write, anything that runs while the user keeps working) is read as a whole by a fresh agent
      before its first task is set Open, after each task's cold read. It reads `AGENTS.md`,
      `README.md` and every task file of the chain and answers: what happens between the tasks
      (order, two things at once, a step that fails halfway, an undo), and what no single task
      covers. This agent is asked for (§4).
- [ ] The reviewer fixes the tasks (or asks the owner) and notes it in the first task's log ("Chain
      review: …").
- [ ] **Before the next task of a chain is set Open,** check its log for "Cold read:" (and "Chain
      review:" in a chain's first task); if missing, do it, and set Open only after the text is
      fixed (owner, 2026-11-22).
- [ ] **Running at the same time:** two tasks may run at the same time only if they change
      different functions; `check.ps1` is run by one at a time, and each task is reviewed and
      committed on its own, one commit per task. **A Codex task** (owner, 2026-11-25) runs alone:
      no Codex task runs while the reviewer or another agent edits files, and none starts before
      the previous task is committed. Codex works like any task agent in
      `C:\Development\PhotoWorkflow-GUI` on `feature/gui-workspace`, never in a worktree of its own.

## 8. Reviewing a Run
- [ ] `.\tools\check.ps1` run by the reviewer, and the `PW_TESTDATA` tests the task's "Done when"
      names, as §5 says (clippy warnings searched, ignored tests not run twice on the same code).
- [ ] **Codex's sandbox** (owner, 2026-12-03): in it ExifTool does not start and `cargo audit`
      cannot take its lock, so `check.ps1` fails there. Codex runs it outside the sandbox with
      `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` for the process, and says so in its log row.
- [ ] The diff is reviewed against the task's file, `README.md` and `AGENTS.md`.
- [ ] **An extra code review for large or risky tasks:** a task that changes the C++ shim, the safe
      write (`pw-metadata`), more than one crate, or more than about eight files also gets an
      independent review of the diff (`/code-review` or a fresh review agent, asked for as §4 says)
      before the owner is asked to approve. Its findings and what was done with them go in the
      log's review row.
- [ ] **Files outside the task's list:** the task was too big or its list was guessed: note it in
      the log, and split the next one (owner, 2026-11-15).
- [ ] **A Sonnet task** that needs files outside its list, or where `check.ps1` fails twice on the
      same thing, is moved to Opus and the log says so (owner, 2026-11-25).
- [ ] **A Codex task** leaves `docs/test-inventory.md` as it is, as expected. The reviewer updates
      the crate's row and the total from `test-output.txt` and notes it in the Done row, without
      remarking on it (owner, 2026-11-26).

## 9. Done
When the review approves the task and `.\tools\check.ps1` is all OK (and any `PW_TESTDATA` run the
task's "Done when" names), the reviewer sets the task Done and commits on `feature/gui-workspace`.
The owner has given the approval of `AGENTS.md` §2 for this commit in advance (owner, 2026-11-17):
do not ask.

- [ ] **Owner decisions** from the task are in their ADR or requirement (§1).
- [ ] **Leftovers:** everything the log calls left, not covered, noted or not changed gets a home: a
      new task; the section "Taken up when a step is written" in `plans/` (something a planned step
      must take up; owner, 2026-12-07); `known-limits.md`, under its area (accepted, a task only if
      seen in use); `backlog.md` (needs the owner's decision, an ADR or a dependency); or a line in
      `docs/test-inventory.md`. The Done row says where. A done task's log is not read again, so
      nothing may live only there.
- [ ] The Done row in the log.
- [ ] `git mv` the file to `done/`, and move its row to `done/README.md`.
- [ ] **The change log** (owner, 2026-11-20, ADR 0031 RL-Q3): a task that changes what a user sees
      or gets (a feature, a fix, a changed file format, a new requirement on the PC) adds one line
      for users, in English, under `## [Unreleased]` in `CHANGELOG.md` ("Keep a Changelog" groups:
      Added, Changed, Fixed, Removed), in the same commit. Tasks that change only tests, tools, CI
      or documents get none. At a release the section is renamed (`docs/distribution.md`, "Making a
      release").
- [ ] **The next task is opened without asking** (owner, 2026-12-03): the next task of the chain is
      set Open in the same commit if it waited only for this task and has its log notes (§7).
- [ ] The step's row in `plans/` says "awaiting the owner's hand check" where one applies (§10).
- [ ] Commit as §2 says.
- [ ] The answer ends with which task is next and its model, not with a question.

## 10. The Owner's Hand Check
The order of a reviewed task: (1) the Done commit (§9); (2) the owner's hand check, where one
applies; (3) a new commit with the hand check's result.

- [ ] **A fix found in the hand check** is a log row in the task it belongs to. A failed point is
      reproduced before a task is written (§6).
- [ ] **The step's row in `plans/`** says "done" only after the owner's hand check (ADR 0017 §7);
      until then "awaiting the owner's hand check".
- [ ] **A step's row stays short** (owner, 2026-12-07): it holds the order, the ADR, the step, the
      task chain, one short status and short "Content" and "Can start" cells. While the step runs,
      the status is written over, not added to. When the step is done, the status becomes for
      example `done, hand-checked by the owner 2026-12-08 (K-Q52–K-Q68, ADR 0030 §5.5)`. Cold reads,
      hand-check points, backlog sorts and measurements go in the task logs, owner decisions in the
      ADR (`AGENTS.md` §6), leftovers where §9 "Leftovers" says; none of them in the row.
- [ ] **The README's Planned list** (owner, 2026-11-22): the root `README.md`'s "Planned" section
      lists the features with an accepted ADR and a place in `plans/adr-0018-0025-steps.md`, in the
      plan's order. When the hand check finishes an item's last step, remove the item in the commit
      that records the check, and add it to "What it does" or the status box if it is worth naming.
      (An item is added when its ADR is placed in the plan, §1.)
- [ ] **The backlog is sorted after each hand check** (owner, 2026-11-17, changed 2026-11-21): go
      through with the owner the items that step's tasks added to `known-limits.md` and
      `backlog.md`, and anything the hand check found: each becomes a task, stays, or is removed. A
      removed or finished item is deleted, not struck (git history and `done/` keep it).
      `known-limits.md` is not read through at every hand check, only its area when a task there is
      written. One commit: `Backlog: sorted after <step>`.
- [ ] **Known limits after an ADR** (owner, 2026-11-24): when the hand check finishes an ADR's (or
      ADR part's) last step, the sort also goes through every item of that area in
      `known-limits.md`, not only the new ones. Each becomes a task, is removed, or is accepted for
      good (marked "Accepted for good, <date>"). An accepted item is not asked about again or taken
      up unless seen in use, and moves to `known-limits-accepted.md` under the same area in the
      sort's commit (owner, 2026-12-01).
- [ ] Commit as §2 says.

## 11. Push, `main` and Outside Pull Requests
- [ ] **Push** (`git push origin main feature/gui-workspace`) only when the owner asks for it in the
      same turn. Never force-push or rewrite history; if a push would need it, stop and ask.
- [ ] **Fast-forward `main`** (in the `main` worktree: `git merge --ff-only feature/gui-workspace`)
      only after the owner's explicit yes each time, saying what goes along.
- [ ] **After a push,** check CI with `gh run list --limit 4` and `gh run view <id> --log-failed`.
- [ ] **Pull requests from outside** (owner, 2026-11-20) are opened against `main`; nobody presses
      Merge on GitHub.
  - Review against `CONTRIBUTING.md` and `AGENTS.md` §3–§8 (every commit signed off).
  - `git fetch origin pull/<n>/head:pr-<n>`, then `git merge --no-ff pr-<n>` into
    `feature/gui-workspace` (commits kept as they are, so GitHub sees them in `main` later).
  - Run `.\tools\check.ps1`, and commit only after the owner's approval.
  - A change that needs a hand check gets it before `main` moves.
  - `main` is fast-forwarded and pushed as above; GitHub then marks the pull request merged.

## 12. On Trial
New ways of working are tried on one task or chain before they become a rule in `README.md` or
§1–§11 (owner, 2026-11-28). Each item says where it is tried and when it is judged. §3 lists them
at the start of every session.

- **The write chain's check question** (owner, 2026-12-01): before the owner approves a chain that
  writes to the user's files, the reviewer answers in the chain's first task, at its chain review:
  (1) after the write, which views, caches and kept values must read the file again, and which do;
  (2) what happens to images of a tab that is not shown; (3) how much the write adds to a worker's
  queue, and where its limit is. Tried on ADR 0032 H1 (T425–T430), where all three answers were
  "unchanged", but H1 changed no behaviour; prolonged to ADR 0030 K5 (owner, 2026-12-07): the
  reviewer answers it in T481's log before T481 is set Open. Judged when K5 is done: if the
  question found something that would otherwise have come up only at the review, it moves to §7
  as a rule; otherwise it is struck from here.

- **Issues for outside contributors** (owner, 2026-12-05, after pull requests #7, #8 and #11).
  Tried on the reviews from now on. Judged when ten more issues have been opened this way, or on
  2027-01-31, whichever comes first: if contributors take them and they rarely need rewriting, the
  items move to §9 and §11 as rules; otherwise they are struck from here.
  1. A leftover from a review that is small, not urgent, and can be done without camera files,
     without knowing photography, and without the owner's decision, an ADR, a hand check or a
     change in `tools/` becomes a GitHub issue marked `good first issue`, not a line in
     `known-limits.md`. It is listed under "Reserved for outside contributors" in `backlog.md`.
  2. Two or three such issues are kept open. When one is solved, the reviewer proposes the next to
     the owner; with more open, they grow stale against the code. The text of each is shown to the
     owner before it is published.
