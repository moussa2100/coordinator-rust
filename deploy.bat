@echo off
rem Builds Fleet as one self-contained exe and copies it to the deploy folder.
rem The C runtime is linked into the exe, so it needs no DLLs beside it and runs from any folder.
cd /d "%~dp0"
rem rustup's install folder, in case this console did not inherit it from the user PATH.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
rem Own target folder, so this build does not invalidate the cache used by run.bat.
set "CARGO_TARGET_DIR=target\deploy"
set "RUSTFLAGS=-C target-feature=+crt-static"
cargo build --release --bin fleet
if errorlevel 1 goto failed
rem Stop any running fleet.exe, because Windows locks it and the copy below would fail.
rem taskkill returns an error when no fleet.exe runs; that is fine, so its result is ignored.
taskkill /F /IM fleet.exe /T >nul 2>&1
if not exist deploy mkdir deploy
copy /y "target\deploy\release\fleet.exe" "deploy\fleet.exe" >nul
if errorlevel 1 goto failed
echo Deployed: %~dp0deploy\fleet.exe
pause
exit /b 0

:failed
echo Deploy failed.
pause
exit /b 1
