# Build the Creator Kit's two programs (docs/creator-kit.md) and give its
# window the product filename: `Mythril Workshop.exe` (a working title; Cargo
# cannot name a binary with a space, so the `KH2RWCreatorKit` artifact is
# renamed) and the command `kh2create.exe`. The window's earlier name,
# `KH2RW Creator Kit.exe`, is the same program from before; an old copy in
# the output folder is taken away so only one is there. They land in the folder `build.bat` puts the
# launcher in, so "Try it in the game" finds the game beside them. They are
# built without the Skate 3 feature: the Creator Kit has no use for it.
param([switch]$Debug)

$ErrorActionPreference = 'Stop'
$env:PATH = (Join-Path $env:USERPROFILE '.cargo/bin') + [IO.Path]::PathSeparator + $env:PATH
$creatorProfile = if ($Debug) { 'dev' } else { 'release' }
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $windowBuildOutput = & cargo build -p main --bin KH2RWCreatorKit --profile $creatorProfile --locked --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { throw 'Creator Kit build failed.' }
    $windowArtifact = $windowBuildOutput | ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'KH2RWCreatorKit' -and $_.executable } |
        Select-Object -Last 1
    if (-not $windowArtifact) { throw 'Cargo did not report a Creator Kit executable.' }
    $outputDirectory = Split-Path $windowArtifact.executable -Parent
    $windowOutputPath = Join-Path $outputDirectory 'Mythril Workshop.exe'
    Move-Item -LiteralPath $windowArtifact.executable -Destination $windowOutputPath -Force
    $earlierName = Join-Path $outputDirectory 'KH2RW Creator Kit.exe'
    if (Test-Path -LiteralPath $earlierName) { Remove-Item -LiteralPath $earlierName -Force }
    foreach ($companion in '.pdb', '.d') {
        $path = Join-Path $outputDirectory ('KH2RWCreatorKit' + $companion)
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
    }
    & cargo build -p creator --bin kh2create --profile $creatorProfile --locked
    if ($LASTEXITCODE -ne 0) { throw 'Creator Kit command build failed.' }
    Write-Output $windowOutputPath
    Write-Output (Join-Path $outputDirectory 'kh2create.exe')
} finally {
    Pop-Location
}
