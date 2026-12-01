@echo off
setlocal
cd /d "%~dp0"

rem Runs the app from source (release build) using the content\ folder as data.
where cargo >nul 2>&1 || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>&1 || (
    echo [LOI] Chua cai Rust. Chay setup.bat de xem huong dan.
    exit /b 1
)
cargo run --release
exit /b %errorlevel%
