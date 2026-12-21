@echo off
setlocal EnableExtensions
rem RuStudio - pelancar low-spec, grafik DirectX 12. Guna HANYA jika RuStudio-LowSpec.cmd ranap semasa dibuka.
rem Letak fail ini bersama rustudio.exe. Lihat BACA-SAYA.txt dan docs\LOWSPEC.md.
set "APPDIR=%~dp0"
set "RUSTUDIO_LOWSPEC=1"
set "WGPU_BACKEND=dx12"
rem Cache aset kekal pada pemacu tempat folder ini berada (USB), bukan pada eMMC dalaman.
if not defined RUSTUDIO_CACHE_DIR set "RUSTUDIO_CACHE_DIR=%APPDIR%data\cache"
if not exist "%RUSTUDIO_CACHE_DIR%\" mkdir "%RUSTUDIO_CACHE_DIR%" >nul 2>&1
if not exist "%APPDIR%rustudio.exe" goto :missing
start "" /D "%APPDIR%" "%APPDIR%rustudio.exe" %*
endlocal
exit /b 0
:missing
echo rustudio.exe tidak ditemui dalam folder ini: %APPDIR%
pause
endlocal
exit /b 1
