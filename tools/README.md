# tools

Developer scripts (PowerShell) and benchmarks: preview extraction speed,
ingest throughput per drive, and catalog query timings.
`iptc-table.ps1 -Json <TechReference JSON>` regenerates `crates/rawstride-metadata/src/iptc_table.rs` (ADR 0007 §3).
`third-party-notices.ps1` makes `THIRD-PARTY-NOTICES.txt` in the repository root (ADR 0031 RL3) from
the vcpkg packages' copyright files, egui's font licences and cargo-about's output (`about.toml`,
`third-party-notices.hbs`); it needs cargo-about 0.9.3 and the vcpkg packages, and is run again, and
its result committed, when `Cargo.lock`, `vcpkg.json` or ExifTool's version changes.

`natural-earth-convert` reads the seven Natural Earth shapefile datasets for land, lakes,
country borders and populated places listed in `crates/rawstride-map/data/natural-earth.txt`.
Download the archives from naturalearthdata.com or use Natural Earth's download server
`naciscdn.org/naturalearth/` if the site's download address fails. Unpack each archive into its own
folder under `D:\PhotoWorkflowData\natural-earth`. After `cargo build --workspace`, run
`.\target\debug\natural-earth-convert.exe D:\PhotoWorkflowData\natural-earth crates\rawstride-map\data\natural-earth.rsmap`
from the repository root. Commit the generated map and run the tool again only when renewing
the data.

`raw-engine-bench` (a workspace member, not shipped) measures the Rust RAW decoder `rawler` 0.8.0
against LibRaw through `rawstride-libraw` for ADR 0033 Y0: time on one thread and on all threads, peak
memory and the stop points per configuration (`measure`, one child process per run), the pixel
difference of the full images as they come and linear (`compare`), and TIFF images for the owner's
look (`save`); `raw-engine-bench\run.ps1 -Files …` writes under `D:\PhotoWorkflowData\analysis\`
(`raw-engine-bench\README.md`).
`package-dist.ps1` makes the portable zip `RawStride-<version>-windows-x64.zip` and its folder in
`target\dist\` (ADR 0031 RL4; `docs/distribution.md`): the release exe, the four MSVC runtime DLLs,
ExifTool, `LICENSE`, `THIRD-PARTY-NOTICES.txt` and `README.txt`. A zip made by hand is for testing;
a release zip is made by the release workflow, not by hand.
`package-msi.ps1` makes the installer `RawStride-<version>-windows-x64.msi` in `target\dist\` (ADR 0031
RL9) from the program folder `package-dist.ps1` makes (run that first) and `msi\RawStride.wxs`: per
user, into `%LOCALAPPDATA%\Programs\RawStride`, without `README.txt`. It needs WiX 7.0.1
(`dotnet tool install --global wix --version 7.0.1`), validates the MSI and compares an
administrative image of it with the folder; it installs nothing. `-Version <x.y.z>` gives the same
files another version, for the upgrade test only. A release MSI is made by the release workflow,
not by hand.
`release-build.ps1 -Section <name>` builds a release (ADR 0031 RL6; `docs/distribution.md`): it
checks that `THIRD-PARTY-NOTICES.txt` is up to date, builds the release exe with the build machine's
paths remapped and checks it, runs `package-dist.ps1 -NoBuild` and `package-msi.ps1` (the zip and
the MSI), and writes `SHA256SUMS.txt` (both files) and `release-notes.md` (from `CHANGELOG.md`'s
section `<name>`) in `target\dist\`. The release workflow
`.github/workflows/release.yml` runs it on a `v*` tag; a local run rebuilds `target\release\`.

The hooks in `git-hooks/` refuse tool attribution in commit messages, and a tool as a commit's
author or committer. Add new wording to `git-hooks/attribution-patterns.txt` with a test message in
`git-hooks/test-messages/`, and a new tool's name or address to `git-hooks/identity-patterns.txt`.
A Claude Code session started in this repository sets the hooks itself (`.claude/settings.json`,
which also turns off the tool's own attribution lines). Otherwise run
`powershell -ExecutionPolicy Bypass -File .\tools\install-git-hooks.ps1` once per clone. It sets
`core.hooksPath` to `tools/git-hooks` in the shared configuration for all worktrees. Git then uses
these hooks in place of the original `.git/hooks/pre-push`. A worktree whose checkout lacks
`tools/git-hooks` runs no hooks. Run `git config --unset core.hooksPath` to undo the setting.
`git commit --no-verify` skips the commit-msg hook. Before a push, the pre-push hook checks the
commits that are absent from all remotes: every one for a tool as author or committer, and the
maintainer's own for tool attribution in the message.
