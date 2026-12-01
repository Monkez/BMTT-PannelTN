@echo off
setlocal
cd /d "%~dp0"

rem Checks the toolchain and downloads the Rust dependencies. Safe to run again.
where cargo >nul 2>&1 || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>&1
if errorlevel 1 (
    echo Chua cai Rust.
    echo  1. Tai va chay rustup-init.exe tu https://rustup.rs
    echo  2. Chon cai dat mac dinh ^(stable, x86_64-pc-windows-msvc^)
    echo  3. Neu duoc hoi, cai "Visual Studio Build Tools" kem "Desktop development with C++"
    echo  4. Mo lai cua so lenh roi chay setup.bat lan nua.
    exit /b 1
)
cargo --version
echo Tai thu vien...
cargo fetch
if errorlevel 1 exit /b 1
echo San sang. Chay run.bat de mo phan mem, build.bat de dong goi.
exit /b 0
