# T423. Editor profiles: the view core renders changed files anew — Done

- **Why:** an export written again under the same name keeps its old picture in the preview with
  Show Export on (ADR 0029 §2.3.2, P-Q30; T421's point 4). The owner made it a task at the backlog
  sort after ADR 0029 P4 (2026-12-03): a new export over the old one is the common case. The view
  core keeps its views, sessions and sizes by path (ADR 0014 §4.4, way C), so `set_files` with an
  unchanged list only goes to the current image, and nothing tells it that a file's content
  changed. This task gives the core a way to be told; T424 makes the shell tell it. First of the
  chain T423 → T424.
- **Crates:** `pw-viewcore`. **Files:** `crates/pw-viewcore/src/state.rs`,
  `crates/pw-viewcore/src/core.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the view core's state (generations, work in flight, lent sessions, resident
  views and their ids) is the README's state case.
- **What** (the line numbers are as of 2026-12-03 and only a guide):
  1. **`State::set_files_reloading(&mut self, files: Vec<PathBuf>, current: usize, changed:
     &[PathBuf])`** (`state.rs`, next to `set_files`, about line 1523). Doc comment: ADR 0029
     §2.3.2, T423; "as `set_files`, but the finished state of every path in `changed` is released
     as if the path had left the list, so it is made again from disk; zoom, centre, direction and
     display mode are kept". In detail:
     - a path of `changed` **counts only if the core holds something for it**: one of its old
       positions has a session (owned or lent), a size, a resident view, statistics, a clipping
       or focus map (or a `_none` entry), a failure, or work in flight. A path that counts for
       nothing is ignored (chain review: during a batch export every export written again in
       the list is given, and a new generation for each would stop the current image's renders
       for nothing);
     - with no path of `changed` counting, it behaves exactly as `set_files`, also the shortcut
       "the same list only goes to `current`" (about line 1524); the shortcut is skipped only
       when a path counts;
     - otherwise it does not take that shortcut: in the old-position → new-position map (`moved`,
       about line 1532) an old position whose path is in `changed` maps to `None`, so its
       sessions, sizes, camera EV, white balance values, own flips, `profile_unusable`, statistics,
       auto white balance, clipping and focus maps (and their `_none` sets), `failed`,
       `fine_failed`, `ever_resident` and resident views are released or dropped as for a removed
       path (texture ids handed back through `take_dropped`, `texture_bytes` and `session_bytes`
       lowered), and a new generation starts (work in flight and lent sessions as `set_files`
       does);
     - the current image counts as unchanged for the "current path changed" part when its path
       is the same (the else branch, about lines 1691–1703): the exposure steps, the drag,
       `since` and `still_since` are kept; its grey point and a pending grey pick are dropped
       (they belong to the old pixels: `to` gives `None` for it). **When the current image's path
       is in `changed`, `forget_grey()` (about line 1261) is called**, so the white balance mode
       goes back from `Grey` to `Shot` as at a step (without it `wb_mode` would stay `Grey` with
       no grey point: `white_balance_of` would say `Grey` while `wb_of` renders the shot's);
     - `orientations` (about line 840, the shell's XMP values by path) is kept: a rewrite does
       not change the original's turn; `refused` and `unreducible` are by generation and need
       nothing; `detached` and `released` are handled as `set_files` handles them; the new
       generation stops every render of the old one (`stop_unwanted`), also the current image's
       and the neighbours' (accepted: a rewrite is rare outside a batch, and the rule above keeps
       a batch cheap);
     - the preview column's Histogram of the shown export is empty ("Reading …") until the new
       statistics come (accepted);
     - `last_draw` and `last_vis` follow the existing rule (cleared when their view is no longer
       resident), so the current image is shown as after a step to an image not made yet, until
       its new view is ready (accepted).
     `set_files` itself becomes `self.set_files_reloading(files, current, &[])`, or both call one
     private function; its behaviour and its tests do not change.
  2. **`ViewCore::set_files_reloading(&self, files: Vec<PathBuf>, current: usize, changed:
     Vec<PathBuf>)`** (`core.rs`, next to `set_files`, about line 345), through `act` with the
     label `"files"` as `set_files`. Doc comment as point 1, plus: "used when files of the list
     were written again on disk (T424)".
  3. Nothing else in the core changes: no new field, no change to `open_folder`, `go`, the plan or
     the workers. If the release cannot be done through `moved` as point 1 says, stop and report.
- **Tests to add** (`state.rs`, the module's helpers `state`, `files`, `known`, `out`, `k`,
  `path`, `without`, `mb24`, `exact`, the constants `SIZE` and `VIEW`, and the `State` methods
  `accept` and `finish_open`):
  - the same list with one changed path that has a resident view and a session: the view's id is
    in `take_dropped`, the session and the size of that position are gone, `texture_bytes` and
    `session_bytes` are lowered, the other positions keep their views (same ids) and sessions,
    `exact(&s)` holds, and the generation is one higher;
  - the same list with a changed current image: zoom and centre kept, exposure steps kept, the
    grey point dropped and `wb_mode` back to `Shot` (the frame's `white_balance.base` is not
    `Grey`); `wanted(false)` holds `(k(cur), Want::Shown)` and `plan().first()` is the session's
    open (`Job::Open(k(cur))`), since the session was released;
  - a changed path not in the list: the same as `set_files` (the same list only goes; nothing
    dropped, the generation unchanged);
  - a changed path in the list for which the core holds nothing: the same (the generation
    unchanged, nothing dropped);
  - `changed` empty: the same as `set_files` (one existing case repeated through the new
    function is enough);
  - a new list (one image removed) with a changed path that stays: the removed one and the
    changed one are released, the rest moved with their ids.
  `docs/test-inventory.md`: the `pw-viewcore` row and T423 at the top.
- **Not in this task:** the shell (`pw-loupe`): T424 finds the changed exports and calls the new
  function. Originals written again by another program (the same limit, not asked for). Keeping
  the old picture on screen until the new one is ready.
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. Existing tests are not changed; stop and report if one would have to.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (and this task's file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (the backlog sort after ADR 0029 P4: the known-limits item "an export rewritten under the same name keeps its old picture" made a task by the owner). First of T423 → T424; two crates, so split by the README's size rule. Waits for its cold read and the chain review |
| 2026-12-03 | Blocked | Cold read: the release through `moved` reaches every per-path map listed. Fixed: when the shortcut is skipped (a path of `changed` in the old list); a reloaded current image calls `forget_grey()`, so `wb_mode` does not stay `Grey` without a grey point (reviewer's proposal, to the owner); `orientations` kept, `since`/`still_since` kept; the test helpers named as they are (`accept`, `finish_open` are `State` methods; `files`, `without`, `mb24`, `SIZE`, `VIEW` added); the plan test names `wanted` and `Job::Open`. Opus kept |
| 2026-12-03 | Blocked | Chain review (T423 + T424, with the write chain's check question answered for reading): a changed path counts only if the core holds something for it, so a batch export does not start a new generation per export (test added); `detached`/`released`, `stop_unwanted` and the empty Histogram until the new statistics named as accepted. T424's findings are in its log |
| 2026-12-03 | Open | The owner approved the grey point's drop as proposed (ADR 0029 P-Q34, §2.3.2) |
| 2026-12-03 | Ready for review | Added path-based reloads and eight state tests. The ordinary Windows check passed all five steps with 3400 passed, 122 ignored and 0 failed. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 316e8a304c39ce35275b2aff8721992ec03202d9`. `Tested state: files caf4a1330c63506b0da55466594c707f2c01ace4186d575b24bcda0bd849cf3e`. `Tested state: unchanged during the run`. The rerun outside the sandbox resolved the audit lock and ExifTool startup failures. |
| 2026-12-03 | Done | Reviewed: points 1–3 as written (`set_files` calls `set_files_reloading` with `&[]`; the release goes through `moved`; no new field; `holds_state_for` counts current-generation work only, as its comment says). The six tests asked for plus two (an open in flight, a lent render stopped and its session dropped on return). Minor, accepted: with a new list, a changed path that counts for nothing is still mapped to `None`, so only values outside the counted list (camera EV, white balance values) are read again; no effect seen. The reviewer's `.\tools\check.ps1`: all five steps OK, 3400 passed, 0 failed, 122 ignored; clippy: only the incremental cache's hard-link notes; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 316e8a3`, files as the agent's row, unchanged during the run. No extra code review (one crate, three files). Leftovers: the empty view and Histogram until the new picture in `known-limits.md` (Editor profiles); no CHANGELOG line (nothing the user sees until T424). T424 set Open (cold read and chain review in its log) |
