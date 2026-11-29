@echo off
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
if errorlevel 1 (
  echo Could not initialize the MSVC environment.
  exit /b 1
)
pushd "%~dp0.."
taskkill /F /IM flint.exe >nul 2>&1
taskkill /F /IM msedgewebview2.exe >nul 2>&1
node scripts\release.mjs %*
