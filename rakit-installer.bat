@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 (
    echo Rust belum terpasang. Pasang dari https://rustup.rs lalu jalankan lagi.
    pause
    exit /b 1
)
cargo tauri --version >nul 2>nul
if errorlevel 1 cargo install tauri-cli --version "^2" --locked
cd src-tauri
cargo tauri build
if errorlevel 1 ( pause & exit /b 1 )
start "" "..\target\release\bundle\nsis"
pause
