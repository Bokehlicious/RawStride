# Authoritative Agent Rules for RawStride (formerly PhotoWorkflow)

## 1. Ownership, Roles and Precedence
- The project owner has final authority over architecture, requirements, implementation decisions, and acceptance criteria.
- Explicit instructions from the project owner take precedence over an agent's assumptions.
- **A question or a wish is answered, not acted on.** An agent changes, creates or deletes a file
  only when the owner has asked for that change in words ("write it in", "do it", "commit"). A wish
  ("I want…") is answered with a proposal; it becomes a decision in an ADR only after the owner has
  approved the text shown. Only what the owner said is written as the owner's decision. After a
  correction or an objection, the agent answers and stops: it does not undo, delete or rewrite
  anything until the owner says what.
- These rules apply to every coding agent and automated development tool working on this repository.
- **Roles:**
  - **Owner:** decides, approves and does the hand checks.
  - **Task agent:** carries out one task from `docs/tasks/` and reports back; it follows `docs/tasks/README.md` and its task's file.
  - **Reviewer:** an agent or person the owner asks to write tasks, review a task agent's work, record decisions (§6) and commit after the owner's approval.
- **Precedence:** this file comes first, then `CLAUDE.md`, `docs/TESTING.md`, `docs/tasks/README.md` and, for the reviewer, `docs/tasks/reviewing.md`. When two rules differ, the stricter one applies, unless this file states the exception.

## 2. Worktree and Git
- **Outside contributors and their agents:** §1's roles and the rest of this section describe the
  maintainer's own workflow, not yours. Follow `CONTRIBUTING.md`: work on a branch of your fork,
  commit with `git commit -s` (`Signed-off-by`), and open a pull request. The rule on personal data
  below and §3–§8 apply to every change.
- The work happens on `feature/gui-workspace` in its own worktree. Never commit to `main`; the owner moves `main` forward after review.
- Never push to a remote repository or merge into `main`.
- **Task agents never commit.** They leave their changes uncommitted for review (`docs/tasks/README.md`, rule 8).
- **The reviewer** may create a local commit on `feature/gui-workspace` only after the owner has approved the change and `.\tools\check.ps1` (§5) is all OK. Exception: a commit that changes only documents needs no `check.ps1`; `docs/tasks/reviewing.md` §2 says what is searched before it.
- Staged changes (`git diff --staged`) are touched only when the owner says so for the task at hand. Otherwise they are the owner's work, like any other uncommitted or untracked change outside the task: leave them as they are.
- **No personal data in files:** never write a real user folder (write `%USERPROFILE%`, `%LOCALAPPDATA%` or `C:\Users\…`, never a session's own scratchpad path) or a real e-mail address (test data uses `example.com`) into a file in the repository.

## 3. Rust Code Quality
- **Never crash:** non-test code returns errors instead of panicking.
- **No panic paths in non-test code:** no `.unwrap()`, `.expect()`, `panic!`, `unreachable!` or unchecked indexing. Handle errors explicitly with `Result`, `Option` or the `?` operator.
- Write idiomatic, memory-safe Rust that strictly adheres to the rules of the borrow checker.
- No new dependencies, and no change to any `Cargo.toml` `[dependencies]`, without the owner's approval. Do not install software or toolchains without the owner's approval.
- `cargo clippy` must have no warnings; it runs as part of `.\tools\check.ps1` (§5).
- **New logic that needs no window goes into a crate other than `rawstride`**, and is not tied to Windows without need (owner, 2026-12-30). Existing code is not moved for this now. Where new logic cannot be placed there without moving existing code, the task says so, and the logic stays in `rawstride` in a file of its own, separate from the window code.

## 4. Clean Room
- Follow `docs/clean-room.md`. RawStride is inspired by other culling tools, including Photo Mechanic, and must contain nothing derived from their code.
- **Level E is always forbidden:** no decompiling, disassembling, debugger attachment or other analysis of another program's executables and libraries, with any tool (REA, Ghidra or similar).
- Clean-room material and session outputs about other products stay outside the repository (`.gitignore`: `/pm-clean-room/`, `/Claude outputs/`).
- **Naming other products** (`docs/clean-room.md`): only for interoperability with their files, public documentation as a reference (also for their documented technical design), and where a test file came from. Never write "as X does" or describe another program's interface, keys or workflow as the reason for a RawStride feature; write the requirement in RawStride's own words.

## 5. Building, Testing and Verification
- Read `docs/TESTING.md` before changing production code or tests.
- **Verify with `.\tools\check.ps1`** (fmt, personal data, commit message hooks, cargo audit, tests, clippy, docs; it writes `test-output.txt`). Do not run `cargo test -p <crate>` or `cargo clippy -p <crate>` on their own: a single-crate build uses a different feature set and builds new build scripts, which antivirus programs sometimes flag as false positives. While working, `cargo build --workspace` and `cargo test --workspace` are fine.
- **Build only in the project's own `target` folder.** Do not set `CARGO_TARGET_DIR` or `--target-dir`, and do not build in a temporary folder; a development machine may exclude only `target` from antivirus scanning. If the program is running and `target` is locked, ask the owner to close it.
- Never change a Windows security setting.
- Do not claim a test passed unless it was actually executed and its result was observed.
- Never weaken, remove, bypass, or rewrite tests merely to obtain a passing result.

## 6. Recording Owner Decisions
- When the owner decides something during a task or review (a decision, an approved Q proposal, a changed requirement), the reviewer writes it into the ADR or requirement document it affects, with the date, before the task is set to Done.
- The task log may refer to the decision but must not be the only place it is written down.
- A task agent does not edit ADRs or requirement documents unless the task names them (`docs/tasks/README.md`, rule 12); it reports the decision so the reviewer can record it.

## 7. Language
- The documentation, code, comments, commit messages and task texts are in English.
- **Every text the user sees is English** (`docs/GUI_REQUIREMENTS.md` GR14), with
  the terms of `docs/glossary.md`, and is made as `docs/tasks/README.md` rule 13 says.

## 8. Licence
- RawStride is licensed under `GPL-3.0-or-later` (`LICENSE`, ADR 0002). A new dependency's
  licence must be compatible with it.
