@echo off
cd /d "%~dp0rust-app"
if exist target\release\signalsort.exe (
    target\release\signalsort.exe %*
    exit /b
)
where cargo >nul 2>&1
if errorlevel 1 (
    echo Install Rust from https://rustup.rs to build SignalSort.
    pause
    exit /b 1
)
cargo run --release --locked -- %*
if errorlevel 1 pause
