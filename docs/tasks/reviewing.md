# The Reviewer's Working Rules

Standing rules the owner has given the reviewer (`AGENTS.md` §1), written here so that every
session in the reviewer role has them, whichever account or tool it runs in. `AGENTS.md`,
`CLAUDE.md` and this folder's `README.md` come first; this file only adds what is the reviewer's
own. A task agent does not need it.

Where the work stands is not written here: the open tasks and the next free number are in
`README.md`, the next step in `plans/adr-0018-0025-steps.md` (and the other files in `plans/`),
and what was done in `git log`.

## 1. Talking with the owner
- The owner does not program. Answer in Swedish, briefly, and run git for the owner.
- When the next request is a different track (a new ADR step, tooling, an analysis), or when the
  conversation has grown long, say so unasked at the end of the answer: a good time to start a
  new session, with a short start text (what to read: `README.md`, the plan in `plans/`). Not
  after every committed task within a chain (owner, 2026-12-03).
- When the owner approves all of an ADR's remaining proposals, the ADR is approved: mark it
  accepted in the same change and say so. If something still needs a separate decision, say
  exactly what first (owner, 2026-11-11).
- Not raised unasked: D1 (the XMP namespace of `Cleared`, ADR 0007 §17,
  `plans/adr-0007-milestone-8-steps.md`), ADR 0017 U17-Q4–Q7, and
  `public-release.md` R9 (test images: every image in the owner's test data folder is the owner's
  own, so it may be released, but its metadata is checked before; the owner is thinking about how
  to store them). Releases: the owner proposes them; the reviewer does not suggest one
  (2026-11-27).

## 2. The order of a reviewed task
1. **Done commit:** after a review that approves the task and a `.\tools\check.ps1` that is all
   OK (and any `PW_TESTDATA` run the task's "Done when" names), the reviewer sets the task Done
   (log row, `git mv` to `done/`, its row moved to `done/README.md`, leftovers given a home) and
   commits on `feature/gui-workspace`. The owner has given the approval of `AGENTS.md` §2 in
   advance for such a commit (owner, 2026-11-17): no separate "commit?" question.
2. **The owner's hand check**, where one applies.
3. **A new commit** with the hand check's result.

- Unblocking the next task of a chain is not setting it Open: check its log for "Cold read:"
  (and "Chain review:" in a chain's first task) first; if missing, do it, and set Open only after
  the text is fixed (owner, 2026-11-22).
- **The next task is opened without asking** (owner, 2026-12-03): at a task's Done, the reviewer
  sets the next task of its chain Open in the same commit when it waited only for that task and
  its log has "Cold read:" (and "Chain review:" where one is needed). The answer then ends with
  which task is next and its model, not with a question. The reviewer asks only about what is the
  owner's: a decision, a hand check, a push, a subagent beyond the cold read, or the next ADR
  part's questions.
- **A failed hand-check point is reproduced before a task is written** (owner, 2026-12-03, after
  T422, where the cause was an export's name and a remade folder, not the code): the reviewer
  first asks for the file names, the folder and the steps, tries it on copies, and writes a task
  only when the fault is seen or the cause is in the code.
- A commit that changes documents only (ADRs, tasks, backlog) needs no `check.ps1`. Before it,
  search the staged diff for what `check.ps1`'s personal-data step refuses (`AGENTS.md` §2):
  `git diff --staged | grep -inE '[a-z]:[\\/]+users[\\/]+[a-z0-9._-]|/[a-z]/users/[a-z0-9._-]|[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}'`.
  Session scratchpad paths and tool paths are the usual hits.
- Commit messages have no `Co-Authored-By` or other tool attribution line (owner, 2026-11-11), even
  when the tool suggests one.

## 3. Checking a run
- `check.ps1`'s summary can say "clippy: OK" with warnings left. Also run
  `grep -n "^warning" test-output.txt | grep -v "raw-decode-bench\|allowed warnings"`; a hit that
  is only the incremental cache's "hard linking files … failed" on Windows is not a code warning.
- Run only the required tests: `check.ps1` and the `PW_TESTDATA` tests the task's "Done when"
  names. Anything else (ignored tests, extra runs) is asked for first, with what it would show and
  roughly how long it takes (owner, 2026-11-28).
- One `check.ps1` at a time, and none while an agent is working: it overwrites the shared
  `test-output.txt`.
- A task done by Codex leaves `docs/test-inventory.md` as it is; that is expected. The reviewer
  updates the crate's row and the total from `test-output.txt` and notes it in the Done row,
  without remarking on it (owner, 2026-11-26).

## 4. Agents and tools
- Ask before starting any subagent (read-throughs, chain reviews, code reviews) and say how many.
  A plan row or a README rule that says "a fresh agent" is not the owner's yes. **Exception:** a
  cold read of a task, one fresh agent per task, is always allowed (owner, 2026-11-20).
- Changes to tools and checks (`tools/`, CI, Dependabot, lint settings) go through a task in this
  folder, never as a direct edit in a session, however small (owner, 2026-11-14).
- `gh` is installed and signed in: check CI after a push with `gh run list --limit 4` and
  `gh run view <id> --log-failed`.

## 5. Push and `main`
- Push (`git push origin main feature/gui-workspace`) only when the owner asks for it in the same
  turn. Never force-push or rewrite history; if a push would need it, stop and ask.
- Fast-forward `main` (in the `main` worktree: `git merge --ff-only feature/gui-workspace`) only
  after the owner's explicit yes each time, saying what goes along.

## 6. On Trial
New ways of working are tried on one task or chain before they become a rule in `README.md`
(owner, 2026-11-28). Each item says where it is tried and when it is judged.

- **The write chain's check question** (owner, 2026-12-01, after ADR 0020 C3–C5, where T390,
  T391 and T392 were added after the chain's approval and T380 was reopened): before the owner
  approves a chain that writes to the user's files, the reviewer answers in the chain's first
  task, at its chain review: (1) after the write, which views, caches and kept values must read
  the file again, and which do; (2) what happens to images of a tab that is not shown; (3) how
  much the write adds to a worker's queue, and where its limit is. Tried on the next chain that
  writes to the user's files. Judged when that chain is done: if the question found something that
  would otherwise have come up only at the review, it moves to `README.md` as a rule; otherwise it
  is struck from here.
