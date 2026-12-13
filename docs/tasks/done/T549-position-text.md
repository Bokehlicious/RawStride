# T549. Reading and showing coordinates and altitude as text — Done

- **Why:** ADR 0028 L1-Q1: the metadata window gets a line for the coordinates and one for the
  altitude in metres (negative below sea level). Accepted: decimal degrees,
  degrees-minutes-seconds and a pasted "lat, lon". A text that cannot be read gives the field's
  error and nothing is written. This task makes the plain functions; T550 uses them.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/position_text.rs` (new),
  `crates/rawstride/src/lib.rs` (the `mod position_text;` line beside `capture_time_text`:
  `editor.rs` is a module of the library, not of `main.rs`), `docs/test-inventory.md`.
- **Model:** Sonnet — one new file of plain functions, named here, with every rule and test
  specified.
- **What:** Until T550 the functions are used only by tests: put
  `#[allow(dead_code)] // used by T550` on the module line, as `main.rs` does for other waiting
  items; T550 removes it.
  1. **`parse_coordinates(text: &str) -> Result<Option<(String, String)>, CoordinateError>`.**
     A blank text is `Ok(None)`. Before anything else: `−` (U+2212) counts as `-`, `º` (U+00BA)
     as `°`, `′` and `’` as `'`, `″`, `”` and `''` as `"`, and a non-breaking space as a space.
     - **Decimal comma first.** A text with no `.` in which a `,` stands directly between two
       digits (`59,33`, `59,33, 18,07`, `59,18`) gives `CoordinateError::DecimalComma`; it is
       never read as latitude 59 and longitude 33. `59, 18` (a space after the comma) and
       `59.33,18.07` are two coordinates.
     - **Splitting into two.** The text is split at a `,` or `;`; if it has neither, at the
       letter N or S that ends the first coordinate (`59°19'45.6"N 18°4'7.2"E`); if it has no
       letter either, at white space, and then each part must be a decimal number
       (`59.33 18.07`; `59 18` is latitude 59 and longitude 18). Not exactly two parts gives
       `CoordinateError::NotTwo`.
     - **One coordinate** is either a decimal number (`59.329323`, `-18.0686`, `+18.0686`), or
       degrees with `°`, alone (`18°`, `59.3293°`: whole or decimal, the digits typed are kept)
       or followed by minutes with `'` and optionally seconds with `"` (`59°19'45.6"`,
       `59°19.76'`; seconds only after minutes, `59°45.6"` is `NotReadable`); white space
       between the parts is allowed, but without `°` the text is a decimal number, never
       minutes. Degrees are whole when minutes follow; minutes are whole when seconds follow;
       minutes and seconds are below 60.
       A number is digits with at most one `.` and digits on both sides of it (`.5`, `59.` and
       `1e1` are not readable).
     - **Letters:** one optional letter, before or after the coordinate, either case: N or S on
       the first coordinate, E or W on the second; S and W make it negative. A letter on the
       wrong coordinate (`18 E, 59 N`) or a letter together with a sign is
       `CoordinateError::NotReadable`.
     - **Ranges,** after conversion, inclusive: |latitude| ≤ 90, |longitude| ≤ 180
       (`CoordinateError::LatitudeRange`, `LongitudeRange`). Every other fault is `NotReadable`.
       No texts here.
     - **The result** is two plain signed decimal texts: a decimal number keeps the digits typed,
       without `+`, with `-` for a negative or S/W one; degrees-minutes-seconds become decimal
       degrees rounded to eight decimals, trailing zeros and a trailing `.` removed. `-0` becomes
       `0`.
  2. **`parse_altitude(text: &str) -> Result<Option<String>, AltitudeError>`.** Blank is
     `Ok(None)`. A decimal number of metres as in point 1 (`−` counts as `-`), optional sign,
     optionally followed by `m` or `M` with or without a space; |altitude| ≤ 100000. The result
     keeps the digits typed, without `+`. A `,` anywhere is `AltitudeError::DecimalComma`
     (`12,5`, `1,000`); anything else is `AltitudeError::NotReadable` or `AltitudeError::Range`.
  3. **`coordinates_text(latitude: &str, longitude: &str) -> String`** and
     **`altitude_text(altitude: &str) -> String`** show the texts T546 reads (plain signed
     decimal texts): `59.329323, 18.068581` (each rounded half away from zero to six decimals,
     trailing zeros and a trailing `.` removed, `-0` shown as `0`) and `-12.5` (rounded the same
     way to one decimal). When either coordinate is not a number, both are shown as they are,
     joined with `, `. These are value formats, not sentences: the window's labels and errors
     are made in `editor.rs` (T550).
  4. `parse_coordinates(&coordinates_text(a, b))` gives back `a` and `b` within 0.000001°.
- **Tests to add:** in the new file's `mod tests`: each accepted form, north and south, east and
  west, letters before and after; `59,33`, `59,33, 18,07`, `59,33 18,07` and `59,18` give
  `DecimalComma`; `59.33,18.07`, `59.33, 18.07`, `59.33 18.07` and `59.33; 18.07` give the same
  two; `59 18` is 59 and 18; `59°19'45.6"N 18°4'7.2"E` without a comma; `95, 10`, `10, 190`,
  `90°0'1"N, 10`, `59°61'N, 18°E`, `18 E, 59 N`, `-59 N, 18`, one coordinate, three, `.5, 1` and
  text give their errors; `−59.5, 18` and `59º19′45.6″N, 18°E`; `59°N 18°E` and
  `59.3293° N, 18.0686° E` are read, `59.5°19'N, 18°E` and `59°45.6"N, 18°E` are not; DMS
  rounded to eight decimals;
  altitude `-12.5`, `+12.50`, `12 m`, `12M`, `12,5`, `1,000`, `100001`, `abc`, blank; the display
  functions with rounding, trailing zeros and `-0`; point 4 for a few values.
- **Not in this task:** using the functions in the window (T550); other forms (UTM, plus codes).
- **Rules:** `AGENTS.md`; `README.md`. No dependency (no regex crate): plain string handling.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task file (`README.md` rule 11).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (waits for T548) |
| 2026-12-13 | Blocked | Cold read: the `mod` line moved from `main.rs` to `lib.rs` (`editor.rs` is in the library); `dead_code` until T550; how a text is split in two (comma, letter, white space), the DMS and number forms, the Unicode marks, the letters on the wrong coordinate, rounding and `-0` written out; tests added for them |
| 2026-12-13 | Open | T548 is done; the cold read and the chain review (T546's log) are done |
| 2026-12-13 | Ready for review | Added position parsing and display with eleven unit tests. Owner clarified that the degree sign can stand alone, minutes require whole degrees, and seconds require minutes. Ordinary check all OK. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7b5534761c399ba68ad81f50699e386fc4eead2b<br>Tested state: files 66d7408459a782d45fc0f6bfc20a975326d24e66cd670ef2766036e024fd1463<br>Tested state at end:<br>Tested state: HEAD 7b5534761c399ba68ad81f50699e386fc4eead2b<br>Tested state: files 66d7408459a782d45fc0f6bfc20a975326d24e66cd670ef2766036e024fd1463<br>Tested state: unchanged during the run |
| 2026-12-13 | Ready for review | The text of point 1 and the tests clarified by the reviewer (owner, 2026-12-13): the agent found that point 1 demanded minutes after `°` while the tests read `18°E`. Degrees with `°` may stand alone, whole or decimal. The agent had the same text before it wrote the code |
| 2026-12-13 | Done | Review: the functions and the tests are as the task and its clarification say; the results are of the form `Edit::Position` takes (T547). Nothing to change in the code. The reviewer's `.\tools\check.ps1` on the agent's tested state (files `66d74084…`): all OK, 4310 passed, 0 failed, 141 ignored, no clippy warnings. No ignored run: the task names none. The total in `docs/test-inventory.md` corrected by the reviewer. The owner's decision on `°` is in ADR 0028 L1-Q1. No leftovers. No line in `CHANGELOG.md`: nothing reaches the user until T550 |
