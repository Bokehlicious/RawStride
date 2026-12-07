# The Reviewer's Working Rules

Standing rules the owner has given the reviewer (`AGENTS.md` §1), for every session in that role,
whichever account or tool it runs in. `AGENTS.md`, `CLAUDE.md` and this folder's `README.md` come
first. A task agent does not need this file.

Where the work stands is not written here: open tasks and the next free number are in `README.md`,
the next step in `plans/`, mainly `adr-0018-0025-steps.md`, and what was done in `git log`.

## 1. Talking with the owner
- The owner does not program. Answer in Swedish, briefly, and run git for the owner.
- When the next request is a different track (a new ADR step, tooling, an analysis) or the
  conversation has grown long, say unasked at the end of the answer that it is a good time for a new
  session, with a short start text (what to read: `README.md`, the plan in `plans/`). Not after every
  committed task within a chain (owner, 2026-12-03).
- When the owner approves all of an ADR's remaining proposals, the ADR is approved: mark it accepted
  in the same change and say so. If something still needs a separate decision, first say exactly what
  (owner, 2026-11-11).
- Not raised unasked: D1 (the XMP namespace of `Cleared`, ADR 0007 §17,
  `plans/adr-0007-milestone-8-steps.md`); ADR 0017 U17-Q4–Q7; and `public-release.md` R9 (test
  images: all in the owner's test data folder are the owner's own and may be released after their
  metadata is checked; the owner is thinking about how to store them). The owner proposes releases;
  the reviewer does not suggest one (2026-11-27).

## 2. The order of a reviewed task
1. **Done commit:** when the review approves the task and `.\tools\check.ps1` is all OK (and any
   `PW_TESTDATA` run the task's "Done when" names), the reviewer sets the task Done (log row,
   `git mv` to `done/`, its row moved to `done/README.md`, leftovers given a home, §6) and commits on
   `feature/gui-workspace`. The owner has given the approval of `AGENTS.md` §2 for this commit in
   advance (owner, 2026-11-17): do not ask.
2. **The owner's hand check**, where one applies.
3. **A new commit** with the hand check's result.

- Before the next task of a chain is set Open, check its log for "Cold read:" (and "Chain review:"
  in a chain's first task); if missing, do it, and set Open only after the text is fixed (owner,
  2026-11-22).
- **The next task is opened without asking** (owner, 2026-12-03): at a task's Done, the next task of
  its chain is set Open in the same commit if it waited only for that task and has those log notes.
  The answer then ends with which task is next and its model, not with a question. Ask only about
  what is the owner's: a decision, a hand check, a push, a subagent beyond the cold read, or the next
  ADR part's questions.
- **A failed hand-check point is reproduced before a task is written** (owner, 2026-12-03): ask for
  the file names, the folder and the steps, try it on copies, and write a task only when the fault is
  seen or its cause is in the code.
- A commit that changes documents only (ADRs, tasks, backlog) needs no `check.ps1`. Before it, search
  the staged diff for what `check.ps1`'s personal-data step refuses (`AGENTS.md` §2); session
  scratchpad paths and tool paths are the usual hits:
  `git diff --staged | grep -inE '[a-z]:[\\/]+users[\\/]+[a-z0-9._-]|/[a-z]/users/[a-z0-9._-]|[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}'`.
- Commit messages have no `Co-Authored-By` or other tool attribution line (owner, 2026-11-11), even
  when the tool suggests one.
- **Commit message form** (owner, 2026-11-24): a subject of at most about 72 characters naming the
  task or step and what happened (Open, done, hand-checked, written, decided), for example
  `T304 done: the metadata window in two columns`, so `git log --oneline` reads as a list; an empty
  line; then a body wrapped at about 100 characters: files and what changed, the check's result, the
  personal-data search. Older messages stay as they are.

## 3. Checking a run
- `check.ps1` can say "clippy: OK" with warnings left. Also run
  `grep -n "^warning" test-output.txt | grep -v "raw-decode-bench\|allowed warnings"`; the
  incremental cache's "hard linking files … failed" on Windows is not a code warning.
- Run only the required tests: `check.ps1` and the `PW_TESTDATA` tests the task's "Done when" names.
  Ask first for anything else (ignored tests, extra runs), saying what it would show and roughly how
  long it takes (owner, 2026-11-28).
- One `check.ps1` at a time, and none while an agent is working: it overwrites the shared
  `test-output.txt`.
- **The ignored tests are not run twice on the same code** (owner, 2026-11-30). Before changing
  anything, compare the log row's `Tested state` lines for the ignored run with
  `.\tools\test-state.ps1`. The code is the same when `files` is equal and either `HEAD` is equal or
  `git diff <the log's HEAD> HEAD -- . ':(exclude)docs' ':(exclude)*.md'` is empty.
  - Same code, and the run was `Mode: ignored`, `PW_TESTDATA: set`, all OK and
    `unchanged during the run`: run only the ignored tests the task adds or changes, by name.
  - Code differs, or the state is `unknown`, missing or `CHANGED`: run the ignored tests of the
    changed parts again, and the whole ignored run if the safe write in `pw-metadata` is touched.
  - The ordinary `.\tools\check.ps1` is always run by the reviewer.
- A task done by Codex leaves `docs/test-inventory.md` as it is, as expected. The reviewer updates
  the crate's row and the total from `test-output.txt` and notes it in the Done row, without
  remarking on it (owner, 2026-11-26).

## 4. Agents and tools
- Ask before starting any subagent (read-throughs, chain reviews, code reviews) and say how many. A
  plan row or a rule that says "a fresh agent" is not the owner's yes. **Exception:** a cold read of
  a task, one fresh agent per task, is always allowed (owner, 2026-11-20).
- Changes to tools and checks (`tools/`, CI, Dependabot, lint settings) go through a task in this
  folder, never a direct edit in a session, however small (owner, 2026-11-14).
- `gh` is installed and signed in: check CI after a push with `gh run list --limit 4` and
  `gh run view <id> --log-failed`.

## 5. Push and `main`
- Push (`git push origin main feature/gui-workspace`) only when the owner asks for it in the same
  turn. Never force-push or rewrite history; if a push would need it, stop and ask.
- Fast-forward `main` (in the `main` worktree: `git merge --ff-only feature/gui-workspace`) only
  after the owner's explicit yes each time, saying what goes along.
- **Pull requests from outside** (owner, 2026-11-20) are opened against `main`; nobody presses Merge
  on GitHub. Review against `CONTRIBUTING.md` and `AGENTS.md` §3–§8 (every commit signed off),
  `git fetch origin pull/<n>/head:pr-<n>`, then `git merge --no-ff pr-<n>` into
  `feature/gui-workspace` (commits kept as they are, so GitHub sees them in `main` later), run
  `.\tools\check.ps1`, and commit only after the owner's approval. A change that needs a hand check
  gets it before `main` moves. `main` is fast-forwarded and pushed as above; GitHub then marks the
  pull request merged.

## 6. Writing a Task (owner and reviewer)

### Before the tasks
- **Edge cases before the tasks** (owner, 2026-11-24): each proposal for an ADR part's questions also
  answers, where it applies: one image and many marked images (a batch); the import; a file without
  the value used (for example no capture time); a write that fails halfway, for one image and in a
  batch; a value read from the file versus one the user typed; and what the user sees when it goes
  wrong. A case that needs the owner's choice becomes a question of its own, so it is settled before
  the tasks are written.
- **Owner decisions** (decisions, approved Q proposals) are written into the ADR or requirement they
  change before the task is Done, not only into the task's log (`AGENTS.md` §6).

### The task file
- **File:** `docs/tasks/T246-<a-few-words>.md`; three digits, lower case, words joined by `-`.
- **Index:** add a row to "Open tasks" in `README.md` and keep its status in step with the file's
  heading.
- **Size** (owner, 2026-11-15): one task is one layer (a C++ shim or a core crate, or the shell in
  `pw-loupe`), about eight files at most, with one result the owner can check by hand or a test can
  show. A step that needs more is split. A latency measurement and a new panel are not in the same
  task. If the agent must change files outside the task's list, the task was too big or its list was
  guessed: note it in the log, and split the next one.
- **Model** (owner, 2026-11-25): every task has a `Model:` line, `Sonnet` or `Opus` with a one-line
  reason, set when the task is written (with the cold read) and repeated in the "Open tasks" row.
  - **Sonnet** only if all hold: one layer; at most about four files; files and functions named;
    tests to add specified; no design choice left; the cold read found no gaps; no Opus case.
  - **Opus** if any holds: the C++ shim or FFI; the safe write in `pw-metadata`; concurrency,
    cancellation or state machines; more than one crate or more than about eight files; the cold
    read or chain review found contradictions with the code; or the work is a review, an ADR, a cold
    read or a chain review rather than an implementation.
  - A Sonnet task that needs files outside its list, or where `check.ps1` fails twice on the same
    thing, is moved to Opus and the log says so.
- **Chains:** a split step is written as a chain at once, the later tasks "Blocked: waits for T<nnn>"
  until the one before is Done. The step's row in `plans/` names the whole chain. Writing the last
  task's file first finds gaps before code is written.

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

### Before Open and while it runs
- **A cold read before Open** (owner, 2026-11-15): a fresh agent, with none of the reviewer's
  history, reads only `AGENTS.md`, `README.md` and the task's file and answers: can the task be done
  with only the named files and points; what is missing, unclear or contradicts the code; which other
  files would have to change. It changes nothing. The reviewer fixes the task's text (or asks the
  owner) and notes it in the log ("Cold read: …", what was changed).
- **A review of the whole chain** (owner, 2026-11-17): a chain whose tasks work together across
  layers or in time (the metadata worker and the shell, moving or deleting files, the safe write,
  anything that runs while the user keeps working) is read as a whole by a fresh agent before its
  first task is set Open, after each task's cold read. It reads `AGENTS.md`, `README.md` and every
  task file of the chain and answers: what happens between the tasks (order, two things at once, a
  step that fails halfway, an undo), and what no single task covers. The reviewer fixes the tasks (or
  asks the owner) and notes it in the first task's log ("Chain review: …").
- **Parallel tasks:** two tasks may run at the same time only if they change different functions.
  `check.ps1` is run by one at a time, and each task is reviewed and committed on its own, one commit
  per task.
- **Codex tasks** (owner, 2026-11-25): the owner may give a task to Codex. It has the usual `Model:`
  line; the owner picks the matching Codex model, and the task names none. Codex works like any task
  agent in `C:\Development\PhotoWorkflow-GUI` on `feature/gui-workspace`, never in a worktree of its
  own. **One agent at a time:** no Codex task runs while the reviewer or another agent edits files,
  and none starts before the previous task is committed.
  - The task's Rules also forbid `git commit`, `add`, `stash`, `reset` and `checkout` and new
    branches (`README.md`, rule 8), and tell Codex not to touch `docs/test-inventory.md`.
  - The reviewer runs `.\tools\check.ps1`, reviews the diff, commits and updates
    `docs/test-inventory.md`.
  - **Codex's sandbox** (owner, 2026-12-03): in it ExifTool does not start and `cargo audit` cannot
    take its lock, so `check.ps1` fails there. Codex runs it outside the sandbox with `LC_ALL`,
    `LC_CTYPE` and `LANG` set to `C` for the process, and says so in its log row.

### Review and Done
- **An extra code review for large or risky tasks:** a task that changes the C++ shim, the safe write
  (`pw-metadata`), more than one crate, or more than about eight files also gets an independent
  review of the diff (`/code-review` or a fresh review agent) before the owner is asked to approve.
  Its findings and what was done with them go in the log's review row.
- **Leftovers:** before a task is set Done, everything its log calls left, not covered, noted or not
  changed gets a home: a new task; the section "Taken up when a step is written" in `plans/`
  (something a planned step must take up; owner, 2026-12-07); `known-limits.md`, under its area (accepted, a task only if seen in use); `backlog.md`
  (needs the owner's decision, an ADR or a dependency); or a line in `docs/test-inventory.md`. The
  Done row says where. A done task's log is not read again, so nothing may live only there.
- **When it is Done and committed:** `git mv` the file to `done/`, move its row to `done/README.md`.
- **The change log** (owner, 2026-11-20, ADR 0031 RL-Q3): at the Done of a task that changes what a
  user sees or gets (a feature, a fix, a changed file format, a new requirement on the PC), add one
  line for users, in English, under `## [Unreleased]` in `CHANGELOG.md` ("Keep a Changelog" groups:
  Added, Changed, Fixed, Removed), in the same commit. Tasks that change only tests, tools, CI or
  documents get none. At a release the section is renamed (`docs/distribution.md`, "Making a
  release").
- **The README's Planned list** (owner, 2026-11-22): the root `README.md`'s "Planned" section lists
  the features with an accepted ADR and a place in `plans/adr-0018-0025-steps.md`, in the plan's
  order. When an ADR is accepted and placed there, add its item in the same commit. When the owner's
  hand check finishes an item's last step, remove the item in the commit that records the check, and
  add it to "What it does" or the status box if it is worth naming.

### After the hand check
- **Hand check:** a step's row in `plans/` says "done" only after the owner's hand check (ADR 0017
  §7); until then "awaiting the owner's hand check". A fix found in the hand check is a log row in
  the task it belongs to.
- **A step's row stays short** (owner, 2026-12-07): it holds the order, the ADR, the step, the task
  chain, one short status and short "Content" and "Can start" cells. While the step runs, the
  status is written over, not added to. When the step is done, the status becomes for example
  `done, hand-checked by the owner 2026-12-08 (K-Q52–K-Q68, ADR 0030 §5.5)`. Cold reads, hand-check
  points, backlog sorts and measurements go in the task logs, owner decisions in the ADR (`AGENTS.md` §6),
  leftovers where "Leftovers" above says; none of them in the row.
- **The backlog is sorted after each hand check** (owner, 2026-11-17, changed 2026-11-21): go through
  with the owner the items that step's tasks added to `known-limits.md` and `backlog.md`, and
  anything the hand check found: each becomes a task, stays, or is removed. A removed or finished
  item is deleted, not struck (git history and `done/` keep it). `known-limits.md` is not read
  through at every hand check, only its area when a task there is written. One commit:
  `Backlog: sorted after <step>`.
- **Known limits after an ADR** (owner, 2026-11-24): when the hand check finishes an ADR's (or ADR
  part's) last step, the sort also goes through every item of that area in `known-limits.md`, not
  only the new ones. Each becomes a task, is removed, or is accepted for good (marked "Accepted for
  good, <date>"). An accepted item is not asked about again or taken up unless seen in use, and moves
  to `known-limits-accepted.md` under the same area in the sort's commit (owner, 2026-12-01).

## 7. On Trial
New ways of working are tried on one task or chain before they become a rule in `README.md` or §1–§6
(owner, 2026-11-28). Each item says where it is tried and when it is judged.

- **The write chain's check question** (owner, 2026-12-01): before the owner approves a chain that
  writes to the user's files, the reviewer answers in the chain's first task, at its chain review:
  (1) after the write, which views, caches and kept values must read the file again, and which do;
  (2) what happens to images of a tab that is not shown; (3) how much the write adds to a worker's
  queue, and where its limit is. Tried on the next chain that writes to the user's files. Judged when
  that chain is done: if the question found something that would otherwise have come up only at the
  review, it moves to §6 as a rule; otherwise it is struck from here.

- **Returns after review** (owner, 2026-12-05, after T435 and T436). Tried on the next chain that
  has a numeric limit or a new command; T437 tries items 1 and 2. Judged when that chain is done:
  an item that prevented a return, or would have, moves to §2 or §6 as a rule; otherwise it is
  struck from here.
  1. A task that compares numbers with a limit says how exact the comparison is, for example a
     tolerance and its value.
  2. A review finding keeps the independent review's example word for word. Before the task is sent
     back, the reviewer looks for the same fault in sibling places and lists them all at once.
  3. The cold read answers how the user reaches each new command and text in every view where it
     should work, checked against the code.
  4. A test of behaviour in the interface goes through the key, the menu or the drawing, not by
     calling the inner function.

- **Issues for outside contributors** (owner, 2026-12-05, after pull requests #7, #8 and #11).
  Tried on the reviews from now on. Judged when ten more issues have been opened this way, or on
  2027-01-31, whichever comes first: if contributors take them and they rarely need rewriting, the
  items move to §5 as rules; otherwise they are struck from here.
  1. A leftover from a review that is small, not urgent, and can be done without camera files,
     without knowing photography, and without the owner's decision, an ADR, a hand check or a
     change in `tools/` becomes a GitHub issue marked `good first issue`, not a line in
     `known-limits.md`. It is listed under "Reserved for outside contributors" in `backlog.md`.
  2. Two or three such issues are kept open. When one is solved, the reviewer proposes the next to
     the owner; with more open, they grow stale against the code. The text of each is shown to the
     owner before it is published.
