# Builds the C example and packs it for players, laid out as pack.ps1 lays
# out a Rust mod (pack.ps1 itself builds with cargo, so it cannot build this).
#
#   .\build.ps1                      -> out\c-hello\  and  out\c-hello.kh2mod
#   .\build.ps1 -Install <mods dir>  -> also copies it there as a folder mod
#   .\build.ps1 -Clang <path>        -> a clang that is not on PATH
#
# Needs clang with the WebAssembly target and its linker wasm-ld beside it
# (LLVM's own releases have both). No C library and no WASI are used.
#
# The .kh2mod holds mod.json, mod.wasm, logo.png (when there is one) and the
# assets\, files\ and create\ folders (when there are any). Terms for every
# code mod: docs\modding\MOD-TERMS.md (open source, always free).
param(
    [string]$Install,
    [string]$Clang = 'clang'
)
$ErrorActionPreference = 'Stop'
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$name = Split-Path -Leaf $dir
$header = Join-Path $dir '..\..\c'
$repo = Join-Path $dir '..\..\..'

if (-not (Get-Command $Clang -ErrorAction SilentlyContinue)) {
    throw "No clang found ('$Clang'). Install LLVM (clang and wasm-ld), or pass -Clang <path to clang.exe>."
}

$out = Join-Path $dir "out\$name"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
$wasm = Join-Path $out 'mod.wasm'

# --target=wasm32-unknown-unknown  WebAssembly with no system under it (no WASI)
# -nostdlib                        no C library and no start files: there are none
# -Wl,--no-entry                   a mod has no main; the game calls its exports
# KH2_EXPORT in the source is what exports kh2_tick and the others, and the
# linker exports the memory as "memory" by itself. Never pass
# --allow-undefined: a function the linker cannot find would become an
# import from "env", and the game refuses a module that imports anything
# but "kh2".
$flags = @(
    '--target=wasm32-unknown-unknown', '-O2', '-nostdlib',
    '-Wall', '-Wextra',
    '-I', $header,
    '-Wl,--no-entry',
    '-o', $wasm,
    (Join-Path $dir 'hello.c')
)
# clang writes its warnings to stderr, which is not an error here.
$ErrorActionPreference = 'Continue'
& $Clang @flags 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE -ne 0) { throw 'clang failed' }
$ErrorActionPreference = 'Stop'

# The module against the header: its imports are host functions with the
# header's types, and its exports are the ones the game calls. (Skipped
# when there is no Python or the kit is used outside the repository.)
$check = Join-Path $repo 'tools\modding_c_header.py'
if ((Test-Path $check) -and (Get-Command python -ErrorAction SilentlyContinue)) {
    python $check --wasm $wasm
    if ($LASTEXITCODE -ne 0) { throw 'The built module is not one the game would run.' }
}

Copy-Item (Join-Path $dir 'mod.json') $out
foreach ($extra in 'logo.png', 'files', 'assets', 'create') {
    $p = Join-Path $dir $extra
    if (Test-Path $p) { Copy-Item -Recurse $p $out }
}

# The .kh2mod: a ZIP with forward-slash names (what the game reads).
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$package = Join-Path $dir "out\$name.kh2mod"
if (Test-Path $package) { Remove-Item -Force $package }
$zip = [System.IO.Compression.ZipFile]::Open($package, 'Create')
try {
    $root = (Resolve-Path $out).Path.TrimEnd('\') + '\'
    Get-ChildItem -Recurse -File $out | ForEach-Object {
        $entry = $_.FullName.Substring($root.Length) -replace '\\', '/'
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $_.FullName, $entry, 'Optimal') | Out-Null
    }
} finally { $zip.Dispose() }
Write-Host "Packed $package"

if ($Install) {
    $target = Join-Path $Install $name
    if (Test-Path $target) { Remove-Item -Recurse -Force $target }
    Copy-Item -Recurse $out $target
    Write-Host "Installed as a folder mod: $target"
}
