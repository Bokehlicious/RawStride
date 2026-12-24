# T695. H2: a second reading in the sidecar's check — In progress

- **Why:** ADR 0032 H2, Q-E15; an independent review of T692 and T693 (owner, 2026-12-24). It found no input that damages a file, but
  three things to better: the check of a changed sidecar reads it with the same reader as the writing, so one fault there passes both; an
  `xpacket` line that is not well written can hide that the file is read-only; and some rules that hold today have no test.
- **The user notices:** nothing. No other code uses the module yet, and it opens no file.
- **What must never happen:** a wrong result comes out because one piece of code misread the file; a right result is stopped by the second
  reading; a crash; work that grows faster than the file.
- **Crates:** `rawstride-metadata`. **Files:** two new ones, `src/sidecar_build/second_look.rs` and `second_look_tests.rs`;
  `src/sidecar_build.rs` (the modules' lines); `sidecar_build/check.rs` (calls it, its reason); `sidecar_build/rdf.rs` (`check_packets` only);
  `sidecar_build/tests.rs`, `change_tests.rs` and `values_tests.rs` (new tests, and helpers made visible); `docs/test-inventory.md`.
- **What:**
  1. **The second look** is the last step of the check, at every change and for a new sidecar. It gets the old file's text, the new file's
     bytes and the changes asked for, and nothing else: no place, no `SidecarBuild`, nothing from `xml.rs`, `rdf.rs`, `change.rs`' functions (also not `key_of`), `values.rs`'
     functions or `check_values.rs`. A name asked for is split here and looked up in `NAMESPACES`. The table `NAMESPACES`, the types that say what is asked for (`Change`, `Action`, `NewValue`…) and plain
     constants may be shared. It decodes the bytes itself with the standard library.
     For a new sidecar the old file is the empty frame that `new_sidecar` makes.
  2. **How it reads:** with `quick-xml`'s `Reader`, which also `xml.rs` cuts its text with; that much stays shared, and a comment says so. The rest is
     never done by calling or copying `xml.rs`. A name is its namespace's address and its local name. An unknown prefix or reference, or
     anything else it cannot read, is a fault. From the cold read of 0.41.0:
     - to be used, since they follow XML 1.0 on what the first check has passed: `Attribute::normalized_value` (version 1.0), `BytesText::xml10_content`,
       `resolve_xml_entity`, `QName::decompose`;
     - not to be used: `NsReader` and `NamespaceResolver` (they stop at 256 declarations on an element, where the module allows 10,000, take addresses
       as written, and look a prefix up through all that came before), `unescape` and `resolve_char_ref` without a look at what XML forbids and at line ends;
     - so namespaces are kept here: a declared address is normalised first, and addresses are numbered, so that a long one is not compared or copied for each name.
  3. **What it finds:** the properties are the attributes of each `rdf:Description` directly in `rdf:RDF` (`rdf:type` too, but no other `rdf:…`, no `xml:…` and no
     declaration) and its child elements. It checks, old against new:
     - a property that was removed is not there, one that was set is there exactly once, as an attribute or an element;
     - a **text** that was set reads as exactly the one given. As an element it has only declarations as attributes, and only text and references in it;
     - a **list** has exactly the texts given, in that order, in one `rdf:Bag` or `rdf:Seq`, the old kind when it was there;
     - **languages** stand in one `rdf:Alt`, each given one once with its text, compared without regard to ASCII case only. At the top, every other old language is there
       with its old text, and no more. In a structure's field, exactly the languages given are there;
     - a **structure** is read in three forms: a nested `rdf:Description`, `rdf:parseType="Resource"`, or attributes on its own element. A single one is one entry that
       comes from the old one, if there is one. Of several, the entries are as many as given and in that order; the number of an old entry counts the `rdf:li` in that same property or
       field of the old file. In each, a field given as set reads as given by these same rules, once; one given as kept is the same as in the old entry; and any other field
       there is the same as in the old entry. With `from: None` only the fields given are there;
     - left to the first check, which knows the table: a field that is *missing* though it should have stayed, and a known one that is *still there* though it should have gone;
     - no `xml:lang` stands in a value that was set, except on the `rdf:li` of languages and in what was kept, and none holds for it from outside;
     - every other property is there, in the same order and no more, and means the same: the same names, attributes, texts and structure all the way in, whatever
       the prefixes, comments and processing instructions too;
     - outside the properties, the elements, attributes, comments and processing instructions are the same and in the same order, except one added `rdf:Description`
       with an empty `rdf:about` when there was none. White space and declarations are not compared there.
  4. **Its own reason:** `CheckFault::SecondReading`, so that a test and a log can tell which of the two found it. The first check runs first
     and keeps its reasons. If the first says yes and the second no, no bytes come out.
  5. **Limits:** it runs after the first check, so size, levels and attributes are already within the limits. It does not call itself
     once per level without need; 200 levels must be safe on a small stack, as in `xml.rs`.
  6. **`xpacket`:** what cannot be read as attributes in an `xpacket` line, and an attribute given twice in it, refuses the file as `UnknownFrame`, wherever it stands in the line, instead of
     being passed over (`check_packets`). The fault is noted and the rest is still read as far as it goes: `end='r'` among what was read in any of the lines, also as the second `end`, is still `ReadOnly`.
     The comment there that says a fault is not one is changed. ExifTool then does the write, as today. If a sample, the
     golden file or an existing test holds such a line, stop and report it.
- **Tests to add** (all text made up):
  - the second look by itself, called directly with a wrong result: a removed property still there, also under another prefix or as an attribute; one that
    stands twice; a wrong text, order, language, entry or field; the text right but in another namespace, also by the default namespace; a language that
    holds from outside; another property lost, moved, added or changed, or one whose bytes are the same but whose prefix means something else;
    an unknown prefix or reference. Each is `SecondReading`.
    A comment or an `rdf:about` outside the properties that is lost or changed, too;
  - that the check calls it: right code never gives yes and then no, so the test reads a file and then replaces the private `text` of the `SidecarBuild` with one of the same length whose
    removed property holds an `&` without its `;`. The first check does not read the old text again, the second look does;
  - right results it must not stop: every form of T692's point 5, other prefixes, CRLF, UTF-8 with a byte order mark, both UTF-16, references, white space in attributes and
    texts, comments, a property that is `Unchangeable` beside the changed one; `SV` given where the file has `sv`; languages in a field where an old one goes; an element with 10,000 declarations;
  - in the reader, what the review found no test for:
    - an attribute without a prefix does not take the default namespace (`xmlns="http://ns.adobe.com/xap/1.0/" Rating="3"`);
    - two line breaks in a row in an attribute are two spaces;
    - a no-break space and other white space that is not XML's counts as text between elements;
    - references in a namespace's address and in `xml:lang` are resolved (`xml:lang="s&#118;"` beside `"sv"` is a repeated language);
    - `xmlns:xml` with its own address is allowed; a backtick is no quote; U+00B7 is allowed inside a name and U+037E is not;
    - the frame: `begin` with `end='r'` and `begin` with `end='w'` in one line; an end before the outermost element; a begin inside it with its end after; CDATA directly in
      `x:xmpmeta`; point 6, in both lines;
  - in the check: a removal that takes more than the attribute and its white space, such as an unused `xmlns:` beside it, a text that is set in another place
    than its own, an `rdf:Description` that is added with more on it than its `rdf:about`, and a property whose reason for not being changeable is another one after the change.
- **To measure, and write in the log:** the time and the most memory of a change with and without the second look, for an ordinary sidecar, for one of about 5 MB,
  and for the strange shapes: many elements, one element with 10,000 declarations around many others, unique namespaces, one address of several MB that many elements use, 190 levels. It must follow the size.
- **To try, and not keep:** at least 150,000 made-up files with random changes, all kinds: the second look accepts every result the first accepts. And these faults, put into
  the shared reader one at a time, each giving a wrong result that the first check lets through and the second stops: an attribute without a prefix
  takes the default namespace; references not resolved (the file has `A &amp; B` and the text asked for is literally `A &amp; B`); an inherited language not seen; a second property of the same name not seen.
- **Not in this task:** a lower size limit (4b); any change of what is written; lists or structures read in more forms.
- **Rules:** `AGENTS.md` §3, §4, §5 and §7. No new dependency and no new feature of `quick-xml`. No existing test's expectation is changed. The branch is `h2/sidecar-write`.
- **Checks while working** (the same exception from `AGENTS.md` §5 as for T692–T694, owner, 2026-12-23): `cargo fmt --all --check` where it runs, else `rustfmt --check` on the files;
  `cargo test -p rawstride-metadata`; `cargo clippy -p rawstride-metadata --all-targets`. The reviewer runs `check.ps1` on GitHub.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` and `git status` show only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-24 | Open | Written after the independent review of T692 and T693. The owner said yes to the task, and to an agent of its own that writes the code while the reviewer reviews it. Waits for its cold read |
| 2026-12-24 | In progress | Cold read (a fresh agent): nothing needs the owner, not split. Written in: languages in a structure's field are all given, so an old one goes there (as written it would have stopped right results); what "reads as" means; the forms of a structure and entries without an old one; what stands outside the properties is compared too; which of the library's functions may be used, since its own namespaces stop at 256 declarations; a repeated `end` in an `xpacket` line; how a test can show that the second look is called |
