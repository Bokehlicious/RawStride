# T734. ExifTool's warnings arrive with their own answer — Open

- **Why:** the safe write refuses a copy when ExifTool warns of something it does not know (ADR 0007 §9.2), but
  `ExifTool::execute` waits only 2 ms for the warnings after the answer. Under load a warning can come later: the copy it
  belongs to is then accepted, and the warning is given with the next command's answer, where it can refuse a good copy.
  Found in T733. ExifTool writes warnings on standard error and answers on standard output, two pipes with no order
  between them, so no fixed wait is right.
- **The user notices:** nothing in an ordinary save. A save that ExifTool warns of is refused every time, not only most
  times, and a failed read gives ExifTool's own reason.
- **What must never happen:** a copy accepted although ExifTool warned of it; a warning given to another image's write; a
  worker that waits for ever because ExifTool has ended.
- **Crates:** `rawstride-metadata`; in `rawstride` only a test's stand-in. **Files:** in `crates/rawstride-metadata/src/`:
  `exiftool.rs`, `test_support.rs`, `cr3_layout.rs` (its stand-in), `sidecar_write/takeover_tests.rs`;
  `crates/rawstride/src/import_worker.rs` (its stand-in); `docs/test-inventory.md`.
- **What:**
  1. **Each command ends standard error too.** It asks ExifTool, with `-echo4`, for a line of its own on standard error,
     numbered as `{ready<N>}` is. It is sent before the caller's arguments, beside `-charset`: after a bad option ExifTool
     drops the rest of the command but still writes `{ready<N>}`, and the worker would wait for ever. The command is
     answered only when both lines have been read. The 2 ms wait goes. The line is not part of the answer; the answer's
     form is otherwise as today (`--- stderr ---` and the lines, only when there are any).
  2. **What is left of an earlier command** is never given with a later one: an answer ends at its own line, and a failed
     command breaks the instance. Text from ExifTool's start comes with the first answer, as today.
  3. **Standard error that ends** before the line (ExifTool has exited or was stopped) is a failure as when standard output
     ends: the command fails, the instance is broken, and no answer without its warnings is given as a good one.
     Stopping a read worker still ends a command that waits, whichever of the two it waits for, as far as it does today:
     the wait does not hold the process's lock, and neither the stop nor `Drop` waits for the thread that reads standard
     error.
  4. **A line that is not valid UTF-8** is decoded lossily, as on standard output. Today the thread that reads standard
     error stops at the first such line, and every later warning of that process is lost without a word.
  5. **The stand-ins for ExifTool** (the three places that write `{ready…}`) answer `-echo4` as ExifTool does.
- **Measured by the reviewer** (Linux, ExifTool 13.64 and 13.68, 2027-01-02): the line comes on standard error, after the
  command's warnings, for `-ver`, reads, a missing file, a batch with unreadable files, a write, a refused write, an
  undefined tag, a new sidecar, `-q -q`, and a command with no file. ExifTool sends a file name's invalid bytes on as they
  are. Not measured on Windows; line ends may differ there, and the line is found with either.
- **Tests to add**, with the stand-in, no sleep taken as an order (`docs/TESTING.md` §4.8):
  - a warning written well after `{ready<N>}` is in its own command's answer, and the next command's answer lacks it;
  - a safe write whose warning comes that late is refused, the original is byte for byte as before and no copy is left. The
    stand-in makes the `-o` file and answers `1 image files created`, so that the warning alone is the reason; the error
    is at `Stage::WriteCopy` and names the warning;
  - standard error ends after `{ready<N>}` without the line: an error, the instance broken, no hang;
  - a stop while the command waits for standard error ends it. The stand-in notes in a file that it has written
    `{ready<N>}`, and the test stops only then;
  - a command with a bad option is answered (the real ExifTool);
  - invalid UTF-8 on standard error: that answer and the next one's warnings both arrive;
  - with the real ExifTool: a warning for one file and a clean command after it, many times over, each answer with its own.
- **Tests to change:** `assert_left_or_corrected` in `takeover_tests.rs` allows ExifTool's corrected sidecar, only because a
  warning could be late. It now demands the refusal each time; what it needed for the other result goes. No other test's
  assertion changes.
- **Not in this task:** a time limit for an ExifTool that hangs (`backlog.md`, waits for ADR 0032 H9); which warnings are
  harmless; an ExifTool older than 9.15 (2013), which has no `-echo4`; an answer whose last line has no line break.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md` §4.8. No text the user sees is added.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2027-01-02 | Blocked | Added from `backlog.md`, "Technical work" (the owner's yes, 2027-01-02). Waits for its cold read |
| 2027-01-02 | Blocked | Cold read (a fresh agent, by reading only; the reviewer checked the first finding in ExifTool's source). Written in: `-echo4` before the caller's arguments; what point 2 can promise; what a stop does and does not wait for; a stand-in that makes the copy, so the late warning is the only reason for the refusal; how the stop test knows when to stop. It found no caller that relies on a missed warning, no other stand-in, and no harm to the image files. Waits for the owner: an ExifTool older than 9.15 (2013) on the PC, used only when RawStride's own copy is missing, would make RawStride wait for ever instead of saying that it is too old |
| 2027-01-02 | Open | The owner accepted the limit for an ExifTool older than 9.15. The reviewer writes it in `known-limits-accepted.md` when the task is Done, and takes away the item there about a late line of ExifTool's standard error, which this task ends |
