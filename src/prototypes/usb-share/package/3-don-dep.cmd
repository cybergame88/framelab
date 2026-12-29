@echo off
rem Co may ma mot trong hai ban PowerShell bi hong: thu ban mac dinh, khong duoc thi dung ban 32-bit.
set "PS=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
"%PS%" -NoProfile -Command "Join-Path a b" >nul 2>nul || set "PS=%SystemRoot%\SysWOW64\WindowsPowerShell\v1.0\powershell.exe"
"%PS%" -NoProfile -ExecutionPolicy Bypass -File "%~dp0chia-se.ps1" -Clean
if errorlevel 1 pause
