# Makes the two files a GitHub release needs for the launcher's updater
# (docs/release/publishing.md), in dist/ (not in Git):
#   KH2RW.Launcher.exe          the launcher
#   KH2RW.Launcher.exe.sha256   its hash, which the updater checks
# With -Version it first sets that version in Cargo.toml and Cargo.lock.
# Nothing is committed or uploaded: the last lines are the commands for that.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/Prepare-Release.ps1 -Version 1.2.0
#
# -SkipBuild takes the launcher already in target/release.
param([string]$Version, [switch]$SkipBuild)

$ErrorActionPreference = 'Stop'
$env:PATH = (Join-Path $env:USERPROFILE '.cargo/bin') + [IO.Path]::PathSeparator + $env:PATH
$utf8 = New-Object Text.UTF8Encoding $false
$asset = 'KH2RW.Launcher.exe'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $root = (Get-Location).ProviderPath
    $cargoToml = Join-Path $root 'Cargo.toml'
    $pattern = '(?m)^version = "(\d+\.\d+\.\d+)"'
    $text = [IO.File]::ReadAllText($cargoToml)
    $current = [regex]::Match($text, $pattern).Groups[1].Value
    if (-not $current) { throw 'Cargo.toml has no workspace version.' }
    if ($Version -and $Version -ne $current) {
        if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Write the version as three numbers, such as 1.2.0.' }
        if ([version]$Version -lt [version]$current) { throw "Version $Version is older than Cargo.toml's $current." }
        if ($SkipBuild) { throw 'A new version needs a build: leave -SkipBuild out.' }
        $text = ([regex]$pattern).Replace($text, "version = `"$Version`"", 1)
        [IO.File]::WriteAllText($cargoToml, $text, $utf8)
        # The lock file names the workspace's own version too.
        & cargo update --workspace --quiet
        if ($LASTEXITCODE -ne 0) { throw 'Cargo.lock could not be updated.' }
        $current = $Version
    }

    if (-not $SkipBuild) {
        & (Join-Path $PSScriptRoot 'Build-Launcher.ps1') | Out-Host
    }
    $built = Join-Path $root 'target/release/KH2RW Launcher.exe'
    if (-not (Test-Path -LiteralPath $built)) { throw "No launcher at $built." }
    # One built with Steam is for private tests, and does not start without the
    # library the updater would not bring.
    if (Test-Path -LiteralPath (Join-Path $root 'target/release/steam_api64.dll')) {
        throw 'This launcher was built with -Steam, which is not for a release. Build it again without.'
    }
    # A launcher of another version would be offered again after every update.
    $says = (& $built --version | Out-String).Trim()
    if ($says -ne "KH2RW $current") { throw "The launcher says '$says', not 'KH2RW $current'. Build it again." }

    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force $dist | Out-Null
    $exe = Join-Path $dist $asset
    Copy-Item -LiteralPath $built -Destination $exe -Force
    $hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$exe.sha256", "$hash  $asset`n", $utf8)

    # v1.2.0 is tagged v1.2, as v1.1 was.
    $tag = 'v' + ($current -replace '\.0$', '')
    Write-Output "Version $current, SHA-256 $hash"
    Write-Output "  $exe"
    Write-Output "  $exe.sha256"
    Write-Output ''
    Write-Output 'Commit and push the version first, then publish (or upload both files on the Releases page):'
    Write-Output "  gh release create $tag `"dist/$asset`" `"dist/$asset.sha256`" --title $($tag.Substring(1)) --generate-notes"
} finally {
    Pop-Location
}
