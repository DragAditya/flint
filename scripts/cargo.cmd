@echo off
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
if errorlevel 1 (
  echo Could not initialize the MSVC environment.
  exit /b 1
)
cd /d "%~dp0..\src-tauri"
cargo.exe %*
