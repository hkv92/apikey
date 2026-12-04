@echo off
chcp 65001 >nul
title Build Dev (Clean) - apikey
cd /d "%~dp0"

echo ========================================
echo    Build Dev (Clean) - apikey
echo ========================================
echo.

:: Tat app va vite cu (neu con chay)
echo [1/5] Dang tat apikey neu dang chay...
taskkill /F /IM apikey.exe /T 2>nul
for /f "tokens=5" %%a in ('netstat -aon ^| findstr ":1440 " 2^>nul') do taskkill /F /PID %%a 2>nul
timeout /t 2 >nul

:: Xoa build cache
echo.
echo [2/5] Dang xoa build cache (cargo clean)...
echo       Buoc nay mat vai phut...
echo.
cd /d "%~dp0src-tauri"
cargo clean
echo.
echo       Da xoa xong build cache.

:: Xoa Windows icon cache (de icon moi hien dung)
echo.
echo [3/5] Dang xoa Windows icon cache...
taskkill /F /IM explorer.exe 2>nul
timeout /t 1 >nul
del /f /q "%LOCALAPPDATA%\IconCache.db" 2>nul
del /f /q "%LOCALAPPDATA%\Microsoft\Windows\Explorer\iconcache*" 2>nul
del /f /q "%LOCALAPPDATA%\Microsoft\Windows\Explorer\thumbcache*" 2>nul
start explorer.exe
timeout /t 1 >nul
echo       Da xoa xong icon cache.

:: Build Rust backend
echo.
echo [4/5] Building Rust backend (tu dau)...
echo       Buoc nay mat 3-10 phut...
echo.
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
echo [5/5] Starting dev mode...
cd /d "%~dp0"
echo      - Frontend: Vite dev server port 1440 (auto-reload)
echo      - Backend: Built and running
echo.
echo      Press Ctrl+C to stop
echo.

call npm run app
