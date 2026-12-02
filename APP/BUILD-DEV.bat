@echo off
chcp 65001 >nul
title Build Dev - apikey
cd /d "%~dp0"

echo ========================================
echo    Build Dev - apikey
echo ========================================
echo.

:: Tat app va vite cu (neu con chay)
echo [1/3] Dang tat apikey neu dang chay...
taskkill /F /IM apikey.exe /T 2>nul
for /f "tokens=5" %%a in ('netstat -aon ^| findstr ":1439 " 2^>nul') do taskkill /F /PID %%a 2>nul
timeout /t 2 >nul

:: Build Rust backend
echo.
echo [2/3] Building Rust backend...
cd /d "%~dp0src-tauri"
cargo build
if %errorlevel% neq 0 (
    echo.
    echo [ERROR] Build failed! Check errors above.
    pause
    exit /b 1
)

:: Start dev mode
echo.
echo [3/3] Starting dev mode...
cd /d "%~dp0"
echo      - Frontend: Vite dev server port 1439 (auto-reload)
echo      - Backend: Built and running
echo.
echo      Press Ctrl+C to stop
echo.

call npm run app
