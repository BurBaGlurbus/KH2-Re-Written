# Build the Android app (source/android) into a debug-signed arm64 APK:
#   target\android\KH2RW-Android.apk
# See docs/ANDROID.md. Needs, outside the checkout:
#   - the Rust target: rustup target add aarch64-linux-android
#   - an Android SDK folder with ndk\<version>, build-tools\<version> and
#     platforms\android-<n>\android.jar (Android Studio's SDK works as is)
#   - a JDK on PATH or in JAVA_HOME (for javac, apksigner and keytool)
# No Gradle: the app uses Android's NativeActivity, so the APK is the manifest,
# the native library and one small Java class (source/android/java: the
# permission popup), compiled with javac and d8. No game data goes into it.
#
#   -Sdk <folder>  the SDK folder (else ANDROID_HOME, ANDROID_SDK_ROOT,
#                  %LOCALAPPDATA%\Android\Sdk, then ~\Android\Sdk)
#   -Dev           the development profile instead of release
#   -Install       install on the phone connected over USB (adb install -r)
#   -Clippy        only run clippy (-D warnings) on the app and the engine for
#                  the Android target; no APK
# CARGO_TARGET_DIR is honoured (for a worktree sharing a checkout's builds);
# the APK still goes in this checkout's target\android.
param([string]$Sdk, [switch]$Dev, [switch]$Install, [switch]$Clippy)

$ErrorActionPreference = 'Stop'
$env:PATH = (Join-Path $env:USERPROFILE '.cargo/bin') + [IO.Path]::PathSeparator + $env:PATH
$target = 'aarch64-linux-android'
$minSdk = 26
$targetSdk = 35

function Find-Newest([string]$folder, [string]$filter = '*') {
    if (-not (Test-Path -LiteralPath $folder)) { return $null }
    Get-ChildItem -LiteralPath $folder -Directory -Filter $filter |
        Sort-Object { [version]($_.Name -replace '^android-', '' -replace '[^0-9.].*$', '' -replace '^(\d+)$', '$1.0') } |
        Select-Object -Last 1
}

$candidates = @($Sdk, $env:ANDROID_HOME, $env:ANDROID_SDK_ROOT,
    (Join-Path $env:LOCALAPPDATA 'Android\Sdk'), (Join-Path $env:USERPROFILE 'Android\Sdk')) |
    Where-Object { $_ -and (Test-Path -LiteralPath $_) }
$sdkRoot = $candidates | Select-Object -First 1
if (-not $sdkRoot) { throw 'No Android SDK folder found. Pass -Sdk <folder> or set ANDROID_HOME.' }

$ndk = if ($env:ANDROID_NDK_ROOT -and (Test-Path -LiteralPath $env:ANDROID_NDK_ROOT)) {
    Get-Item -LiteralPath $env:ANDROID_NDK_ROOT
} else { Find-Newest (Join-Path $sdkRoot 'ndk') }
if (-not $ndk) { throw "No NDK under $sdkRoot\ndk (or ANDROID_NDK_ROOT)." }
$buildTools = Find-Newest (Join-Path $sdkRoot 'build-tools')
if (-not $buildTools) { throw "No build-tools under $sdkRoot\build-tools." }
$platform = Get-ChildItem -LiteralPath (Join-Path $sdkRoot 'platforms') -Directory -Filter 'android-*' -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^android-(\d+)$' -and (Test-Path (Join-Path $_.FullName 'android.jar')) } |
    Sort-Object { [int]($_.Name -replace 'android-', '') } | Select-Object -Last 1
if (-not $platform) { throw "No platforms\android-<n>\android.jar under $sdkRoot." }
if (-not ((& rustup target list --installed) -contains $target)) {
    throw "The Rust target is missing. Run: rustup target add $target"
}
if (-not $env:JAVA_HOME -and -not (Get-Command java -ErrorAction SilentlyContinue)) {
    throw 'No JDK found (JAVA_HOME or java on PATH); apksigner needs one.'
}
# Oracle's installer puts only java.exe on PATH, so ask Java where its JDK is.
$javaHome = if ($env:JAVA_HOME) { $env:JAVA_HOME } else {
    $ErrorActionPreference = 'Continue'
    $settings = & cmd /c 'java -XshowSettings:properties -version 2>&1'
    $ErrorActionPreference = 'Stop'
    ($settings | Select-String '^\s*java\.home = (.+)$' | Select-Object -First 1).Matches[0].Groups[1].Value.Trim()
}
$keytool = Join-Path $javaHome 'bin\keytool.exe'
# Also refuse an APK whose library is not stored and 16 KB aligned: Android
# will not install it, and apksigner does not notice.
function Assert-StoredLibrary([string]$path) {
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path $path))
    # The central directory, found from the end-of-directory record.
    $end = $bytes.Length - 22
    while ($end -ge 0 -and [BitConverter]::ToUInt32($bytes, $end) -ne 0x06054b50) { $end-- }
    if ($end -lt 0) { throw "$path is not a zip file." }
    $count = [BitConverter]::ToUInt16($bytes, $end + 10)
    $at = [int][BitConverter]::ToUInt32($bytes, $end + 16)
    for ($i = 0; $i -lt $count; $i++) {
        $method = [BitConverter]::ToUInt16($bytes, $at + 10)
        $nameLength = [BitConverter]::ToUInt16($bytes, $at + 28)
        $skip = 46 + $nameLength + [BitConverter]::ToUInt16($bytes, $at + 30) + [BitConverter]::ToUInt16($bytes, $at + 32)
        $local = [int][BitConverter]::ToUInt32($bytes, $at + 42)
        if ([Text.Encoding]::ASCII.GetString($bytes, $at + 46, $nameLength) -eq 'lib/arm64-v8a/libkh2rw_android.so') {
            $data = $local + 30 + [BitConverter]::ToUInt16($bytes, $local + 26) + [BitConverter]::ToUInt16($bytes, $local + 28)
            if ($method -ne 0) { throw "The library is compressed (zip method $method); Android will not install the APK." }
            if ($data % 16384 -ne 0) { throw "The library starts at byte $data, not on a 16 KB page." }
            return
        }
        $at += $skip
    }
    throw 'The APK has no lib/arm64-v8a/libkh2rw_android.so.'
}
if (-not (Test-Path -LiteralPath $keytool)) { throw "No keytool in $javaHome\bin; install a JDK, not only a Java runtime." }

$llvm = Join-Path $ndk.FullName 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$clang = Join-Path $llvm 'clang.exe'
if (-not (Test-Path -LiteralPath $clang)) { throw "No NDK clang at $clang." }
Write-Output "SDK $sdkRoot; NDK $($ndk.Name); build-tools $($buildTools.Name); $($platform.Name)"

Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    # Link with the NDK's clang directly. Only the Android target sees these
    # flags, so desktop build scripts and proc macros keep their cached builds.
    $triple = 'AARCH64_LINUX_ANDROID'
    $clangTarget = "--target=$target$minSdk"
    Set-Item "env:CARGO_TARGET_${triple}_LINKER" $clang
    Set-Item "env:CARGO_TARGET_${triple}_RUSTFLAGS" "-C link-arg=$clangTarget"
    Set-Item 'env:CC_aarch64_linux_android' $clang
    Set-Item 'env:CXX_aarch64_linux_android' (Join-Path $llvm 'clang++.exe')
    Set-Item 'env:CFLAGS_aarch64_linux_android' $clangTarget
    Set-Item 'env:CXXFLAGS_aarch64_linux_android' $clangTarget
    Set-Item 'env:AR_aarch64_linux_android' (Join-Path $llvm 'llvm-ar.exe')
    $env:ANDROID_NDK_ROOT = $ndk.FullName
    $env:ANDROID_NDK_HOME = $ndk.FullName

    if ($Clippy) {
        & cargo clippy -p main -p android --lib --target $target --locked -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'clippy found problems for the Android target.' }
        return
    }
    $cargoTarget = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $buildProfile = if ($Dev) { 'dev' } else { 'release' }
    & cargo build -p android --lib --target $target --profile $buildProfile --locked
    if ($LASTEXITCODE -ne 0) { throw 'The Android library did not build.' }
    $profileFolder = if ($Dev) { 'debug' } else { 'release' }
    $library = Join-Path $cargoTarget "$target\$profileFolder\libkh2rw_android.so"
    if (-not (Test-Path -LiteralPath $library)) { throw "Cargo wrote no $library." }

    $out = 'target\android'
    $stage = Join-Path $out 'stage'
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    New-Item -ItemType Directory -Force (Join-Path $stage 'lib\arm64-v8a') | Out-Null
    $stripped = Join-Path $stage 'lib\arm64-v8a\libkh2rw_android.so'
    & (Join-Path $llvm 'llvm-strip.exe') --strip-unneeded -o $stripped $library
    if ($LASTEXITCODE -ne 0) { throw 'llvm-strip failed.' }

    # Version name from the workspace, version code as major*10000+minor*100+patch.
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "(\d+)\.(\d+)\.(\d+)"' |
        Select-Object -First 1).Matches[0]
    $versionName = $version.Groups[1..3].Value -join '.'
    $versionCode = [int]$version.Groups[1].Value * 10000 + [int]$version.Groups[2].Value * 100 + [int]$version.Groups[3].Value

    $unsigned = Join-Path $stage 'unsigned.apk'
    & (Join-Path $buildTools.FullName 'aapt2.exe') link -o $unsigned `
        --manifest source\android\AndroidManifest.xml -I (Join-Path $platform.FullName 'android.jar') `
        --min-sdk-version $minSdk --target-sdk-version $targetSdk `
        --version-code $versionCode --version-name $versionName
    if ($LASTEXITCODE -ne 0) { throw 'aapt2 link failed.' }

    # The Java helper (the native code cannot make a dialog on its own
    # thread): javac against android.jar, then d8 into classes.dex.
    $classes = Join-Path $stage 'classes'
    New-Item -ItemType Directory -Force $classes | Out-Null
    $sources = @(Get-ChildItem -LiteralPath source\android\java -Recurse -Filter *.java | ForEach-Object FullName)
    & (Join-Path $javaHome 'bin\javac.exe') --release 11 -Xlint:-options -encoding UTF-8 `
        -classpath (Join-Path $platform.FullName 'android.jar') -d $classes @sources
    if ($LASTEXITCODE -ne 0) { throw 'javac failed.' }
    $classFiles = @(Get-ChildItem -LiteralPath $classes -Recurse -Filter *.class | ForEach-Object FullName)
    & (Join-Path $buildTools.FullName 'd8.bat') --release --min-api $minSdk `
        --lib (Join-Path $platform.FullName 'android.jar') --output $stage @classFiles
    if ($LASTEXITCODE -ne 0) { throw 'd8 failed.' }
    & (Join-Path $javaHome 'bin\jar.exe') --update --no-manifest --file $unsigned -C $stage 'classes.dex'
    if ($LASTEXITCODE -ne 0) { throw 'jar could not add classes.dex.' }

    # The library goes in stored (zip method 0), so Android maps it straight
    # from the APK (extractNativeLibs="false") instead of unpacking a second
    # copy. Android refuses to install the APK ("App not installed") if it is
    # deflated, even at level 0, which is what .NET's ZipArchive writes, and
    # `aapt add` ignores -0. The JDK's jar stores it.
    & (Join-Path $javaHome 'bin\jar.exe') --update --no-compress --no-manifest --file $unsigned `
        -C $stage 'lib/arm64-v8a/libkh2rw_android.so'
    if ($LASTEXITCODE -ne 0) { throw 'jar could not add the library.' }

    $aligned = Join-Path $stage 'aligned.apk'
    & (Join-Path $buildTools.FullName 'zipalign.exe') -f -P 16 4 $unsigned $aligned
    if ($LASTEXITCODE -ne 0) { throw 'zipalign failed.' }

    # Android's usual debug key, made once in ~\.android like Android Studio does.
    $keystore = Join-Path $env:USERPROFILE '.android\debug.keystore'
    if (-not (Test-Path -LiteralPath $keystore)) {
        New-Item -ItemType Directory -Force (Split-Path $keystore) | Out-Null
        & $keytool -genkeypair -keystore $keystore -storepass android -alias androiddebugkey `
            -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug,O=Android,C=US'
        if ($LASTEXITCODE -ne 0) { throw 'keytool could not make the debug key.' }
    }
    $apk = Join-Path $out 'KH2RW-Android.apk'
    $apksigner = Join-Path $buildTools.FullName 'apksigner.bat'
    & $apksigner sign --ks $keystore --ks-pass pass:android --key-pass pass:android `
        --ks-key-alias androiddebugkey --out $apk $aligned
    if ($LASTEXITCODE -ne 0) { throw 'apksigner sign failed.' }
    & $apksigner verify $apk
    if ($LASTEXITCODE -ne 0) { throw 'apksigner verify failed.' }
    Remove-Item -LiteralPath "$apk.idsig" -ErrorAction SilentlyContinue
    Assert-StoredLibrary $apk

    $size = (Get-Item -LiteralPath $apk).Length
    Write-Output ('{0} ({1:N1} MiB, version {2} code {3})' -f (Resolve-Path $apk), ($size / 1MB), $versionName, $versionCode)
    if ($Install) {
        $adb = Join-Path $sdkRoot 'platform-tools\adb.exe'
        if (-not (Test-Path -LiteralPath $adb)) { $adb = 'adb' }
        & $adb install -r $apk
        if ($LASTEXITCODE -ne 0) { throw 'adb install failed. Is the phone connected with USB debugging on?' }
    }
} finally {
    Pop-Location
}
