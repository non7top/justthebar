@echo off
call "%~dp0rotate-log.cmd"
echo Signaling running PryBar to restart...
"%~dp0jtb-app.exe" --restart
