# T623. ADR 0030 K9: the Recycle Bin's capacity checked for the whole delete — Blocked: waits for T613 and the owner's decision

- **Why:** ADR 0030 K-Q160 (owner, 2026-12-19): Delete Rejected Images in All Photos (T613) can
  delete the whole archive's rejects at once. Today the Recycle Bin's capacity is checked only per
  image's group, so when the delete is larger than the bin, Windows empties its oldest items for
  good, also images from earlier in the same delete (`known-limits.md`, "A very large delete can
  push older items out of the Recycle Bin for good"). K-Q161: the delete is measured on 20,000
  images. After this task the owner hand-checks K9 against ADR 0030 §5.8's walkthrough. Chain:
  T602 → … → T613 → T623 (this task, the last of K9).
- **Crates:** `rawstride`, `rawstride-metadata`. **Files:**
  `crates/rawstride-metadata/src/recycle.rs` (the capacity, beside `check_group`),
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/deletes.rs`,
  `crates/rawstride/src/deletes_text.rs`, `tools/check.ps1` (the skipped list),
  `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, and the check runs in the delete's steps across folders
  and threads (`DeleteStep`).
- **What:** (find functions by name; line numbers move)
  1. **K-Q160:** before the confirmation, the delete's total size on each drive is checked against
     that drive's Recycle Bin capacity, for a folder tab's and a catalog tab's delete alike.
  2. **When it is over:** the owner's decision, asked at this task's cold read and written here and
     in ADR 0030 before the task is Open.
  3. The `known-limits.md` item named under **Why** is removed by the reviewer at Done.
- **Tests to add:**
  - in `recycle.rs`: the whole delete's total per drive against a given capacity (under, equal,
    over), the capacity given to the function, not read from the real bin;
  - in `main.rs`: a delete over the capacity shows what point 2 decides, through the menu bar,
    the waits naming `DeleteStep` (`docs/TESTING.md` §4.8); one under it opens the confirmation
    as today;
  - an `#[ignore]` test `timing_of_a_delete_of_20000_images_in_2000_folders` in `main.rs` that
    calls T616's timing function (`measure_catalog_delete`) with 10 found in each of 2,000 folders
    and the stand-in (K-Q161), its name in `$skippedIgnoredTests`.
- **Not in this task:** a cap or a second confirmation for large deletes (K-Q154: none).
- **Rules:** `docs/tasks/README.md` (rule 13 for any text). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own. Then, as K9's last step: the reviewer reruns T608's measurements (tab, map),
  T609's merge measurement and T616's delete measurement on the finished chain, also on 20,000
  images (K-Q161), runs `latency.ps1` with the owner (T608 point 4), and the owner hand-checks K9
  against ADR 0030 §5.8's walkthrough.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T613 (owner, 2026-12-19): T613's old point 6 (K-Q160), the measurement on 20,000 images (K-Q161) and K9's closing measurements and hand check. Checked against the code by the reviewer: the per-group check is `check_group` in `rawstride-metadata/src/recycle.rs`, the timing function `measure_catalog_delete` in `main.rs`. Waits for T613, the owner's decision on point 2 and its own cold read |
