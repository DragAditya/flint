@echo off
setlocal
set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 --remote-allow-origins=*
pushd "%~dp0.."

rem Same harness as run-cdp.cmd, pointed at the release binary so latency
rem numbers and the installer build are measured on real code.
taskkill /F /IM flint.exe >nul 2>&1
taskkill /F /IM msedgewebview2.exe >nul 2>&1

start "" "src-tauri\target\release\flint.exe"
