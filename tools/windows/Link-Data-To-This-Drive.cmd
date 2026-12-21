@echo off
setlocal EnableExtensions
rem Pautkan folder data RuStudio (%LOCALAPPDATA%\rustudio) ke pemacu ini supaya
rem kandungan Studio yang dimuat turun tidak memenuhi eMMC dalaman. Tidak perlu admin.
rem Skrip ini TIDAK menyentuh folder sedia ada yang berisi data.
set "TARGET=%~dp0data\LocalAppData\rustudio"
set "LINK=%LOCALAPPDATA%\rustudio"
echo.
echo Pautkan data RuStudio ke pemacu ini
echo   Pautan : %LINK%
echo   Sasaran: %TARGET%
echo.
dir /AL /B "%LOCALAPPDATA%" 2>nul | findstr /I /X /C:"rustudio" >nul
if not errorlevel 1 goto :already
if exist "%LINK%\" goto :realfolder
mkdir "%TARGET%" >nul 2>&1
if not exist "%TARGET%\" goto :fail
mklink /J "%LINK%" "%TARGET%"
if errorlevel 1 goto :fail
echo.
echo Siap. Data RuStudio kini disimpan pada pemacu ini.
echo PENTING: sambungkan pemacu USB ini SEBELUM membuka RuStudio.
goto :end
:already
echo Pautan sudah wujud. Tiada perubahan dibuat.
goto :end
:realfolder
echo Folder "%LINK%" sudah wujud dan mengandungi data sebenar.
echo Skrip ini tidak mengubahnya supaya data tidak hilang.
echo Salin isinya ke "%TARGET%", padam folder lama, kemudian jalankan skrip ini semula.
goto :end
:fail
echo Gagal mencipta pautan. Pastikan pemacu ini boleh ditulis (bukan read-only).
:end
echo.
pause
endlocal
