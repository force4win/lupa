@echo off
setlocal
pushd "%~dp0" || exit /b 1
cargo build --release --locked
set "status=%errorlevel%"
popd
exit /b %status%
