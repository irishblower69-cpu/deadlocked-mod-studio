@echo off
rem Builds Deadlocked Mod Studio from its source, in this folder. Double-click it.
setlocal
cd /d "%~dp0"
set "CARGO=cargo"
where cargo >nul 2>nul || set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
"%CARGO%" --version >nul 2>nul
if errorlevel 1 (
  echo Rust is missing. Run "Get dependencies.cmd" first and say yes to Rust and the C++ build tools.
  if not defined NO_PAUSE pause
  exit /b 1
)
"%CARGO%" build --release --locked %*
if errorlevel 1 (
  echo It did not build: the lines above say why. "link.exe not found" means the C++ build tools are missing.
  if not defined NO_PAUSE pause
  exit /b 1
)
copy /y "target\release\deadlocked-mod-studio.exe" "Deadlocked Mod Studio.exe" >nul
if errorlevel 1 (
  echo Close Mod Studio first, then run this again.
  if not defined NO_PAUSE pause
  exit /b 1
)
echo Done: "Deadlocked Mod Studio.exe" is in this folder.
if not defined NO_PAUSE pause
exit /b 0
