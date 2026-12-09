$repositoryRoot = Join-Path $PSScriptRoot '..'
$previous = & git -C $repositoryRoot config --local --get core.hooksPath
if ($LASTEXITCODE -eq 1) {
    $previous = '(unset)'
}
elseif ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

& git -C $repositoryRoot config --local core.hooksPath tools/git-hooks
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

Write-Output 'Set core.hooksPath to tools/git-hooks in the shared repository config.'
Write-Output "Previous value: $previous"
Write-Output 'To undo, run git config --unset core.hooksPath in this repository.'
