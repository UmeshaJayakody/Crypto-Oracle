@echo off
rem Starts Crypto Oracle on http://localhost:8000 and opens it in the browser.
rem Forecasts are made and saved only while this window is open. Close it to stop the app.
cd /d "%~dp0"
if not exist "bin\oracle.exe" (
  echo The program is not built yet. Double-click build.cmd first.
  pause
  exit /b 1
)
title Crypto Oracle
"bin\oracle.exe" serve --open
if errorlevel 1 pause
