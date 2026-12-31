@echo off
setlocal EnableExtensions
rem Canonical manual build/start entry; version requirements live in package.json and checks in scripts\manual-build-start.ps1.
rem Builds and launches the current local source; it does not run git pull.
rem The launcher discovers and loads installed Visual Studio C++ tools when needed.
rem The launcher keeps a WebView2 profile per application data directory.

pushd "%~dp0" >nul
if errorlevel 1 (
  echo Could not enter the PhotoOrganizer project directory: "%~dp0"
  exit /b 1
)

powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\manual-build-start.ps1" %*
set "PHOTO_ORGANIZER_EXIT_CODE=%ERRORLEVEL%"
popd
if not "%PHOTO_ORGANIZER_EXIT_CODE%"=="0" (
  echo.
  echo PhotoOrganizer manual build/start failed. Exit code: %PHOTO_ORGANIZER_EXIT_CODE%
  if /i not "%~1"=="-CheckOnly" pause
)
exit /b %PHOTO_ORGANIZER_EXIT_CODE%
