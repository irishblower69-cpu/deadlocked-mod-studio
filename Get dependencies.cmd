@echo off
rem Lists what Mod Studio needs and offers to download what is missing. Double-click it.
rem   "Get dependencies.cmd" -Check   only lists
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\get-dependencies.ps1" %*
set R=%ERRORLEVEL%
if not defined NO_PAUSE pause
exit /b %R%
