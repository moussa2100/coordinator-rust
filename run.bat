@echo off
rem Builds (if needed) and starts Fleet from this folder.
cd /d "%~dp0"
rem rustup's install folder, in case this console did not inherit it from the user PATH.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
rem Agent hosts run this same exe (started with --host). They keep agents alive after the window
rem closes, so they are not stopped. A running exe is locked, so move it aside instead: Windows
rem allows renaming a running file. Copies left behind are removed on a later run, once unused.
del /q "target\release\fleet-old-*.exe" 2>nul
if exist "target\release\fleet.exe" move /y "target\release\fleet.exe" "target\release\fleet-old-%RANDOM%%RANDOM%.exe" >nul
cargo run --release --bin fleet
if errorlevel 1 pause
