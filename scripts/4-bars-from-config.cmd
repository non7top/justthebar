@echo off
call "%~dp0rotate-log.cmd"
echo Bars from prybar.json next to the exe: right on monitor 0 (primary), left on monitor 1.
echo Edit and save prybar.json while it runs to see the bars move. A broken edit keeps the old layout, see prybar.log.
"%~dp0prybar.exe"
echo.
pause
