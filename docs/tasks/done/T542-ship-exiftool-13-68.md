# T542. Ship and pin ExifTool 13.68 (security update) — Done

- **Why:** the check before a release (`docs/distribution.md`, "Making a release"): a security fix
  in ExifTool is taken in, and tested, before the release. exiftool.org marks 13.68 (2026-12-10)
  "Security update"; RawStride ships 13.64. ADR 0002 §2.5: a version is shipped only after the
  real-file tests of `rawstride-metadata` and `rawstride-imagecheck` pass with it. This task changes
  the pinned version everywhere and runs those tests. The lowest version the program accepts
  (`MIN_EXIFTOOL_VERSION`, 13.64) stays.
- **The owner's approval (2026-12-12):** ExifTool 13.68 is in `D:\PhotoWorkflowData\exiftool-13.68\`
  (`exiftool.exe` with `exiftool_files`; the reviewer downloaded it and checked the zip's SHA-256).
  The ExifTool installed on PATH (13.64) is not replaced.
- **Crates:** none. **Files:**
  - `.github/workflows/ci.yml` (the "Install ExifTool" step: `EXIFTOOL_VERSION`, `EXIFTOOL_SHA256`
    and its comment)
  - `tools/package-dist.ps1` (`$exifToolVersion`, `$exifToolSha256`, the usage comment)
  - `tools/third-party-notices.ps1` (`$exifToolVersion`)
  - `THIRD-PARTY-NOTICES.txt` (the ExifTool paragraph's version)
  - `third_party/README.md` (the ExifTool row)
  - `docs/distribution.md` (the ExifTool row and the `-ExifToolZip` example)
  - `docs/adr/0002-licensing.md` (§2.5: the version shipped today)
  - `docs/TESTING.md` (§9: the sentence about the golden answers' ExifTool version)
  - this task's own file (status and log)
- **Model:** Opus — nine files, and a failing real-file test with a new ExifTool has to be read
  and explained.
- **What:**
  1. **The checksum.** exiftool.org's `checksums.txt` lists `SHA2-256(exiftool-13.68_64.zip)=
     5a8826d52ecbf52147ad97326b00b35e00168b83fa068931f11be3984295b7bf` (read 2026-12-12). Check
     that it still does. Download the zip from the URL CI uses
     (`https://sourceforge.net/projects/exiftool/files/exiftool-13.68_64.zip/download`) into a new
     folder of its own under `%TEMP%` and check its SHA-256. If either value differs, or a newer
     version than 13.68 is out, stop and report. Delete the download afterwards.
  2. **CI.** In `ci.yml`, set `EXIFTOOL_VERSION: "13.68"` and `EXIFTOOL_SHA256` to that value, and
     rewrite the comment above it to say where the value was checked (which file, the date, T542).
     Nothing else in the workflow changes.
  3. **Packaging and notices.** In `tools/package-dist.ps1` set the version and SHA-256 (they must
     match CI), and the usage comment's file name. In `tools/third-party-notices.ps1` set the
     version. In `THIRD-PARTY-NOTICES.txt` change the version in the ExifTool paragraph by hand,
     to exactly the text the script would write (read the script; do not run it). `release.yml`
     regenerates the file and compares. Nothing else in it changes. Check that
     `D:\PhotoWorkflowData\exiftool-13.68\exiftool_files` still holds `LICENSE` and
     `Licenses_Strawberry_Perl.zip`, which the paragraph names, and that
     `exiftool_files\windows_exiftool.txt` still says "the same terms as Perl itself" (the
     paragraph's longer quote is not in the package and is not checked); report any difference.
  4. **Documents.** `third_party/README.md` and `docs/distribution.md`: 13.64 → 13.68 where they
     name the version shipped or pinned. In `docs/adr/0002-licensing.md` §2.5, "today **13.64**
     (2026-11-22, T270; ADR 0007 §9.7)" → "today **13.68** (2026-12-12, T542; a security update)".
     In `docs/TESTING.md`, the reference answers "were generated with ExifTool 13.64" stays,
     and the rest of that sentence (", the version used for the local `tools/check.ps1`
     verification and in CI") goes.
     Every other mention of 13.64 stays: it is the lowest version, a test value or a record of a
     measurement.
  5. **The tests with 13.68.** With `D:\PhotoWorkflowData\exiftool-13.68` first on PATH (for the
     command's own process only), `PW_EXIFTOOL_PL` cleared and
     `PW_TESTDATA=D:\PhotoWorkflowData\RAW`, all set in the same command as the run (the shell may
     keep no variables between commands): first `.\tools\check.ps1`, then
     `.\tools\check.ps1 -Ignored`. In the same command log `exiftool -ver`, which must answer
     13.68. Each run overwrites `test-output.txt`: record the first run's summary, `Mode`,
     `PW_TESTDATA` and `Tested state` lines before the second starts. A failing test is reported
     with its output, not fixed; golden files are not regenerated (`PW_GOLDEN_UPDATE` is not set).
- **Tests to add:** none (no code changes).
- **Not in this task:**
  - `MIN_EXIFTOOL_VERSION`, `docs/building.md`'s "13.64 or newer", `docs/dev-setup.md` (what is on
    PATH).
  - `CHANGELOG.md` (the reviewer's, at Done).
  - The version number, and anything else of the release.
  - LibRaw and libjpeg-turbo (`docs/distribution.md`, "Exception for 0.11.0").
- **Rules:**
  - Nothing is written in `D:\PhotoWorkflowData\RAW`; the tests copy first.
  - Nothing is installed and no environment variable of the user or the machine is changed.
  - No new dependency. No other change to `ci.yml` than the step's two values and comment.
- **Done when:** `.\tools\check.ps1` and `.\tools\check.ps1 -Ignored` with 13.68 are all OK, the
  log has both summaries, and `git status` shows only the files above changed by this task.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Written for release 0.11.0. Open after the cold read |
| 2026-12-12 | Open | Cold read: `docs/TESTING.md` added (its sentence on the golden answers would become false); point 3's licence check names `windows_exiftool.txt`; no other version pin, and no test or golden answer depends on the number 13.64 |
| 2026-12-12 | Ready for review | Verified the 13.68 Windows ZIP SHA-256 against exiftool.org and the CI download. Both licence files and the Perl terms notice are present. Both runs printed `exiftool -ver: 13.68` with the RAW dataset set. The metadata and imagecheck real-file tests passed. Cargo audit reported four allowed unmaintained-dependency warnings. Clippy emitted no lint warnings. The raw-decode-bench build script reported its LibRaw path.<br><br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD bc7edeb7d4d8a50b6855f757f9aeb98388f29494`<br>`Tested state: files 1484881ff424843e66f9ba57f5e9cc63b62c1562305ac1ed13b56c52eb159c0c`<br>`Tested state at end:`<br>`Tested state: HEAD bc7edeb7d4d8a50b6855f757f9aeb98388f29494`<br>`Tested state: files 1484881ff424843e66f9ba57f5e9cc63b62c1562305ac1ed13b56c52eb159c0c`<br>`Tested state: unchanged during the run`<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`commit message hooks: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK`<br>`cargo doc --workspace --no-deps: OK`<br><br>`Mode: ignored`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD bc7edeb7d4d8a50b6855f757f9aeb98388f29494`<br>`Tested state: files 1484881ff424843e66f9ba57f5e9cc63b62c1562305ac1ed13b56c52eb159c0c`<br>`Tested state at end:`<br>`Tested state: HEAD bc7edeb7d4d8a50b6855f757f9aeb98388f29494`<br>`Tested state: files 1484881ff424843e66f9ba57f5e9cc63b62c1562305ac1ed13b56c52eb159c0c`<br>`Tested state: unchanged during the run`<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`commit message hooks: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK`<br>`cargo doc --workspace --no-deps: OK` |
| 2026-12-12 | Done | Reviewed: the diff is the listed files only, each a change of the version or SHA-256 and the sentence in `docs/TESTING.md`. The agent's ignored run is on the tested state of this commit (`Mode: ignored`, `PW_TESTDATA: set`, all OK, unchanged), so it was not run again; the reviewer's `.\tools\check.ps1` with 13.68 first on PATH: all OK, no clippy warnings. No hand check (a version change, as T270). Left: `docs/distribution.md` says `docs/building.md` names the tested ExifTool version, but it names only the lowest (older than this task; `known-limits.md`, "For developers") |
