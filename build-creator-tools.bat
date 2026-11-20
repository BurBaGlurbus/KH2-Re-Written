@echo off
rem Builds Mythril Studio (docs/creator-kit.md): the program
rem "Mythril Studio.exe" (it was "KH2 Mod Studio.exe", "Mythril Workshop.exe" and before that
rem "KH2RW Creator Kit.exe") and the command kh2create.exe, in the folder
rem build.bat puts the launcher in.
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
