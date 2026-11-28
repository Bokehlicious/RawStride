# T362. ADR 0017 U16: the font Inter for normal text — Done

- **Why:** ADR 0017 §2.5 and §6.6, U16-Q6 (approved by the owner 2026-11-28): normal text uses
  **Inter (Regular)** in place of egui's `Ubuntu-Light`, whose light strokes read faintly at small
  sizes. `Hack` stays the monospace font and the last font of normal text, for the characters Inter
  lacks. No emoji fonts. Step U16's second and last task, after T360.
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-loupe/src/shell.rs`: `font_definitions` (about line 517), today
    `FontDefinitions::default()` with `"Hack"` pushed last on the proportional family; its tests
    `font_definitions_append_hack_last_to_proportional` (about line 2751),
    `font_definitions_have_every_glyph_of_the_texts_with_arrows` and
    `default_fonts_miss_the_zoom_arrow` (about line 2827), and the helper `texts_missing_glyphs`
    (about line 2813). `main.rs` (about line 15092) only calls `set_fonts(font_definitions())`.
  - egui 0.37's `FontDefinitions::default()` (`epaint` 0.37.0, `src/text/font_definitions.rs`):
    `font_data` holds `Hack`, `Ubuntu-Light` and `egui-icons` (no emoji fonts: `pw-loupe` does not
    turn on `monochrome_emoji_fonts`); the families are Proportional = `Ubuntu-Light`,
    `egui-icons` and Monospace = `Hack`, `Ubuntu-Light`, `egui-icons`.
  - `tools/third-party-notices.ps1`: `$fontFiles` (about line 50) lists the licence files read from
    `epaint_default_fonts`' folder; the section "Fonts" of `THIRD-PARTY-NOTICES.txt` (about line
    1180) is made from them. `cargo-about` 0.9.3 is installed on the owner's PC.
  - The program's texts use these characters outside ASCII (string literals in
    `crates/pw-loupe/src/*.rs`): … · å ä ö Ä Å ø é ⅓ ⅔ × − – → ↔ ↑ ↓ ← ≥ ≤ • © « » ★ ✕ § and the
    full-width digits ３ ５.
- **The font files (placed by the reviewer before this task is Open):**
  `crates/pw-loupe/assets/fonts/Inter-Regular.ttf` (from the official release Inter 4.1,
  `Inter-4.1.zip`, `extras/ttf/Inter-Regular.ttf`, github.com/rsms/inter, SHA-256 written in the
  log) and `crates/pw-loupe/assets/fonts/Inter-LICENSE.txt` (the zip's `LICENSE.txt`, SIL Open
  Font License 1.1); `.gitattributes` gets `*.ttf binary`. The task does not change these files.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/shell.rs`,
  `tools/third-party-notices.ps1`, `THIRD-PARTY-NOTICES.txt` (made by the script, not by hand),
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Sonnet — one layer, four files, the function, the script line and the tests named; no
  design choice left.
- **What:**
  1. **Inter in `font_definitions`:** start from `egui::FontDefinitions::default()` as today; add
     `"Inter"` to `font_data` as `egui::FontData::from_static(include_bytes!(
     "../assets/fonts/Inter-Regular.ttf"))` (in an `Arc`, as egui's own entries); in **both**
     families replace `"Ubuntu-Light"` by `"Inter"` at the same place (in every family that names
     it); push `"Hack"` last on the proportional family as today. **`"Ubuntu-Light"` stays in
     `font_data`** (cold read: egui panics at run time if a family names a font that `font_data`
     lacks, and removing it saves nothing, since its bytes stay compiled into egui); it is simply
     no longer named by a family. The result: Proportional = `Inter`, `egui-icons`, `Hack`;
     Monospace = `Hack`, `Inter`, `egui-icons`. If a family is missing, it is left as it is (no
     panic, as today). The doc comment says this, with ADR 0017 U16-Q6 and T362.
  2. **Text sizes stay** (`apply_text_sizes` and its constants are not changed); whether Inter at
     the same sizes reads well is the owner's hand check.
  3. **The notices:** in `tools/third-party-notices.ps1`, the section "Fonts" also holds Inter's
     licence, read from `crates/pw-loupe/assets/fonts/Inter-LICENSE.txt` (a path from
     `$repositoryRoot`, not from `epaint_default_fonts`' folder), first in the section, under the
     heading line `Inter-LICENSE.txt` in the same form as the other entries. Egui's own font
     licences stay (the `Ubuntu-Light` file is still in egui's crate and in the program). The
     script's top comment (line 3, "the fonts from egui's epaint_default_fonts") also names Inter's
     licence file. Then run
     the script (`.\tools\third-party-notices.ps1`) so that `THIRD-PARTY-NOTICES.txt` is made from
     it; its diff must show only the new Inter entry.
- **Tests to add (`shell.rs`):** the proportional family is exactly `Inter`, `egui-icons`, `Hack`
  and the monospace family exactly `Hack`, `Inter`, `egui-icons`; `font_data` holds `Inter`, and
  every name in every family is a key of `font_data`; no family names `Ubuntu-Light`; **no
  character becomes a box**: for each character of the list above (… · å ä ö Ä Å ø é ⅓ ⅔ × − – →
  ↔ ↑ ↓ ← ≥ ≤ • © « » ★ ✕ § ３ ５), each passed to `texts_missing_glyphs` as a one-character
  `String`, if today's fonts (built in the test: `FontDefinitions::default()` with `"Hack"` pushed
  last on the proportional family) have a glyph for it, `font_definitions()` has one too. If this
  test fails for a character, **stop and ask**; do not add or keep another font. **Existing tests** (an exception to rule 5 named by
  this task, and only this one): `font_definitions_append_hack_last_to_proportional` gets the new
  expected list (Inter in place of `Ubuntu-Light`); its name may stay. The arrow test and
  `default_fonts_miss_the_zoom_arrow` stay unchanged.
- **Not in this task:** text sizes and spacing; a monospace font other than `Hack` (U16-Q6 keeps
  `Hack`); any other weight of Inter (bold headings stay as egui draws them); ADR 0002 and
  `GUI_REQUIREMENTS.md` (the reviewer records the font there at Done); the release scripts
  (`release-build.ps1` checks that the notices are up to date, which point 3 keeps true).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency in any
  `Cargo.toml`; the font file is the one approved by the owner, placed by the reviewer. No
  download and no other font file.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff --stat` shows only the files above, and
  `THIRD-PARTY-NOTICES.txt`'s diff shows only the Inter entry.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added after U16-Q6 (owner, 2026-11-28) and T360's hand check; waits for the owner's approval of Inter 4.1 (OFL-1.1) and the download, the font files and its cold read |
| 2026-11-28 | Blocked | Cold read: `Ubuntu-Light` stays in `font_data` (egui panics if a family names a missing font), with a test that every family name is in `font_data`; the glyph test's baseline is built in the test, one-character strings, stop and ask if it fails; the notices script's top comment named. Before Open the reviewer checks, with the placed file, that Inter 4.1 plus `Hack` cover every character Ubuntu-Light covers today, and that `Inter-LICENSE.txt` has no e-mail address (`check.ps1`'s personal-data search). Still waits for the owner's approval of Inter 4.1 and the download |
| 2026-11-28 | Open | The owner approved Inter 4.1 (OFL-1.1) and its download (2026-11-28). The reviewer placed the files from `Inter-4.1.zip` (GitHub release v4.1 of rsms/inter, 33,707,794 bytes, SHA-256 `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`): `Inter-Regular.ttf` (411,640 bytes, SHA-256 `40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82`) and `Inter-LICENSE.txt` (the zip's `LICENSE.txt`, SHA-256 `262481e844521b326f5ecd053e59b98c8b2da78c8ee1bdbb6e8174305e54935a`, no e-mail address); `.gitattributes` got `*.ttf binary`. Glyph check from the fonts' cmap tables: every character of the list is in Inter or `Hack` wherever `Ubuntu-Light` or `Hack` had it today, and Inter also has ★ and ✓; ✕, ３ and ５ are in none of the fonts, before or after. The 61 code points only `Ubuntu-Light` has (rare Latin and Cyrillic letters, combining marks, ligatures such as ﬁ) are not in the program's texts |
| 2026-11-28 | Ready for review | Switched both font families to Inter in Ubuntu-Light's place, with Hack last for proportional text. The font order, registration and glyph tests passed. Regenerated the notices with only the Inter licence added and updated the test inventory. `check.ps1` was all OK outside the sandbox (3004 passed, 116 ignored, 0 failed). Readability at the existing sizes awaits the owner's hand check. |
| 2026-11-28 | Done | Review (reviewer): all three points and the named tests done; `check.ps1` all OK (3004 passed, 0 failed, 116 ignored; clippy clean, only cargo's incremental-cache hard-link notices); `THIRD-PARTY-NOTICES.txt`'s diff is only the Inter entry (96 lines added, none removed). The reviewer put back one sentence in `font_definitions`' doc comment (why `Hack` stays last, T155). Recorded at Done: Inter in ADR 0002 §1 and `GUI_REQUIREMENTS.md` §6 (owner, 2026-11-28); a CHANGELOG line (Changed). Leftovers: none; the look at today's text sizes is the owner's hand check (the U16 row of `plans/adr-0018-0025-steps.md`) |
| 2026-11-28 | Hand-checked | The owner's hand check of Inter at today's text sizes: approved with no change |
