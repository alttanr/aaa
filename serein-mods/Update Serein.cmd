@echo off
rem Double-click to update Serein to the newest release with your mods.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Update-Serein.ps1" %*
pause
