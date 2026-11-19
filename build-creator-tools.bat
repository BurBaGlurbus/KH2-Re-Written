@echo off
rem Builds the Creator Kit (docs/creator-kit.md): the program
rem "Mythril Workshop.exe" (a working title; it was "KH2RW Creator Kit.exe")
rem and the command kh2create.exe, in the folder build.bat puts the
rem launcher in.
rem   build-creator-tools          the optimized build
rem   build-creator-tools -Debug   a quick unoptimized build
setlocal
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
pushd "%~dp0" || exit /b 1
set "STARTED=%TIME%"
powershell -NoProfile -ExecutionPolicy Bypass -File tools\Build-CreatorTools.ps1 %*
set "BUILD_EXIT_CODE=%ERRORLEVEL%"
popd
echo.
echo Started %STARTED%, finished %TIME%.
echo Build finished with exit code %BUILD_EXIT_CODE%.
pause
exit /b %BUILD_EXIT_CODE%
