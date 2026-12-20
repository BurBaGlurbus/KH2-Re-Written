# Build the launcher and give the Windows executable its product filename.
# Only the launcher is built; probes are opt-in. Cargo cannot name a binary
# with a space, so the `KH2RW` artifact is renamed to `KH2RW Launcher.exe`. The
# game and the model/image viewers run inside the launcher executable (it
# restarts itself with a program name). Other executables that earlier Cargo
# builds left in the output folder are removed; `cargo build`/`cargo run`
# writes them again from its cache when asked for them.
#
# In a console window the build shows a progress bar for each crate being
# compiled and one for the whole build (Cargo-Progress.ps1). -NoProgress, or
# output that is redirected, gives Cargo's own plain output instead.
param([switch]$Debug, [switch]$Timings, [switch]$NoProgress)

$ErrorActionPreference = 'Stop'
$env:PATH = (Join-Path $env:USERPROFILE '.cargo/bin') + [IO.Path]::PathSeparator + $env:PATH
$launcherProfile = if ($Debug) { 'dev' } else { 'release' }
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    # The commit the crash log names (crash_report); "+changes" when the
    # checkout has edits not committed. Without Git the log says so.
    $commit = $null
    try {
        $ErrorActionPreference = 'Continue'
        $commit = git rev-parse --short=12 HEAD 2>$null
        if ($LASTEXITCODE -eq 0 -and $commit) {
            git diff --quiet HEAD 2>$null
            if ($LASTEXITCODE -ne 0) { $commit = "$commit+changes" }
        } else {
            $commit = $null
        }
    } catch {
        $commit = $null
    } finally {
        $ErrorActionPreference = 'Stop'
    }
    if ($commit) { $env:KH2RW_COMMIT = $commit } else { Remove-Item Env:KH2RW_COMMIT -ErrorAction SilentlyContinue }
    $launcherTargets = @('--bin', 'KH2RW')
    if ($Timings) {
        $launcherTargets += '--timings'
    }
    $cargoArguments = @('build', '-p', 'main') + $launcherTargets +
        @('--profile', $launcherProfile, '--locked', '--message-format=json-render-diagnostics')
    $progress = $null
    if (-not $NoProgress) {
        . (Join-Path $PSScriptRoot 'Cargo-Progress.ps1')
        # Times of the last build, for the bars; .local is not in Git.
        $historyPath = Join-Path (Get-Location).ProviderPath ".local\build-progress\launcher-$launcherProfile.json"
        $progress = Invoke-CargoWithProgress -Arguments $cargoArguments -HistoryPath $historyPath
    }
    if ($progress) {
        $launcherBuildOutput = $progress.Lines
        $cargoExitCode = $progress.ExitCode
    } else {
        $launcherBuildOutput = & cargo @cargoArguments
        $cargoExitCode = $LASTEXITCODE
    }
    if ($cargoExitCode -ne 0) { throw 'Launcher build failed.' }
    $launcherArtifact = $launcherBuildOutput | ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'KH2RW' -and $_.executable } |
        Select-Object -Last 1
    if (-not $launcherArtifact) { throw 'Cargo did not report a launcher executable.' }
    $outputDirectory = Split-Path $launcherArtifact.executable -Parent
    $launcherOutputPath = Join-Path $outputDirectory 'KH2RW Launcher.exe'
    Move-Item -LiteralPath $launcherArtifact.executable -Destination $launcherOutputPath -Force
    Get-ChildItem -LiteralPath $outputDirectory -Filter '*.exe' -File |
        Where-Object { $_.Name -ne 'KH2RW Launcher.exe' } |
        ForEach-Object {
            try {
                foreach ($companion in '.pdb', '.d') {
                    $path = Join-Path $outputDirectory ($_.BaseName + $companion)
                    if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
                }
                Remove-Item -LiteralPath $_.FullName -Force
            } catch {
                Write-Warning "Could not remove $($_.TargetObject): $($_.Exception.Message)"
            }
        }
    Write-Output $launcherOutputPath
} finally {
    Pop-Location
}
