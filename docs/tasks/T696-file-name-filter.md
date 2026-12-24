# T696. A filter on File Name alone hides images — Ready for review

- **Why:** in a folder tab, a filter with File Name as its only row left out every image that nothing had been read from yet, at worst all of them. Found by T689's agent (on the branch of ADR 0028 L7); the owner asked for the correction on 2026-12-24.
- **Cause:** `Tab::refilter` counted an image without an entry in `filter_values` as unknown, and hid it. `Filter::needs` is false for the name, so no read was asked for, and the image stayed unknown.
- **What:** `TabValues::outcome` judges such an image by its file name. With rows that need a read it is still unknown until then, unless its name does not match: then it does not pass, as an image with an entry. Catalog tabs are as before.
- **Files:** `crates/rawstride/src/browse.rs`, `crates/rawstride/src/filter_values.rs`, `CHANGELOG.md`, `docs/test-inventory.md`.
- **Tests to add:** `a_file_name_row_shows_images_nothing_has_been_read_from`: the row alone; one image with an entry and the others without; with the star filter; with a row that needs a read, and the marks then.
- **Done when:** `tools/check.ps1` is all OK.
- **When it meets the branch `l7/match-gpx-track`:** the item "A filter on File Name alone can hide images that match" in `known-limits.md` there is removed.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-24 | In progress | The number: T677–T695 are on other branches. A few lines, so the reviewer writes them, without a cold read or a task agent; an independent code review reads them |
| 2026-12-24 | Ready for review | The test failed before the correction: no image was shown, where ten match. **On Linux only:** format; clippy for Windows; in a patched copy the library's tests, 1945 passed and the same 35 failed as before, and the program's, 593 passed and the same 60 failed. **Not run:** `check.ps1` |
