@echo off
chcp 65001 >nul
title Build Release - apikey
cd /d "%~dp0"

echo ========================================
echo    Build Release - apikey
echo ========================================
echo.

:: Tat app cu de file exe khong bi khoa
echo [1/3] Dang tat apikey neu dang chay...
taskkill /F /IM apikey.exe /T 2>nul
timeout /t 2 >nul

:: Build release (npm run release = tauri build: build frontend + backend + NSIS)
echo.
echo [2/3] Dang build release...
echo.
call npm run release

:: Check result
echo.
if %ERRORLEVEL% EQU 0 (
    echo ========================================
    echo    BUILD THANH CONG!
    echo ========================================
    echo.
    echo File chay:
    echo   %~dp0src-tauri\target\release\apikey.exe
    echo File cai:
    echo   %~dp0src-tauri\target\release\bundle\nsis\
    echo.
    explorer "%~dp0src-tauri\target\release\bundle\nsis"
) else (
    echo ========================================
    echo    BUILD THAT BAI!
    echo ========================================
    echo.
    echo Kiem tra loi phia tren.
)

echo.
echo [3/3] Hoan tat.
echo.
pause
