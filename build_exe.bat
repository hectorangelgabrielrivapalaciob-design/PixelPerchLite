@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Rust not found. Install it from https://rustup.rs with the Visual Studio C++ Build Tools, then run this again. & pause & exit /b 1)
cargo build --release --locked || (echo. & echo BUILD FAILED - copy the error above. & pause & exit /b 1)
if not exist dist mkdir dist
copy /y target\release\pixelperch.exe dist\PixelPerch.exe >nul || (echo Copy failed. Quit PixelPerch and run again. & pause & exit /b 1)
echo.
echo Done: %~dp0dist\PixelPerch.exe
pause
