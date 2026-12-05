# T453. Catalog: the search table and the shared text normalisation (ADR 0030 K1c) — Done

- **Why:** ADR 0030 §5.1, K-Q14–K-Q16: the catalog's search finds each word of the search box
  anywhere inside the same ten fields as a folder tab, case-blind, with å, ä and ö told from a and
  o, and gives the same hits as a folder tab. One normalisation function serves both, so they
  cannot drift apart. Third of four tasks: T451 → T452 → T453 → T454 (the measurement).
- **Crates:** `rawstride-core`, `rawstride` (the shell; one function's body), `rawstride-catalog`.
  **Files:**
  - `crates/rawstride-core/src/lib.rs`;
  - `crates/rawstride/src/meta_filter.rs`;
  - `crates/rawstride-catalog/src/schema.rs`;
  - `crates/rawstride-catalog/src/writer.rs`;
  - `crates/rawstride-catalog/src/reader.rs`;
  - `crates/rawstride-catalog/src/lib.rs` (the module comment, point 7);
  - `crates/rawstride-catalog/src/tests.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — more than one crate; SQL whose hits must equal the folder search's.
- **What:**
  1. **The normalisation** (K-Q16), in `rawstride-core`'s `lib.rs`:
     `pub fn normalized_text(text: &str) -> String`, `text.trim().to_lowercase()`, with a doc
     comment saying that it is the one normalisation of the folder search and the catalog, that it
     ignores case and keeps diacritics (`å` stays `å`, `é` stays `é`), and that the catalog stores
     and searches only its output. `#[must_use]`. Tests in the crate's existing `mod tests`.
  2. **The folder search uses it**, in `crates/rawstride/src/meta_filter.rs`, without a change of
     behaviour: `normalized` returns `rawstride_core::normalized_text(text)` (its callers stay as
     they are); in `ImageValues::texts` the `.map(str::to_lowercase)` after the `trim` becomes
     `.map(rawstride_core::normalized_text)`; in `Filter::search_outcome` `word.to_lowercase()`
     becomes `rawstride_core::normalized_text(word)` (a word from `split_whitespace` has nothing
     to trim, so the result is the same). Nothing else in the file changes, and no existing test
     is changed.
  3. **The search table** (K-Q14), added to T451's migration 0 (T451, point 7, says why it is
     not a migration of its own):
     ```sql
     CREATE VIRTUAL TABLE search USING fts5(text, tokenize = 'trigram case_sensitive 1');
     ```
     One row per image, `rowid` = `images.id`. `case_sensitive 1` because the text is already
     normalised in Rust: SQLite folds nothing itself (with `case_sensitive 1` the bundled
     SQLite 3.54.1 folds neither case nor diacritics), so it cannot fold differently from
     `normalized_text`; test 4 shows it. The table adds five shadow tables (`search_data`,
     `search_idx`, `search_content`, `search_docsize`, `search_config`) to `sqlite_schema`. T451's
     test 1 looks tables up by name; add `search` to the names it looks up (the one change to an
     existing test this task may make, an addition; say so in the log).
  4. **The search text of an image:** the ten fields of the search box (K-Q15, the same as
     `SEARCH_FIELDS` in `meta_filter.rs`): `file_name`, `title`, `headline`, `description`, each
     keyword, each person shown, `location`, `city`, `country`, each creator; each value through
     `normalized_text`, empty ones left out, joined with `'\n'`. A search word never holds a
     `'\n'` (it comes from `split_whitespace`), so a hit never spans two values, as in the folder
     search, which tests each value on its own. A private function in `writer.rs` makes it from an
     `ImageRecord`, with a comment that its list of fields must stay the same as `SEARCH_FIELDS`
     in `crates/rawstride/src/meta_filter.rs` (the two lists are tied together only by test 2
     here and the test named there; moving the list to a shared crate is K5's).
  5. **Upkeep**, in T452's batch transaction: an upsert deletes the image's `search` row and
     inserts it again (`DELETE FROM search WHERE rowid = ?`, `INSERT INTO search(rowid, text)
     VALUES (?, ?)`, the id from T452's `RETURNING id`); a remove deletes it, with the id from
     `DELETE … RETURNING id` on `images` (the FTS5 table has no foreign key, so `ON DELETE
     CASCADE` does not reach it). A statement with `RETURNING` is run as a query (rusqlite's
     `execute` refuses a returned row), and `removed` then counts the rows returned (0 or 1);
     T452's tests 5 and 12 pass unchanged. So after every `Change` the search table holds exactly the
     images of `images`, and a failed batch leaves it as before. A later delete of a `folders` or
     `volumes` row (K2, K6) cascades to `images` but not to `search`: whoever writes such a delete
     removes the `search` rows first (a note for K2 in the step plan).
  6. **The search** (`reader.rs`): `pub fn search(&self, text: &str) -> Result<Vec<i64>,
     CatalogError>`, the ids of the images whose search text holds every word, ascending. The
     words are `text.split_whitespace()`, each through `normalized_text` (the same split as
     `Filter::search_outcome`). No word: every image's id (`SELECT id FROM images ORDER BY id`).
     A word of three or more characters (`chars().count()` of the normalised word) goes into one
     FTS5 query string: each such word written `"<word>"` with every `"` inside doubled, joined
     with ` AND `; that whole string is **bound as one parameter** (`search MATCH ?1`), never
     written into the SQL text. A word of one or two characters, which a trigram cannot match,
     is a condition `instr(text, ?n) > 0` on the same row, each word its own bound parameter (a
     scan, slower, the same hits). When there is no long word the statement has no `MATCH`, only
     the `instr` conditions. All conditions are combined with `AND` in one statement on
     `search`, `ORDER BY rowid`. The SQL text is built only from fixed pieces and parameter
     numbers. Missing images (`images.missing = 1`) are included; K5 and K6 decide how they are
     shown.
  7. **`lib.rs`** of `rawstride-catalog`: the module comment names the search.
- **Tests to add:**
  - In `rawstride-core`: `normalized_text` trims, lower-cases `"  ÅSA Öland "` to `"åsa öland"`,
    keeps `"é"` as `"é"`, and leaves `"ß"` as `to_lowercase` does.
  - In `rawstride-catalog`'s `src/tests.rs` (a temporary folder per test as in T451), catalogs
    written through the `Writer`. "Finds X" means X's id is among the hits and "not X" that it is
    not, so another image of the same catalog holding the word (`ol` in `Stockholm`) does not
    break a test; "finds only" and "nothing" are exact:
    1. `fiskgjuse` as a keyword: found by `gjuse`, `FISK`, `fiskgjuse`, `skg` and `iskgjus`
       (part of a word, K-Q14); not by `fiskgjusar`.
    2. All ten fields: for each of the ten in turn, an image with a word only in that field is
       found by it (as `quick_search_requires_each_word_in_the_name_or_a_selected_iptc_field` in
       `meta_filter.rs`). The file name is always part of the search text, so every other
       image's file name is `x1.jpg`, `x2.jpg`, … and holds none of the words searched. An image
       whose word is only in `copyright_notice` or `camera` is not found by it (K-Q15).
    3. Several words: `sun beach` finds an image with title `Sunset` and keyword `Beach`, not
       one with only one of them; `"SUN\u{2003}beach"` (a wide space) the same as `sun beach`;
       `""` and `"   "` give every image.
    4. å, ä and ö (K-Q16), in a catalog of their own holding only these four images, file names
       `x1.jpg` … `x4.jpg`: cities `Åsele`, `Asele`, `Öland` and `Oland`. `åse` finds only
       `Åsele`, `ase` only `Asele`; `å` finds only `Åsele` (one letter, K-Q16's own example);
       `öl` finds only `Öland` and `ol` only `Oland` (a two-letter
       word, the scan); `öland` finds only `Öland` and `oland` only `Oland` (the trigram). Test
       literals are written in NFC (precomposed) form.
    5. Short words: `a` and `gj` find the images holding them anywhere; a two-letter word
       together with a long word needs both (the image holding only the long word has a file
       name without the two-letter word, for example `x1.jpg` with the word `gj`).
    6. Quoting, none of it an error and none finding anything in a catalog whose images hold none
       of these texts: `a"b` and `x"` (a `"` in a long and a short word); `it's` and `ab'c` (a
       `'` in a word of three or more, which goes into the bound MATCH string); `x' OR 1=1 --`.
    7. Upkeep: after an upsert that changes the keyword `fiskgjuse` to `havsörn`, `gjuse` no
       longer finds the image and `örn` does; after a remove, nothing finds it; after a failed
       batch (T452 test 4's kind), the search's hits are as before it.
    8. At the end of tests 1–7, in each test's catalog, `search` and `images` hold the same ids
       (a plain query; one helper called by each test).
  - In `meta_filter.rs`: no new test; the existing tests pass unchanged (point 2).
- **Not in this task:** the measurement on about 250,000 images (T454); the filter rows, value
  lists and sorting in SQL, and moving the filter model to a shared crate (K5); a search command
  in the program (K5).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside
  tests. No `unsafe`. In `rawstride`, only the three changes of point 2. If the bundled SQLite
  lacks FTS5 or the `trigram` tokenizer (an error at migration 0), stop and report; do not turn on
  another feature. `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK and `git status --short` shows only the files
  above (the new ones untracked) and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added; waits for T452, the cold read and the chain review |
| 2026-12-05 | Blocked | Cold read: point 2 leaves the folder search unchanged; the bundled SQLite 3.54.1 has FTS5 and `trigram` with `case_sensitive`. Fixed: `lib.rs` added to the files; the MATCH string bound as one parameter, the SQL built from fixed pieces; the word length counted after normalising; no word, only short words and `ORDER BY rowid` stated; the id from `RETURNING id`, the remove by `DELETE … RETURNING id`, since FTS5 has no foreign key (a K2 note in the step plan for folder and volume deletes); T451's test 1 may be extended for the shadow tables; a comment ties the ten fields to `SEARCH_FIELDS`; tests 2, 4, 5, 6 and 8 made exact (file names without the searched words, test 4 in a catalog of its own, `'` in a long word, test 8 per test); Done when by `git status --short` |
| 2026-12-05 | Blocked: waits for T452 | Chain review (see T451's log): `search` added to T451 test 1's names; `removed` counted from `RETURNING`; `å` alone in test 4 |
| 2026-12-05 | Open | T452 done. The cold read and chain review are recorded above. |
| 2026-12-05 | Ready for review | Added shared normalisation, transactional FTS5 index upkeep and catalog search. Added seven catalog tests and one core test. Extended T451 test 1 by adding `search` to the table names it checks. `check.ps1`: all OK (3562 passed, 134 ignored, 0 failed).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 480080df0d4c62d391a8c119d361bc77d50f548b<br>Tested state: files c819cdc5b40e72efbdd2662d01040f5ee784c21053a718185ca59774b7105596<br>Tested state at end:<br>Tested state: HEAD 480080df0d4c62d391a8c119d361bc77d50f548b<br>Tested state: files c819cdc5b40e72efbdd2662d01040f5ee784c21053a718185ca59774b7105596<br>Tested state: unchanged during the run |
| 2026-12-05 | Done | Reviewed: the code matches points 1–7; nothing sent back. The reviewer's `.\tools\check.ps1`: all five steps OK, 3562 passed, 134 ignored, 0 failed, no code warning, state unchanged during the run (the same `files` as the agent's). Independent review (one fresh agent, owner's yes): no blocking fault. Its findings: (1) a folder tab searches every language of a text, `ImageRecord` holds one value: K2–K5 note in the step plan; (2) about 1,000 short words give an error, (3) a NUL character in a value or word, (4) the quoting test shows only no error: `known-limits.md`, the catalog's search; (5) a development catalog made before this task lacks `search`: nothing done, no program links the catalog. No change-log line (nothing a user sees yet). T454 set Open |
