# Builds a code mod and packs it for players.
#
#   .\pack.ps1 examples\stamina                 -> examples\stamina\out\stamina.kh2mod
#   .\pack.ps1 mods\my-mod -Install <mods dir>  -> also copies it there as a folder mod
#
# The .kh2mod holds mod.json, mod.wasm, logo.png (when there is one) and the
# assets\ (the mod's own pictures, sounds and other new files), files\ and
# create\ folders (when there are any). Terms for every code mod:
# docs\modding\MOD-TERMS.md (open source, always free).
param(
    [Parameter(Mandatory = $true)][string]$Mod,
    [string]$Install
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$dir = Resolve-Path (Join-Path $here $Mod)
$manifest = Join-Path $dir 'Cargo.toml'
$line = Select-String -Path $manifest -Pattern '^name\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $line) { throw "No package name in $manifest" }
$crate = $line.Matches[0].Groups[1].Value
$wasmName = ($crate -replace '-', '_') + '.wasm'

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Push-Location $here
try {
    # cargo writes its progress to stderr, which is not an error here.
    $ErrorActionPreference = 'Continue'
    cargo build --release -p $crate 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    $ErrorActionPreference = 'Stop'
} finally { Pop-Location }

$wasm = Join-Path $here "target\wasm32-unknown-unknown\release\$wasmName"
$out = Join-Path $dir "out\$crate"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $dir 'mod.json') $out
Copy-Item $wasm (Join-Path $out 'mod.wasm')
foreach ($extra in 'logo.png', 'files', 'assets', 'create') {
    $p = Join-Path $dir $extra
    if (Test-Path $p) { Copy-Item -Recurse $p $out }
}

# The .kh2mod: a ZIP with forward-slash names (what the game reads).
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$package = Join-Path $dir "out\$crate.kh2mod"
if (Test-Path $package) { Remove-Item -Force $package }
$zip = [System.IO.Compression.ZipFile]::Open($package, 'Create')
try {
    $root = (Resolve-Path $out).Path.TrimEnd('\') + '\'
    Get-ChildItem -Recurse -File $out | ForEach-Object {
        $name = $_.FullName.Substring($root.Length) -replace '\\', '/'
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $_.FullName, $name, 'Optimal') | Out-Null
    }
} finally { $zip.Dispose() }
Write-Host "Packed $package"

if ($Install) {
    $target = Join-Path $Install $crate
    if (Test-Path $target) { Remove-Item -Recurse -Force $target }
    Copy-Item -Recurse $out $target
    Write-Host "Installed as a folder mod: $target"
}
