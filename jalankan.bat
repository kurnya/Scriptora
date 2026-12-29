@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 (
    echo Rust belum terpasang. Pasang dari https://rustup.rs lalu jalankan lagi.
    pause
    exit /b 1
)
echo Menyiapkan aplikasi. Pertama kali bisa beberapa menit...
cargo run --release -p pembaca-bab
if errorlevel 1 pause
