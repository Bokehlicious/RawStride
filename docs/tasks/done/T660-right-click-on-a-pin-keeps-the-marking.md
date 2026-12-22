# T660. A right-click on a pin keeps the marking — Done

- **Why:** ADR 0028 L5-Q4 as amended by the owner, 2026-12-22. Today a right-click on a pin or a
  cluster marks its images, so the images the user had marked cannot be given a place where
  another image already is: Set Position for Marked is only in the menu off a pin.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/map_state.rs`, `crates/rawstride/src/map_text.rs`,
  `crates/rawstride/src/lib.rs` (the `pub use` of what is added), `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Branch:** `map/right-click-on-pin`, the owner's exception to `README.md` rule 1 for this task
  (ADR 0035 FO5 is worked on in `feature/gui-workspace` at the same time). Nothing is committed.
- **Looks like:** the map's own right-click menu off a pin (`map_menu` in `main.rs`): the same
  popup and the same plain buttons.
- **What the user will notice:** with images marked that are not all in the pin or cluster, a
  right-click on it changes neither the marking nor the current image, and a short menu opens:
  **Set Position for Marked** and **Mark Images Here**. With no image marked, the current image (one
  the user has only clicked) counts as the marked one, on a pin and off it. With only images of that
  pin or cluster, everything is as today: its images are marked and the filmstrip's menu opens.
- **What:**
  1. **Which menu opens** is decided at the right-click and kept while the menu is open. "Marked"
     is what Set Position for Marked acts on: the marked images shown in the tab or, when none of
     them is, the current image if it is shown (owner, 2026-12-22, second answer). The short menu
     opens when at least one of them is not among the images of the pin or cluster. The same images
     are acted on by the menu off a pin, which is greyed only when there is none.
  2. **Set Position for Marked** gives the marked images the place kept at the right-click:
     - when all images of the pin or cluster are at the same place, that place, wherever on the
       pin the click was. Same place: each image's known position is within the tolerance the
       map already uses for "another position" (`has_other_position`, 0.0001° in latitude and in
       longitude) of the first image's, the first in display order; the place is the first image's
       known position, not one worked out from the screen. A marked image whose known position is
       already within the tolerance of that place is left out, neither written nor counted, so that
       it keeps its altitude (owner, 2026-12-22). With none left the item is greyed; one left is
       one image, as today (L5-Q3);
     - otherwise the point under the pointer, as off a pin and as a drop on a cluster (L5-Q2);
       greyed when that point is outside the world.
     The question, its box, what is left out and the write are today's (`ask_set_position`),
     unchanged.
  3. **Mark Images Here** marks the images of the pin or cluster as a primary click without Ctrl
     does, and closes the menu. It opens no other menu.
  4. **Unchanged:** the primary click, the double click, the rest of the menu off a pin, placing an image (Set on
     Map…), the drag from the filmstrip, no menu while a dialog is open or before the clusters
     are built, and the menu closing when the tab's images or positions change.
  5. The text is made in `map_text.rs` (`README.md` rule 13); the glossary gets Mark Images Here,
     and its rows for Set Position for Marked and Remove Position say when each menu opens.
- **Protects the files:** the short menu holds nothing that deletes, moves or rates, so no command
  can be taken for the pin's images while it acts on the marked ones. The right-click writes
  nothing; every position goes through today's `ask_set_position`. An image already at the pin's
  place is not written.
- **Tests to add** (in `main.rs` with `MapWindow`, through the right-click, the menu and the
  drawing; `map_state.rs` for the plain rule of point 2):
  - an image without a position marked, a right-click on another image's pin: the marking and the
    current image are unchanged, both items are shown and "Delete to Recycle Bin" is not; Set
    Position for Marked, with the click a few points beside the pin's centre, writes the pin's
    place (within 1e-6°) into the marked file and leaves the pin's file unchanged;
  - three marked, one of them in the pin: the short menu; the question counts two, and after the
    write the pin's own file has not changed a byte;
  - marked images all already at the pin's place though not in it: Set Position for Marked is greyed;
  - a cluster of images at different places: the place is the point under the pointer, not the
    cluster's centre;
  - Mark Images Here on a cluster: exactly its images are marked, the menu is closed and nothing is
    written; a new right-click then opens the filmstrip's menu;
  - only the pin's own images marked: the filmstrip's menu, as today;
  - no image marked and the current image not in the pin: the short menu; Set Position for Marked
    gives the current image the pin's place, and nothing is marked by it;
  - no image marked and the current image in the pin: the filmstrip's menu, as today;
  - no image marked, off a pin: Set Position for Marked is enabled and acts on the current image;
    with an image marked that is not the current one, only the marked one is written;
  - the plain rule: one image, images within the tolerance, images outside it in latitude only and
    in longitude only, an image whose position is not known, no image.
- **Not in this task:** other items in the short menu; the contact sheet's and the filmstrip's
  right-click; moving a pin.
- **Rules:** `AGENTS.md` §3; `README.md` rules 5 and 10–14. Of the existing tests, only a check
  that says the item is greyed, or that a pin's own menu opens, because no image is marked is changed
  to the owner's new rule; each is named in the Log.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added after the owner's wish and approval of the proposal. Number: T645–T659 are left free for ADR 0035 FO5, which is worked on at the same time. Branch `map/right-click-on-pin` from `f6cad93`, not `feature/gui-workspace`, for the same reason (owner). Cold read (fresh agent; the reviewer checked the cited code): waits for the owner on marked images already at the pin's place, which would lose their altitude without a word |
| 2026-12-22 | Open | The owner: marked images already at the pin's place are left as they are (point 2, two tests). From the cold read also: the branch exception and the glossary's new entry. The cold read found no existing test that should fail |
| 2026-12-22 | Ready for review | Points 1–5 done. `main.rs`: `map_menu` opens the short menu (`MapShortMenu`: the pin's images and the place they share) when a marked image shown is not in the pin; the images already at that place are left out before `ask_set_position`, which is unchanged. `map_state.rs`: `same_place` and `is_at_place`, and `image_position_at` made public. `map_text.rs`: Mark Images Here. The glossary: a new row and its two rows. Seven new tests: six in `main.rs`, one in `map_state.rs`. **`check.ps1` and the tests were not run** (Linux, where the program cannot be built): only a clippy type-check of the Windows code with its tests, no warning in the code, and `cargo fmt --all --check`, OK. The count in `test-inventory.md` is the old one plus seven, not from a run |
| 2026-12-22 | Open | Review of the first run: the diff follows the task, only the named files; clippy type-check of the Windows code and fmt OK; `check.ps1` runs in CI. Left: the task itself missed that a plain click makes an image current without marking it, so the wish failed for one clicked image. The owner's answer: with no image marked the current image counts, on a pin and off it; the cost, the short menu nearly always on a pin without the current image, accepted. Points 1 and 4 and the tests changed |
| 2026-12-22 | Ready for review | Second run: points 1 and 4 as changed. `main.rs`: `images_to_place` (the marked images shown, else the current image if shown) is used both for which menu opens and for what Set Position for Marked writes, on a pin and off it; an image already at the pin's place is left out for the current one too. Three new tests. **Existing test changed:** `set_position_for_marked_asks_for_the_marked_and_writes_the_right_clicked_place`: it said the item is greyed because no image is marked; the item is now greyed because a filter shows no image, the rest unchanged. Of this task's own tests, `marked_images_already_at_the_pins_place_are_left_out_and_greyed_when_alone` also checks the current image with none marked. The other right-clicks on the map with none marked are on the current image's own pin or cluster, while placing, or before the clusters are built, and keep their outcome (read, not run). Doc comments, the glossary's three rows and `test-inventory.md` follow. **`check.ps1` and the tests were not run** (Linux): only the clippy type-check of the Windows code with its tests, no warning in the code, and `cargo fmt --all --check`, OK. The count in `test-inventory.md` is the last one plus three, not from a run |
| 2026-12-22 | Ready for review | The reviewer read the second run's diff: it follows the task, only the named files; the changed T593 check still shows a greyed item. Theoretical, stays here: a key that changes the current image while the menu is open changes what the item acts on, as in the other right-click menus. Waits for `check.ps1` in CI |
| 2026-12-22 | Done | The owner's hand check on the branch's release build: approved. `check.ps1` on the code merged into `feature/gui-workspace` (after T648) all OK: 5119 passed, 0 failed, 169 ignored. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD ed09d16f5c51758ab7d76f9ee271b2f3e932854e, with the merge not yet committed. Tested state: files 05fbe94c869adf92ab8bd8c05fa849cdf81ef25aa3035b8dfa79d60c12f6ea14. Tested state: unchanged during the run. CI's `check.ps1` on the branch (`0a0bd1b9`) all OK as well. The decision is in ADR 0028 L5-Q4. Left: the theoretical case in the row above stays here. CHANGELOG: Changed |
