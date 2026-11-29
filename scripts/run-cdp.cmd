@echo off
setlocal
set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 --remote-allow-origins=*
pushd "%~dp0.."

rem WebView2 keeps its browser process alive between runs and ignores the
rem debug flag if one is already up, so clear leftovers before starting.
taskkill /F /IM flint.exe >nul 2>&1
taskkill /F /IM msedgewebview2.exe >nul 2>&1

start "" "src-tauri\target\debug\flint.exe"
