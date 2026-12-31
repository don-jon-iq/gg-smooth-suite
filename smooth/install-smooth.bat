@echo off
setlocal EnableExtensions

set "SCRIPT_DIR=%~dp0"
set "MODE=--try"
if /I "%~1"=="--install" set "MODE=--install"
if /I "%~1"=="--restore" set "MODE=--restore"
if /I "%~1"=="--try" set "MODE=--try"

set "SMOOTH_EXE=%SCRIPT_DIR%smooth.exe"
set "SHA_FILE=%SCRIPT_DIR%SHA256SUMS.txt"
set "SMOOTH_URL=https://github.com/fursonek/smooth/releases/download/v0.7.1/smooth.exe"
set "SHA_URL=https://github.com/fursonek/smooth/releases/download/v0.7.1/SHA256SUMS.txt"
set "CONFIG_SRC=%SCRIPT_DIR%smooth-config.toml"
set "CONFIG_DIR=%LOCALAPPDATA%\Smooth"
set "CONFIG_DST=%CONFIG_DIR%\config.toml"

if /I "%MODE%"=="--restore" (
    if not exist "%SMOOTH_EXE%" (
        echo ERROR: smooth.exe not found at "%SMOOTH_EXE%".
        exit /b 1
    )
    echo Restoring Windows taskbar via Smooth...
    "%SMOOTH_EXE%" --restore
    exit /b %ERRORLEVEL%
)

if not exist "%SMOOTH_EXE%" (
    echo Downloading Smooth v0.7.1...
    powershell -NoProfile -ExecutionPolicy Bypass -Command "Invoke-WebRequest -UseBasicParsing -Uri '%SMOOTH_URL%' -OutFile '%SMOOTH_EXE%'"
    if errorlevel 1 (
        echo ERROR: Failed to download smooth.exe.
        exit /b 1
    )
)

if not exist "%SHA_FILE%" (
    echo Downloading SHA256SUMS.txt...
    powershell -NoProfile -ExecutionPolicy Bypass -Command "Invoke-WebRequest -UseBasicParsing -Uri '%SHA_URL%' -OutFile '%SHA_FILE%'"
    if errorlevel 1 (
        echo ERROR: Failed to download SHA256SUMS.txt.
        exit /b 1
    )
)

echo Verifying SHA-256 checksum for smooth.exe...
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
    "$expected = (Get-Content -LiteralPath '%SHA_FILE%' | Where-Object { $_ -match '\s\*?smooth\.exe$' } | Select-Object -First 1) -replace '\s.*$','';" ^
    "if (-not $expected) { Write-Error 'smooth.exe entry missing in SHA256SUMS.txt'; exit 1 };" ^
    "$actual = (Get-FileHash -LiteralPath '%SMOOTH_EXE%' -Algorithm SHA256).Hash;" ^
    "if ($actual.ToLowerInvariant() -ne $expected.ToLowerInvariant()) { Write-Error \"Hash mismatch: expected $expected, got $actual\"; exit 1 };" ^
    "Write-Host \"SHA-256 OK: $actual\""
if errorlevel 1 (
    echo ERROR: SHA-256 verification failed. Aborting.
    exit /b 1
)

if not exist "%CONFIG_SRC%" (
    echo ERROR: Missing Smooth config file at "%CONFIG_SRC%".
    exit /b 1
)

if not exist "%CONFIG_DIR%" mkdir "%CONFIG_DIR%"
if exist "%CONFIG_DST%" (
    for /f %%T in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd_HHmmss"') do set "STAMP=%%T"
    copy /Y "%CONFIG_DST%" "%CONFIG_DST%.bak-%STAMP%" >nul
    echo Backed up existing config to "%CONFIG_DST%.bak-%STAMP%".
)

copy /Y "%CONFIG_SRC%" "%CONFIG_DST%" >nul
if errorlevel 1 (
    echo ERROR: Failed to copy smooth-config.toml to "%CONFIG_DST%".
    exit /b 1
)

if not exist "C:\ProgramData\GGSmoothSuite" mkdir "C:\ProgramData\GGSmoothSuite" 2>nul

echo Launching Smooth (%MODE%)...
if /I "%MODE%"=="--install" (
    "%SMOOTH_EXE%" --install
) else (
    start "" "%SMOOTH_EXE%" --try
)

endlocal
exit /b 0
