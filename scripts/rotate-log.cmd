@echo off
rem Moves prybar.log to prybar.<last write date>.log and keeps the newest 5 dated logs.
setlocal enabledelayedexpansion
if exist "%~dp0prybar.log" (
  for %%f in ("%~dp0prybar.log") do set "stamp=%%~tf"
  set "stamp=!stamp:/=-!"
  set "stamp=!stamp::=-!"
  set "stamp=!stamp: =_!"
  move /y "%~dp0prybar.log" "%~dp0prybar.!stamp!.log" >nul
  for /f "skip=5 delims=" %%f in ('dir /b /o-d "%~dp0prybar.*.log"') do del "%~dp0%%f"
)
