# Runs raw-engine-bench (ADR 0033 Y0): rawler against LibRaw on the given files.
# Prerequisite (once, in the repo root): vcpkg install --triplet x64-windows-static-md
# Example, from the repository root:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\raw-engine-bench\run.ps1 `
#     -Files D:\PhotoWorkflowData\RAW\TN005701.ARW,D:\PhotoWorkflowData\RAW\_DSF4243.RAF -Reps 3
# -Save also writes each file's full images and a 1024 x 1024 crop as TIFF (about 3 bytes per
# pixel per image: some 150 MB for a 50 Mpix file).
param(
    [Parameter(Mandatory = $true)][string[]]$Files,
    [int]$Reps = 3,
    [int]$TimeoutSecs = 120,
    [switch]$Save
)
$ErrorActionPreference = 'Stop'
# With -File, PowerShell passes "a,b,c" as one string: split it into the files.
$Files = @($Files | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
$out = "D:\PhotoWorkflowData\analysis\raw-engine-$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Force $out | Out-Null
Set-Location (Join-Path $PSScriptRoot '..\..')
cargo build -p raw-engine-bench --profile profiling
if ($LASTEXITCODE -ne 0) { throw 'build failed' }
$exe = '.\target\profiling\raw-engine-bench.exe'
& $exe measure @Files --reps $Reps --timeout-secs $TimeoutSecs --out $out | Tee-Object "$out\measure.txt"
if ($LASTEXITCODE -ne 0) { throw 'measure failed' }
& $exe compare @Files --timeout-secs $TimeoutSecs --out $out | Tee-Object "$out\compare.txt"
if ($LASTEXITCODE -ne 0) { throw 'compare failed' }
if ($Save) {
    foreach ($f in $Files) {
        & $exe save $f --out "$out\images" | Tee-Object -Append "$out\save.txt"
        if ($LASTEXITCODE -ne 0) { Write-Warning "save failed for $f" }
    }
}
Write-Host "`nResults in $out" -ForegroundColor Green
