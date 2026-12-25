@echo off
rem Builds (if needed) and starts Fleet from this folder.
cd /d "%~dp0"
rem rustup's install folder, in case this console did not inherit it from the user PATH.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cargo run --release --bin fleet
if errorlevel 1 pause
