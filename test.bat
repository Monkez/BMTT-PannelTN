@echo off
setlocal
cd /d "%~dp0"

where cargo >nul 2>&1 || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>&1 || (
    echo [LOI] Chua cai Rust. Chay setup.bat de xem huong dan.
    exit /b 1
)

echo [1/3] Unit test...
cargo test
if errorlevel 1 exit /b 1

echo [2/3] Clippy...
cargo clippy --all-targets -- -D warnings
if errorlevel 1 exit /b 1

echo [3/3] Kiem tra du lieu bai hoc trong content\ ...
set "BMTT_DATA_DIR=%CD%\content"
cargo run --quiet -- --check-data
if errorlevel 1 exit /b 1

echo Tat ca kiem tra deu dat.
exit /b 0
