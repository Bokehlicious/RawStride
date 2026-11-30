$ErrorActionPreference = 'Stop'

function Copy-GitOutput {
    param(
        [string]$Arguments,
        [System.IO.Stream]$Destination
    )

    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $gitPath
    $startInfo.Arguments = $Arguments
    $startInfo.WorkingDirectory = $repositoryRoot
    $startInfo.UseShellExecute = $false
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true

    $process = [System.Diagnostics.Process]::Start($startInfo)
    try {
        # Drain stderr concurrently so it cannot block the stdout stream.
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.StandardOutput.BaseStream.CopyTo($Destination)
        $process.WaitForExit()
        $null = $stderr.GetAwaiter().GetResult()
        if ($process.ExitCode -ne 0) {
            throw 'Git could not read the tested state.'
        }
    }
    finally {
        $process.Dispose()
    }
}

function ConvertTo-LowerHex {
    param([byte[]]$Bytes)

    [BitConverter]::ToString($Bytes).Replace('-', '').ToLowerInvariant()
}

try {
    $repositoryRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
    $gitPath = (Get-Command git -CommandType Application | Select-Object -First 1).Source
    $pathspec = '-- . ":(exclude)docs" ":(exclude)*.md"'
    $utf8 = New-Object System.Text.UTF8Encoding($false, $true)
    $gitBuffer = New-Object System.IO.MemoryStream
    $stateHash = [System.Security.Cryptography.SHA256]::Create()
    $fileHash = [System.Security.Cryptography.SHA256]::Create()
    $stateStream = New-Object System.Security.Cryptography.CryptoStream(
        [System.IO.Stream]::Null, $stateHash, [System.Security.Cryptography.CryptoStreamMode]::Write)
    try {
        Copy-GitOutput 'rev-parse HEAD' $gitBuffer
        $head = $utf8.GetString($gitBuffer.ToArray()).TrimEnd("`r", "`n")
        if ($head -cnotmatch '\A[0-9a-f]{40}\z') {
            throw 'Git did not return a full commit hash.'
        }

        Copy-GitOutput "diff HEAD --binary $pathspec" $stateStream
        $gitBuffer.SetLength(0)
        Copy-GitOutput "-c core.quotePath=false ls-files --others --exclude-standard -z $pathspec" $gitBuffer
        $paths = $utf8.GetString($gitBuffer.ToArray()).Split([char]0, [StringSplitOptions]::RemoveEmptyEntries)
        [Array]::Sort($paths, [StringComparer]::Ordinal)

        foreach ($path in $paths) {
            $fullPath = Join-Path $repositoryRoot $path
            $attributes = [System.IO.File]::GetAttributes($fullPath)
            if ($attributes -band ([System.IO.FileAttributes]::Directory -bor [System.IO.FileAttributes]::ReparsePoint)) {
                continue
            }

            $fileStream = [System.IO.File]::OpenRead($fullPath)
            try {
                $fileHex = ConvertTo-LowerHex ($fileHash.ComputeHash($fileStream))
            }
            finally {
                $fileStream.Dispose()
            }
            $entry = $utf8.GetBytes("$path`n$fileHex`n")
            $stateStream.Write($entry, 0, $entry.Length)
        }

        $stateStream.FlushFinalBlock()
        $files = ConvertTo-LowerHex $stateHash.Hash
    }
    finally {
        $stateStream.Dispose()
        $fileHash.Dispose()
        $stateHash.Dispose()
        $gitBuffer.Dispose()
    }

    Write-Output "Tested state: HEAD $head"
    Write-Output "Tested state: files $files"
}
catch {
    Write-Output 'Tested state: unknown'
}
exit 0
