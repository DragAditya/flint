@echo off
setlocal
pushd "%~dp0.."
if not exist artifacts mkdir artifacts
node scripts\verify.mjs
