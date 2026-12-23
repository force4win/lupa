@echo off
setlocal
pushd "%~dp0" || exit /b 1
cargo run --locked -- %*
set "status=%errorlevel%"
popd
exit /b %status%
