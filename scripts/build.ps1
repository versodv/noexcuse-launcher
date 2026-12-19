param(
    [string]$MingwBin = "C:\Users\Umut\.gemini\antigravity\scratch\toolchain\w64devkit\bin"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

if ($MingwBin -ne "" -and (Test-Path $MingwBin)) {
    $env:PATH = "$MingwBin;$env:PATH"
}

New-Item -ItemType Directory -Force -Path "$root\build", "$root\dist" | Out-Null

$verHeader = Get-Content "$root\src\version.h" -Raw
if ($verHeader -notmatch '#define\s+NE_LAUNCHER_VER_STR\s+"([^"]+)"') {
    throw "Could not parse NE_LAUNCHER_VER_STR from src/version.h"
}
$launcherVer = $Matches[1]
$setupExeName = "NoExcuseLauncher-Setup-v$launcherVer.exe"

Write-Host "=== [1/2] Compiling resources (icon + embedded UI + version info v$launcherVer) ==="
Push-Location "$root\src"
windres launcher.rc -O coff -o "$root\build\launcher_res.o"
if ($LASTEXITCODE -ne 0) { Pop-Location; throw "windres failed ($LASTEXITCODE)" }
Pop-Location

Write-Host "=== [2/2] Compiling standalone NoExcuseLauncher.exe ==="
g++ -std=c++17 -O2 -s -mwindows -municode -static -static-libgcc -static-libstdc++ `
    -Isrc src\launcher_main.cpp build\launcher_res.o `
    -lws2_32 -lwinhttp -lbcrypt -ldxgi -lversion -lole32 -lshell32 -lcomdlg32 -luuid -ldwmapi -lgdi32 -luser32 `
    -o dist\NoExcuseLauncher.exe
if ($LASTEXITCODE -ne 0) { throw "g++ failed ($LASTEXITCODE)" }

Copy-Item "$root\assets\noexcuse.ico" "$root\dist\noexcuse.ico" -Force
Copy-Item "$root\scripts\install_launcher.ps1", "$root\scripts\Install_NoExcuse_Launcher.bat" "$root\dist\" -Force

Write-Host "`n=== [3/4] Compiling setup resources (embedded launcher EXE + icon) ==="
Push-Location "$root\src"
windres setup.rc -O coff -o "$root\build\setup_res.o"
if ($LASTEXITCODE -ne 0) { Pop-Location; throw "windres setup.rc failed ($LASTEXITCODE)" }
Pop-Location

Write-Host "=== [4/4] Compiling standalone $setupExeName ==="
g++ -std=c++17 -O2 -s -mwindows -municode -static -static-libgcc -static-libstdc++ `
    -Isrc src\setup_main.cpp build\setup_res.o `
    -lole32 -luuid -lshell32 -lgdi32 -lcomctl32 -ldwmapi -ladvapi32 -luser32 `
    -o "dist\$setupExeName"
if ($LASTEXITCODE -ne 0) { throw "g++ setup failed ($LASTEXITCODE)" }

$objdump = Get-Command objdump.exe -ErrorAction SilentlyContinue
if ($objdump) {
    Write-Host "`n=== Auditing binary DLL imports ==="
    foreach ($binName in @("NoExcuseLauncher.exe", $setupExeName)) {
        $binPath = "$root\dist\$binName"
        $deps = (& $objdump.Source -p $binPath | Select-String "DLL Name:") -replace '^\s*DLL Name:\s*', '' | ForEach-Object { $_.Trim() }
        Write-Host ("  {0} -> {1}" -f $binName, ($deps -join ", "))
        foreach ($d in $deps) {
            if ($d -match "(?i)winpthread|libstdc|libgcc|msys-|cygwin") {
                throw "Forbidden MinGW runtime dependency in ${binName}: $d"
            }
        }
    }
    Write-Host "[AUDIT PASS] Zero MinGW/pthread runtime dependencies." -ForegroundColor Green
}

foreach ($binName in @("NoExcuseLauncher.exe", $setupExeName)) {
    $exe = Get-Item "$root\dist\$binName"
    $hash = (Get-FileHash $exe.FullName -Algorithm SHA256).Hash.ToLower()
    Write-Host ("`nBUILD OK: {0} ({1} B, SHA-256: {2})" -f $exe.FullName, $exe.Length, $hash) -ForegroundColor Cyan
}
