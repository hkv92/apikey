@echo off
chcp 65001 >nul
title Build Release (Clean) - apikey
cd /d "%~dp0"

echo ========================================
echo    Build Release (Clean) - apikey
echo ========================================
echo.

:: Tat app cu de file exe khong bi khoa
echo [1/4] Dang tat apikey neu dang chay...
taskkill /F /IM apikey.exe /T 2>nul
timeout /t 2 >nul

:: Xoa build cache
echo.
echo [2/4] Dang xoa build cache (cargo clean)...
echo       Buoc nay mat vai phut...
echo.
cd /d "%~dp0src-tauri"
cargo clean
echo.
echo       Da xoa xong build cache.

:: Build release
echo.
echo [3/4] Dang build release (tu dau)...
echo       Buoc nay mat 5-15 phut...
echo.
cd /d "%~dp0"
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
echo [4/4] Hoan tat.
echo.
pause
