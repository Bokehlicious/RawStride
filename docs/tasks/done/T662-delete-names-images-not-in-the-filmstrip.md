# T662. The delete's question names images the map's filmstrip does not show — Done

- **Why:** ADR 0018 B-Q19 (owner, 2026-12-22). In the Map view marked images stay marked when a box
  under the filmstrip hides them (ADR 0028 L3-Q10, L3-Q19), so Delete can move images to the Recycle
  Bin that the user does not see. The question gives only the number of all of them.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/deletes_text.rs`,
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/lib.rs` (the `pub use` of what is added),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Branch:** `map/delete-names-hidden`, on top of T661's `map/only-in-map-area`: the owner's
  exception to `README.md` rule 1, as in T660. Nothing is committed.
- **Looks like:** the lines about refused images and image files that go along in the same window
  (`draw_delete_window` in `main.rs`): a label of its own.
- **What the user will notice:** Delete in the Map view with one of the two boxes ticked and images
  chosen that the filmstrip does not hold: directly under the question stands, for example, "3 of
  the 5 images are not shown in the filmstrip."
- **What:**
  1. **Counted** are the images the question asks about (not those refused, nor the image files
     that go along) that are not in the filmstrip's list. An image in the list but scrolled out of
     sight counts as shown. The same holds when the delete takes only the current image.
     A RAW+JPEG pair with both files marked is one image, as in the question, counted by the file
     the question counts; its other file is told by the number of files only (owner, 2026-12-22).
  2. **When:** the map and its filmstrip are what the tab shows and a box is ticked. No line
     otherwise: in the contact sheet, in the preview, with no box ticked, in a window too low for the
     filmstrip, and when every image is in the list. The number is worked out in the
     first frame in which the question is drawn, not when Delete is pressed or the answer about
     the files comes, so that it fits the filmstrip on the screen; it does not change while the
     question is open.
  3. **Not for Delete Rejected Images**, which acts on the whole folder or search by its name.
  4. **The texts** (`README.md` rule 13), each case a whole sentence: "The image is not shown in
     the filmstrip." (one image in all), "1 of the {n} images is not shown in the filmstrip.",
     "{k} of the {n} images are not shown in the filmstrip.", "None of the {n} images is shown in
     the filmstrip."
  5. **Unchanged:** which images are deleted, the question, its other lines, the buttons and
     Cancel's focus.
- **Protects the files:** the line only informs; nothing is deleted that is not deleted today, and
  nothing without the question. An image that cannot be found in the filmstrip's list counts as not
  shown, never the other way.
- **Tests to add** (in `main.rs`, through the box, the Delete key and the drawn window;
  `deletes_text.rs` for the texts):
  - marked images inside and outside the map area, the box ticked: the line with the right numbers;
    Cancel deletes nothing and keeps the marking;
  - the same with "Show only images without a position";
  - no line: the box unticked, all the images in the list, and the contact sheet with a box ticked;
  - only a current image, outside the area: the text for one image;
  - Delete Rejected Images with a box ticked: no line;
  - a catalog tab: the line with the right numbers;
  - each text, singular and plural.
  The map tests' window helper does not draw the question today; adding that call to the helper
  is allowed, no test's body is changed.
- **Not in this task:** the same line for ratings, moves or other commands; a second question.
- **Rules:** `AGENTS.md` §3; `README.md` rules 5 and 10–14. No existing test is changed. No test puts
  a file in the real Recycle Bin (ADR 0018 B-Q15).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added at the owner's request; waits for its cold read |
| 2026-12-22 | Blocked | Cold read (fresh agent): nothing stops the task, no existing test has to fail. Added from it: when the number is worked out, the helper, a catalog tab's test. Waits for the owner on a RAW+JPEG pair with both marked and only one of them in the filmstrip |
| 2026-12-22 | Open | The owner: for a RAW+JPEG pair the number of files is enough (point 1) |
| 2026-12-22 | Ready for review | Points 1–5 done: the number is worked out in `draw_delete_window` when the question is first drawn, after the map, and kept in `Loupe` until the delete is over; the line stands directly under the question. Seven tests added (six in `main.rs`, one in `deletes_text.rs`), the map tests' helper draws the question, the glossary and the test inventory updated. Run on Linux: clippy for the Windows target with the tests (no warnings besides the missing `rc.exe`), `cargo fmt --all --check` and `git diff --check`. NOT run: `.\tools\check.ps1` and the tests, the new ones included; they need Windows |
| 2026-12-22 | Ready for review | The reviewer read the diff: it follows the task, only the named files, which images are deleted is unchanged, no existing test body changed. The type-check and fmt run again: OK. Waits for `check.ps1` in CI |
| 2026-12-22 | Done | The owner's hand check on the branch's release build: approved. `check.ps1` on the code merged into `feature/gui-workspace` (after T648) all OK: 5119 passed, 0 failed, 169 ignored. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD ed09d16f5c51758ab7d76f9ee271b2f3e932854e, with the merge not yet committed. Tested state: files 05fbe94c869adf92ab8bd8c05fa849cdf81ef25aa3035b8dfa79d60c12f6ea14. Tested state: unchanged during the run. CI's `check.ps1` on the branch (`0a0bd1b9`) all OK as well. The decision is in ADR 0018 B-Q19. Left: nothing. CHANGELOG: Changed |
