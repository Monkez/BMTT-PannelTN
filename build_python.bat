@echo off
setlocal

cd /d "%~dp0"

set "APP_NAME=BMTT-PanelTN"
set "PYTHON=python"

if exist ".venv\Scripts\python.exe" (
    set "PYTHON=.venv\Scripts\python.exe"
)

echo [1/2] Checking PyInstaller...
"%PYTHON%" -c "import PyInstaller" >nul 2>&1
if errorlevel 1 (
    echo PyInstaller is not installed. Installing it now...
    "%PYTHON%" -m pip install pyinstaller
    if errorlevel 1 goto :error
)

echo [2/2] Building "%APP_NAME%"...
"%PYTHON%" -m PyInstaller ^
    --noconfirm ^
    --clean ^
    --onedir ^
    --noconsole ^
    --contents-directory . ^
    --name "%APP_NAME%" ^
    --icon "%~dp0DKL.ico" ^
    --collect-all qfluentwidgets ^
    --add-data "%~dp0data;data" ^
    --distpath "output" ^
    --workpath "build" ^
    --specpath "build" ^
    "%~dp0main.py"

if errorlevel 1 goto :error

echo.
echo Build completed successfully:
echo "%~dp0output\%APP_NAME%\%APP_NAME%.exe"
pause
exit /b 0

:error
echo.
echo Build failed. Check the error messages above.
pause
exit /b 1
