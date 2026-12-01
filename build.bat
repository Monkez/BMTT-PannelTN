@echo off
setlocal EnableExtensions
cd /d "%~dp0"

rem Builds the release version into dist\BMTT-PanelTN-v<version>\ (exe + data).
rem Usage: build.bat            build and package
rem        build.bat /noclean   keep older dist folders

call :find_cargo || exit /b 1

for /f "tokens=3 delims= " %%v in ('findstr /b /c:"version = " Cargo.toml') do (
    if not defined VER set "VER=%%~v"
)
if not defined VER (
    echo [LOI] Khong doc duoc phien ban trong Cargo.toml
    exit /b 1
)
set "OUT=dist\BMTT-PanelTN-v%VER%"
set "STAGE=dist\.stage-%VER%"

echo [1/5] Kiem tra ma nguon (test)...
cargo test --release --quiet
if errorlevel 1 goto :fail

echo [2/5] Bien dich ban release v%VER%...
cargo build --release
if errorlevel 1 goto :fail

echo [3/5] Dong goi vao %OUT%...
if exist "%STAGE%" rmdir /s /q "%STAGE%"
mkdir "%STAGE%" || goto :fail
copy /y "target\release\BMTT-PanelTN.exe" "%STAGE%\" >nul || goto :fail
robocopy "content" "%STAGE%\data" /E /NFL /NDL /NJH /NJS /NP /XD "content\users\progress" "content\backups" "content\recycle_bin" /XF accounts.json seeded.json *.tmp~ >nul
if errorlevel 8 goto :fail

echo [4/5] Kiem tra du lieu da dong goi...
set "BMTT_DATA_DIR=%CD%\%STAGE%\data"
"%STAGE%\BMTT-PanelTN.exe" --check-data > "%STAGE%\check-data.log" 2>&1
if errorlevel 1 (
    type "%STAGE%\check-data.log"
    goto :fail
)
del "%STAGE%\check-data.log" >nul 2>&1
set "BMTT_DATA_DIR="

echo [5/5] Hoan tat thu muc phat hanh...
if exist "%OUT%" (
    rmdir /s /q "%OUT%" 2>nul
    if exist "%OUT%" (
        echo [LOI] Khong xoa duoc %OUT% ^(phan mem dang chay?^). Dong phan mem roi chay lai.
        goto :fail
    )
)
move "%STAGE%" "%OUT%" >nul || goto :fail

if /i not "%~1"=="/noclean" (
    for /d %%d in (dist\BMTT-PanelTN-v*) do (
        if /i not "%%~fd"=="%CD%\%OUT%" rmdir /s /q "%%d" 2>nul
    )
)

echo.
echo Xong: "%CD%\%OUT%\BMTT-PanelTN.exe"
exit /b 0

:find_cargo
where cargo >nul 2>&1 && exit /b 0
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
    exit /b 0
)
echo [LOI] Chua cai Rust. Chay setup.bat de xem huong dan.
exit /b 1

:fail
echo.
echo [LOI] Build that bai. Xem thong bao phia tren.
if exist "%STAGE%" rmdir /s /q "%STAGE%" 2>nul
exit /b 1
