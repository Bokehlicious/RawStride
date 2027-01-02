param(
    [switch]$Ignored
)

$ErrorActionPreference = 'Continue'
$repositoryRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$outputPath = Join-Path $repositoryRoot 'test-output.txt'
$utf8WithoutBom = New-Object System.Text.UTF8Encoding($false)
$originalLocation = Get-Location
$originalVcpkgInstalledDir = $env:VCPKG_INSTALLED_DIR
$originalRustdocFlags = $env:RUSTDOCFLAGS
[System.IO.File]::WriteAllText($outputPath, '', $utf8WithoutBom)
$script:results = @()
$script:hasFailures = $false

function Write-ReportLine {
    param([string]$Message)

    Write-Output $Message
    [System.IO.File]::AppendAllText($script:outputPath, $Message + [Environment]::NewLine, $script:utf8WithoutBom)
}

function Get-TestedState {
    param([string]$ScriptPath)

    # Anything but the two expected lines (no output, a missing or blocked script and PowerShell's
    # own message with its path) is unknown, so it is never written or compared as a state.
    try {
        $lines = @(& powershell -NoProfile -File $ScriptPath 2>$null)
    }
    catch {
        $lines = @()
    }
    if (($lines.Count -eq 2) -and
        ($lines[0] -cmatch '\ATested state: HEAD [0-9a-f]{40}\z') -and
        ($lines[1] -cmatch '\ATested state: files [0-9a-f]{64}\z')) {
        $lines
    }
    else {
        'Tested state: unknown'
    }
}

function Compare-TestedState {
    param([string[]]$Start, [string[]]$End)

    if (($Start -contains 'Tested state: unknown') -or ($End -contains 'Tested state: unknown')) {
        'Tested state: unknown (not compared)'
    }
    elseif (($Start -join "`n") -ceq ($End -join "`n")) {
        'Tested state: unchanged during the run'
    }
    else {
        'Tested state: CHANGED during the run'
    }
}

function Invoke-CheckStep {
    param(
        [string]$Name,
        [string[]]$Arguments
    )

    Write-ReportLine ''
    Write-ReportLine "=== $Name ==="
    Write-ReportLine "> cargo $($Arguments -join ' ')"

    try {
        $commandOutput = & cargo @Arguments 2>&1
        $exitCode = $LASTEXITCODE
        foreach ($line in $commandOutput) {
            Write-ReportLine ([string]$line)
        }
    }
    catch {
        $exitCode = 1
        Write-ReportLine $_.Exception.Message
    }

    $status = if ($exitCode -eq 0) { 'OK' } else { 'FAILED' }
    Write-ReportLine "Exit code: $exitCode"
    $script:results += [pscustomobject]@{
        Name = $Name
        Status = $status
    }
    if ($exitCode -ne 0) {
        $script:hasFailures = $true
    }
}

try {
    Set-Location $repositoryRoot

    if ([string]::IsNullOrWhiteSpace($env:VCPKG_INSTALLED_DIR)) {
        # The repository's own folder (made by `vcpkg install` in the repository root) first, then
        # the main checkout's next to this worktree (docs/building.md).
        $ownVcpkgDir = Join-Path $repositoryRoot 'vcpkg_installed'
        $fallbackVcpkgDir = Join-Path (Split-Path $repositoryRoot -Parent) 'PhotoWorkflow\vcpkg_installed'
        if (Test-Path -LiteralPath $ownVcpkgDir -PathType Container) {
            $env:VCPKG_INSTALLED_DIR = (Resolve-Path -LiteralPath $ownVcpkgDir).Path
        }
        elseif (Test-Path -LiteralPath $fallbackVcpkgDir -PathType Container) {
            $env:VCPKG_INSTALLED_DIR = (Resolve-Path -LiteralPath $fallbackVcpkgDir).Path
        }
        else {
            throw "VCPKG_INSTALLED_DIR is not set and neither $ownVcpkgDir nor $fallbackVcpkgDir exists. Run 'vcpkg install' in the repository root (docs/building.md)."
        }
    }

    if (-not (Test-Path -LiteralPath $env:VCPKG_INSTALLED_DIR -PathType Container)) {
        throw "VCPKG_INSTALLED_DIR does not point to an existing folder: $env:VCPKG_INSTALLED_DIR"
    }

    Write-ReportLine "Using VCPKG_INSTALLED_DIR: $env:VCPKG_INSTALLED_DIR"
    $mode = if ($Ignored) { 'ignored' } else { 'ordinary' }
    $testData = if ([string]::IsNullOrWhiteSpace($env:PW_TESTDATA)) { 'not set' } else { 'set' }
    Write-ReportLine "Mode: $mode"
    Write-ReportLine "PW_TESTDATA: $testData"
    Write-ReportLine 'Tested state at start:'
    $startState = Get-TestedState (Join-Path $PSScriptRoot 'test-state.ps1')
    foreach ($line in $startState) {
        Write-ReportLine $line
    }

    Invoke-CheckStep -Name 'cargo fmt --all --check' -Arguments @('fmt', '--all', '--check')

    # Personal data (AGENTS.md §2): tracked files and untracked files that are not ignored must hold
    # no path into a user's folder and no real e-mail address, so that they do not come back after
    # the repository is public. Only the shape is searched for, never a particular name: a drive,
    # `Users` and a name that starts with a letter, digit, `.`, `_` or `-` (a placeholder such as
    # `%USERPROFILE%` or `C:\Users\<name>` passes), the same in Git Bash form, and an e-mail address
    # at a domain not in the list below.
    Write-ReportLine ''
    Write-ReportLine '=== personal data ==='
    # Test and placeholder domains; an address is allowed when it ends in `@` + one of these exactly.
    $allowedEmailDomains = @(
        'example.com',
        'example.org',
        'example.net',
        'b.se', # test data in rawstride-metadata
        'users.noreply.github.com'
    )
    $emailPattern = '[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}'
    $personalDataPatterns = @(
        [pscustomobject]@{ Pattern = '[a-z]:[\\/]+users[\\/]+[a-z0-9._-]'; IsEmail = $false },
        [pscustomobject]@{ Pattern = '/[a-z]/users/[a-z0-9._-]'; IsEmail = $false },
        [pscustomobject]@{ Pattern = $emailPattern; IsEmail = $true }
    )
    $emailRegex = New-Object System.Text.RegularExpressions.Regex($emailPattern, [System.Text.RegularExpressions.RegexOptions]::IgnoreCase)
    $personalDataExitCode = 0
    foreach ($personalDataPattern in $personalDataPatterns) {
        # -z separates path, line number and text with NUL, so each hit splits cleanly.
        $grepArguments = @('grep', '--untracked', '-n', '-I', '-i', '-z', '-E', $personalDataPattern.Pattern)
        if ($personalDataPattern.IsEmail) {
            # THIRD-PARTY-NOTICES.txt holds other people's copyright notices verbatim, with their
            # e-mail addresses (owner, 2026-11-20, T227); it is skipped for e-mail addresses only.
            # The path patterns above still search it.
            $grepArguments += @('--', '.', ':(exclude)THIRD-PARTY-NOTICES.txt')
        }
        Write-ReportLine "> git $($grepArguments -join ' ')"
        $grepOutput = & git @grepArguments 2>&1
        $grepExitCode = $LASTEXITCODE
        if ($grepExitCode -gt 1) {
            foreach ($line in $grepOutput) {
                Write-ReportLine ([string]$line)
            }
            Write-ReportLine "git grep failed with exit code $grepExitCode."
            $personalDataExitCode = $grepExitCode
            continue
        }
        if ($grepExitCode -eq 1) {
            continue
        }
        foreach ($line in $grepOutput) {
            $parts = ([string]$line).Split([char]0, 3)
            if ($parts.Count -lt 3) {
                Write-ReportLine ([string]$line)
                $personalDataExitCode = 1
                continue
            }
            $text = $parts[2]
            if ($personalDataPattern.IsEmail) {
                $hasOtherAddress = $false
                foreach ($match in $emailRegex.Matches($text)) {
                    $domain = $match.Value.Substring($match.Value.LastIndexOf('@') + 1)
                    if (-not ($allowedEmailDomains -contains $domain.ToLowerInvariant())) {
                        $hasOtherAddress = $true
                    }
                }
                if (-not $hasOtherAddress) {
                    continue
                }
            }
            if ($text.Length -gt 200) {
                $text = $text.Substring(0, 200) + '...'
            }
            Write-ReportLine "$($parts[0]):$($parts[1]):$text"
            $personalDataExitCode = 1
        }
    }
    Write-ReportLine "Exit code: $personalDataExitCode"
    $personalDataStatus = if ($personalDataExitCode -eq 0) { 'OK' } else { 'FAILED' }
    $script:results += [pscustomobject]@{
        Name = 'personal data'
        Status = $personalDataStatus
    }
    if ($personalDataExitCode -ne 0) {
        $script:hasFailures = $true
    }

    Write-ReportLine ''
    Write-ReportLine '=== commit message hooks ==='
    $hookExitCode = 0
    try {
        $gitCommand = Get-Command git -CommandType Application -ErrorAction Stop | Select-Object -First 1
        $gitDir = Split-Path $gitCommand.Source -Parent
        $gitShell = $null
        while ($gitDir) {
            $candidate = Join-Path $gitDir 'bin\sh.exe'
            if (Test-Path -LiteralPath $candidate -PathType Leaf) {
                $gitShell = $candidate
                break
            }
            $gitDir = Split-Path $gitDir -Parent
        }
        if (-not $gitShell) {
            throw 'Cannot find Git for Windows bin\sh.exe above git.exe.'
        }

        $messagesDir = 'tools/git-hooks/test-messages'
        $hasOkMessage = $false
        $hasRefusedMessage = $false
        # The hook also reads who the commit will have. The messages are tested with an identity of
        # their own: a build machine may have none, and a cloud session has a tool's.
        $identityNames = 'GIT_AUTHOR_NAME', 'GIT_AUTHOR_EMAIL', 'GIT_COMMITTER_NAME', 'GIT_COMMITTER_EMAIL'
        $previousIdentity = @{}
        foreach ($name in $identityNames) {
            $previousIdentity[$name] = [Environment]::GetEnvironmentVariable($name)
            $value = if ($name -like '*_NAME') { 'Test Owner' } else { 'owner@example.com' }
            [Environment]::SetEnvironmentVariable($name, $value)
        }

        foreach ($message in Get-ChildItem -LiteralPath $messagesDir -File -Force -ErrorAction Stop) {
            if ($message.Name -clike 'ok-*.txt') {
                $hasOkMessage = $true
                $expectedPass = $true
            }
            elseif ($message.Name -clike 'refused-*.txt') {
                $hasRefusedMessage = $true
                $expectedPass = $false
            }
            else {
                Write-ReportLine "Unexpected commit message test file: $($message.Name)"
                $hookExitCode = 1
                continue
            }

            $messagePath = "$messagesDir/$($message.Name)"
            Write-ReportLine "> sh tools/git-hooks/commit-msg $messagePath"
            $hookOutput = & $gitShell 'tools/git-hooks/commit-msg' $messagePath 2>&1
            $messageExitCode = $LASTEXITCODE
            foreach ($line in $hookOutput) {
                Write-ReportLine ([string]$line)
            }
            Write-ReportLine "Exit code: $messageExitCode"
            if (($messageExitCode -eq 0) -ne $expectedPass) {
                Write-ReportLine "Unexpected commit message hook result: $($message.Name)"
                $hookExitCode = 1
            }
        }
        if (-not ($hasOkMessage -and $hasRefusedMessage)) {
            Write-ReportLine "$messagesDir must contain both ok-*.txt and refused-*.txt files."
            $hookExitCode = 1
        }

        # A message that passes is refused when a tool is the author or the committer.
        foreach ($role in 'AUTHOR', 'COMMITTER') {
            [Environment]::SetEnvironmentVariable("GIT_${role}_NAME", 'Claude')
            Write-ReportLine "> sh tools/git-hooks/commit-msg (a tool as $role)"
            $hookOutput = & $gitShell 'tools/git-hooks/commit-msg' "$messagesDir/ok-comments.txt" 2>&1
            $messageExitCode = $LASTEXITCODE
            foreach ($line in $hookOutput) {
                Write-ReportLine ([string]$line)
            }
            Write-ReportLine "Exit code: $messageExitCode"
            if ($messageExitCode -eq 0) {
                Write-ReportLine "Unexpected commit message hook result: a tool as $role"
                $hookExitCode = 1
            }
            [Environment]::SetEnvironmentVariable("GIT_${role}_NAME", 'Test Owner')
        }
    }
    catch {
        Write-ReportLine $_.Exception.Message
        $hookExitCode = 1
    }
    finally {
        foreach ($name in $previousIdentity.Keys) {
            [Environment]::SetEnvironmentVariable($name, $previousIdentity[$name])
        }
    }
    Write-ReportLine "Exit code: $hookExitCode"
    $script:results += [pscustomobject]@{
        Name = 'commit message hooks'
        Status = if ($hookExitCode -eq 0) { 'OK' } else { 'FAILED' }
    }
    if ($hookExitCode -ne 0) {
        $script:hasFailures = $true
    }

    # Checks Cargo.lock against the RustSec advisory database (fetched over the network). A known
    # vulnerability fails the step; warnings such as unmaintained crates do not. Skipped, without
    # failing the check, when cargo-audit is not installed.
    & cargo audit --version *> $null
    if ($LASTEXITCODE -eq 0) {
        Invoke-CheckStep -Name 'cargo audit' -Arguments @('audit')
    }
    else {
        Write-ReportLine ''
        Write-ReportLine '=== cargo audit ==='
        Write-ReportLine 'cargo-audit is not installed (cargo install cargo-audit --locked); step skipped.'
        $script:results += [pscustomobject]@{
            Name = 'cargo audit'
            Status = 'SKIPPED'
        }
    }

    # --no-fail-fast: run every test binary even after a failure, so the report covers all crates.
    $testArguments = @('test', '--workspace', '--no-fail-fast')
    if ($Ignored) {
        # Skip time measurements run by hand with --release and Recycle Bin tests run by hand
        # in the review (ADR 0018 B-Q15), and the two that go through a folder's own sidecars, run
        # by hand because they can take long (ADR 0032 Q-E29).
        $skippedIgnoredTests = @(
            'timing_of_white_balance'
            'timing_of_exposure'
            'timing_of_a_stop'
            'timing_of_a_fine_view'
            'timing_of_channel_view'
            'timing_of_sharpening'
            'timing_of_a_61_mpix_half_size_render_reduced_to_fit'
            'timing_of_map_clusters_500000'
            'timing_of_map_background_scene'
            'timing_of_the_map_view_with_10000_hits'
            'timing_of_the_map_view_with_500000_positions'
            'timing_of_contact_sheet_navigation_500000'
            'timing_of_a_gpx_file_near_the_size_limit'
            'timing_of_a_changed_gap_for_10000_and_500000_images'
            'a_read_in_a_large_folder'
            'the_filter_read_of_a_real_folder'
            'catalog_size_and_search_time_with_250000_images'
            'catalog_schema_3_migration_with_250000_images'
            'catalog_tab_with_250000_hits'
            'catalog_tab_with_500000_hits'
            'follow_merge_into_a_tab_of_500000'
            'smart_collection_numbers_on_500000'
            'timing_of_apply_to_marked_in_folder_and_catalog_tabs'
            'hit_list_with_500000_images'
            'smart_counts_with_500000_images'
            'delete_group_puts_the_three_files_in_the_recycle_bin'
            'folder_trial_a_hidden_readonly_and_empty'
            'folder_trial_b_held_file'
            'folder_trial_c_watched_folder'
            'folder_trial_d_working_folder'
            'folder_trial_e_junction'
            'folder_trial_f_long_path'
            'folder_trial_f_long_path_with_warning'
            'a_held_file_stops_the_windows_call_and_left_holds_what_still_exists'
            'delete_folder_sends_one_folder_whole_to_the_recycle_bin'
            'delete_to_recycle_bin_sends_the_image_and_its_dop_and_releases_the_image'
            'deleting_a_catalog_hit_recycles_its_raw_and_jpeg'
            'deleting_rejected_catalog_images_recycles_the_raw_and_jpeg'
            'timing_of_a_delete_of_10000_images_in_1000_folders'
            'timing_of_a_delete_of_20000_images_in_2000_folders'
            'timing_of_a_delete_of_100_images_in_the_recycle_bin'
            'count_of_the_sidecars_in_a_folder'
            'both_writers_on_the_sidecars_in_a_folder'
        )
        $testArguments += @('--profile', 'opt-checked', '--', '--ignored')
        foreach ($name in $skippedIgnoredTests) {
            $testArguments += @('--skip', $name)
        }
    }
    Invoke-CheckStep -Name 'cargo test --workspace' -Arguments $testArguments
    Invoke-CheckStep -Name 'cargo clippy --workspace --all-targets' -Arguments @('clippy', '--workspace', '--all-targets')

    # Keep rustdoc warnings from returning after issue #6. Scope the flags to this step
    # so doctests and the caller keep their original flags.
    $env:RUSTDOCFLAGS = '-D warnings'
    Invoke-CheckStep -Name 'cargo doc --workspace --no-deps' -Arguments @('doc', '--workspace', '--no-deps')
    $env:RUSTDOCFLAGS = $originalRustdocFlags

    Write-ReportLine ''
    Write-ReportLine 'Tested state at end:'
    $endState = Get-TestedState (Join-Path $PSScriptRoot 'test-state.ps1')
    foreach ($line in $endState) {
        Write-ReportLine $line
    }
    Write-ReportLine (Compare-TestedState -Start $startState -End $endState)

    Write-ReportLine ''
    Write-ReportLine 'Summary:'
    foreach ($result in $script:results) {
        Write-ReportLine "$($result.Name): $($result.Status)"
    }
}
catch {
    Write-ReportLine "ERROR: $($_.Exception.Message)"
    exit 1
}
finally {
    Set-Location $originalLocation
    $env:VCPKG_INSTALLED_DIR = $originalVcpkgInstalledDir
    $env:RUSTDOCFLAGS = $originalRustdocFlags
}

if ($script:hasFailures) {
    exit 1
}
exit 0
