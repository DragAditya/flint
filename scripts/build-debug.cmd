@echo off
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
if errorlevel 1 exit /b 1
pushd "%~dp0.."
rem A running instance locks the executable, and WebView2 keeps its browser
rem process alive across runs.
taskkill /F /IM flint.exe >nul 2>&1
taskkill /F /IM msedgewebview2.exe >nul 2>&1
call npm run tauri build -- --debug --no-bundle
