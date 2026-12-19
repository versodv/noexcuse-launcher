@echo off
title NoExcuse Launcher Installer
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install_launcher.ps1" %*
if errorlevel 1 pause
