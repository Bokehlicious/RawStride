# T707. Two tests of Match GPX Track wait for what they need — Open

- **Why:** in the review of the merge 2ce01688 (2026-12-26) two tests in
  `crates/rawstride/src/main.rs` failed once each in `check.ps1` and passed in the other runs of it. Both take
  another thread's order as given, which `docs/TESTING.md` §4.8 does not allow:
  `the_summary_waits_for_every_other_dialog_and_both_can_be_closed` ("the delete of a folder") and
  `all_of_the_track_and_its_pins_are_beside_the_maps_buttons` ("2, 100 images": no pins instead of
  100). A check that fails now and then cannot be trusted when ADR 0032 H2 changes how files are saved.
- **The user notices:** nothing.
- **What must never happen:** the program's own code changes; a test checks less than it did; a wait
  that never ends passes or hangs.
- **Crate:** `rawstride`, test code only. **Files:** `crates/rawstride/src/main.rs`;
  `crates/rawstride/src/match_gpx_window.rs` only for a reading function under `#[cfg(test)]`, beside
  those that are there.
- **The causes, from reading the code, not proven by a run** (confirm them first; if one is wrong,
  stop and report):
  1. **The summary.** `other_dialogs` opens the delete of a folder, `gone`, that is not on the disk.
     The window then counts the folder's contents on a thread of its own. The answer is a refusal, and
     the window closes by itself, as it should. When that comes before the test has looked, the
     summary is rightly shown.
  2. **The pins.** `wait_for_tracks` waits until the line "Calculating…" is not drawn. In a low window
     that line can be scrolled away and is then never drawn (`assert_pins_add_up` says the same of
     the line with the count), so the wait ends at once, with the tracks still being prepared on
     their thread. Case 2 is the test's only low window (700 × 560).
- **What:**
  1. In the first test the delete of a folder stays open until the test closes it, whatever the
     thread does and however long it takes. All the dialog's checks stay, on Windows as now. The
     tests can already hold the count back (`folder_looks_held`): then no thread is started.
  2. `wait_for_tracks` waits for the window's own state, that the tracks are ready, and not for a line
     that may not be drawn. Asking for that state can itself take in the answer, so a frame is drawn
     after it, before the test goes on. When the time limit runs out it says what it waited for and
     what it saw.
  3. Look through the other dialogs of `other_dialogs`, and the other tests in `match_gpx_track` that wait
     for a drawn line in a window lower than 600 points, for the same two faults. Correct those that
     have one of them, and name in the report each one looked at and why it is safe or was changed.
- **Tests to add:** none. The tests' own checks are not changed.
- **Not in this task:** the other test under "Tests that fail now and then" in `known-limits.md`
  (T686); the program's code.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md` §4.8; no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file. To show that each fault is gone, and not only rare, the old test fails and the
  new one passes with a temporary delay, which is taken away again before `check.ps1`:
  - the summary: the test waits a moment between the frames it draws after the dialog is opened, so
    that the count's answer comes first;
  - the pins: the thread that prepares the tracks (`prepare_tracks` in `match_gpx_files.rs`) waits a
    moment first. This temporary change to the program's code is allowed.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-26 | Blocked | Added (the owner's yes, 2026-12-26). Waits for its cold read |
| 2026-12-26 | Open | Cold read (a fresh agent; the reviewer checked its main findings in the code). Both causes hold. Written in: a reading function for tests in `match_gpx_window.rs`, since the state cannot be read from `main.rs`; the count can be held back; a frame after the wait; how each fault is shown, with a temporary delay in `match_gpx_files.rs`. Nothing needed the owner |
