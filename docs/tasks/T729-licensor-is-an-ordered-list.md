# T729. H2: Licensor is an ordered list, as ExifTool writes it — Ready for review

- **Why:** the small task before 4c in `plans/h2-chain.md`. The property table had Licensor as `Bag`. ExifTool writes it as `Seq`, warned when it met RawStride's `Bag`, and the safe write refuses that warning.
- **The user notices:** nothing; RawStride's own writing is still off.
- **What must never happen:** the list type of a Licensor that is already in a sidecar changes when something in it is edited.
- **Crate:** `rawstride-metadata`. **Files:** `src/properties.rs`, `src/sidecar_changes/tests.rs`, this chain's documents and ADR 0007 §3.
- **What:** `list_kind` gives `Seq` for `plus:Licensor`. The two expected warnings go from the comparison of the two writers.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Ready for review | Made by the reviewer. **What it rests on:** ExifTool 13.64, run on a new file, writes `rdf:Seq` for Licensor as for Image Creator and Copyright Owner, and changes a `Bag` to `Seq` with a warning. A web search's summary of the PLUS specification says a sequence too; the page itself could not be opened from here (its host is not allowed). A `Bag` that another program wrote keeps its type when RawStride changes it: the engine's check demands the same list (`same_list` in `check_values.rs`). When ExifTool makes such a write its warning still refuses it, as today. The test that failed once in T728 for a missing warning of this kind no longer expects any. Linux with ExifTool 13.64: 953 passed, 5 failed (the known move tests) |
