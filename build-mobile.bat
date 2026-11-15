@echo off
rem Builds the Android app (docs/ANDROID.md) and copies the APK to the Desktop.
rem   build-mobile           build target\android\KH2RW-Android.apk
rem   build-mobile install   also install it on a phone connected with USB debugging
rem Other arguments go to tools\Build-Android.ps1 (for example -Sdk <folder>).
setlocal
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
pushd "%~dp0" || exit /b 1
set "ARGS="
:args
if "%~1"=="" goto build
if /i "%~1"=="install" (set "ARGS=%ARGS% -Install") else (set "ARGS=%ARGS% %1")
shift
goto args
:build
set "STARTED=%TIME%"
powershell -NoProfile -ExecutionPolicy Bypass -File tools\Build-Android.ps1 %ARGS%
set "BUILD_EXIT_CODE=%ERRORLEVEL%"
if not "%BUILD_EXIT_CODE%"=="0" goto done
set "DESKTOP=%USERPROFILE%\Desktop"
if defined OneDrive if exist "%OneDrive%\Desktop" set "DESKTOP=%OneDrive%\Desktop"
copy /y "target\android\KH2RW-Android.apk" "%DESKTOP%\KH2RW-Android.apk" >nul
if errorlevel 1 (
    echo Could not copy the APK to %DESKTOP%.
    set "BUILD_EXIT_CODE=1"
    goto done
)
echo.
if exist "%DESKTOP%\KH2RW-debug.apk" del "%DESKTOP%\KH2RW-debug.apk"
echo The APK is at %DESKTOP%\KH2RW-Android.apk
:done
popd
echo.
echo Started %STARTED%, finished %TIME%.
echo Build finished with exit code %BUILD_EXIT_CODE%.
pause
exit /b %BUILD_EXIT_CODE%
