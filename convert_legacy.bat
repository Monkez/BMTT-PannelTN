@echo off
setlocal
cd /d "%~dp0"

rem Converts the old Excel lessons (data\lessons\<panel>\*.xlsm) into the new format.
rem Output goes to a NEW folder so that lessons edited in the app are never overwritten.
rem Usage: convert_legacy.bat [old data folder] [output folder]

set "SRC=%~1"
if "%SRC%"=="" set "SRC=data"
set "DST=%~2"
if "%DST%"=="" set "DST=content_import"

if not exist "%SRC%\lessons" (
    echo [LOI] Khong thay thu muc "%SRC%\lessons".
    exit /b 1
)
if exist "%DST%\panels.json" (
    echo [LOI] "%DST%" da co du lieu. Chon thu muc dich khac hoac xoa no truoc.
    exit /b 1
)

where cargo >nul 2>&1 || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cargo run --release --quiet -- --import-legacy "%SRC%" "%DST%"
if errorlevel 1 exit /b 1
echo.
echo Da chuyen xong vao "%DST%". Kiem tra roi chep cac bai can dung sang content\lessons\.
exit /b 0
