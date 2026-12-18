@echo off
rem Builds Crypto Oracle: first the pages, then the program that carries them.
rem Needs Rust (GNU), Node 22 and the MSYS2 UCRT64 compiler, or the copies in .tools.
setlocal
cd /d "%~dp0"
if exist ".tools\cargo\bin\cargo.exe" (
  set "RUSTUP_HOME=%~dp0.tools\rustup"
  set "CARGO_HOME=%~dp0.tools\cargo"
  set "PATH=%~dp0.tools\cargo\bin;%PATH%"
)
if exist ".tools\node\node.exe" set "PATH=%~dp0.tools\node;%PATH%"
if exist "C:\msys64\ucrt64\bin\gcc.exe" set "PATH=C:\msys64\ucrt64\bin;%PATH%"
set NEXT_TELEMETRY_DISABLED=1

echo [1/2] Building the pages...
cd /d "%~dp0frontend" || goto failed
if not exist "node_modules" (
  call npm ci --no-audit --no-fund || goto failed
)
call npm run build || goto failed

echo [2/2] Building the program...
cd /d "%~dp0engine" || goto failed
cargo build --release || goto failed

rem The app or Claude Code may be using the old program. Windows does not allow replacing a
rem running program, but it can be renamed. Old copies are deleted once nothing uses them.
cd /d "%~dp0"
if not exist "bin" mkdir "bin"
del /q "bin\old-*.exe" >nul 2>nul
if exist "bin\oracle.exe" ren "bin\oracle.exe" "old-%RANDOM%%RANDOM%.exe" || goto failed
copy /y "engine\target\release\oracle.exe" "bin\oracle.exe" >nul || goto failed
del /q "bin\old-*.exe" >nul 2>nul

echo.
echo Done. Double-click start.cmd to open the app.
echo If the app or Claude Code was open, restart it to use the new version.
exit /b 0

:failed
echo.
echo The build stopped because of the error above.
exit /b 1
