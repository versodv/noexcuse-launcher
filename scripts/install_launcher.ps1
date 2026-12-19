param(
    [switch]$Uninstall,
    [switch]$NoLaunch
)

$ErrorActionPreference = "Stop"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\NoExcuse Launcher"
$ExeDest    = Join-Path $InstallDir "NoExcuseLauncher.exe"
$IcoDest    = Join-Path $InstallDir "noexcuse.ico"
$StartMenu  = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\NoExcuse Launcher.lnk"
$Desktop    = Join-Path ([Environment]::GetFolderPath("Desktop")) "NoExcuse Launcher.lnk"
$RegPath    = "HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\NoExcuseLauncher"

if ($Uninstall) {
    Write-Host "Uninstalling NoExcuse Launcher..." -ForegroundColor Yellow
    Get-Process -Name "NoExcuseLauncher" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
    Remove-Item $StartMenu, $Desktop -Force -ErrorAction SilentlyContinue
    Remove-Item $InstallDir -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item $RegPath -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "NoExcuse Launcher removed cleanly." -ForegroundColor Green
    exit 0
}

$SrcExe = Join-Path $PSScriptRoot "NoExcuseLauncher.exe"
$SrcIco = Join-Path $PSScriptRoot "noexcuse.ico"
if (!(Test-Path $SrcExe)) {
    $SrcExe = Join-Path (Split-Path -Parent $PSScriptRoot) "dist\NoExcuseLauncher.exe"
    $SrcIco = Join-Path (Split-Path -Parent $PSScriptRoot) "dist\noexcuse.ico"
}
if (!(Test-Path $SrcExe)) { throw "NoExcuseLauncher.exe not found!" }

Write-Host "Installing NoExcuse Launcher to: $InstallDir" -ForegroundColor Cyan
Get-Process -Name "NoExcuseLauncher" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $SrcExe $ExeDest -Force
if (Test-Path $SrcIco) { Copy-Item $SrcIco $IcoDest -Force }
Copy-Item $MyInvocation.MyCommand.Path (Join-Path $InstallDir "uninstall.ps1") -Force

# Create Desktop & Start Menu shortcuts
$ws = New-Object -ComObject WScript.Shell
foreach ($lnkPath in @($StartMenu, $Desktop)) {
    $sc = $ws.CreateShortcut($lnkPath)
    $sc.TargetPath = $ExeDest
    $sc.WorkingDirectory = $InstallDir
    $sc.IconLocation = "$ExeDest,0"
    $sc.Description = "NoExcuse Launcher - Unified Manager for NoExcuse-FG & NoExcuse-SR"
    $sc.Save()
}

# Register in Windows Apps & Features (HKCU - no admin required)
$DisplayVer = "1.0.0"
$VerHeaderPath = Join-Path (Split-Path -Parent $PSScriptRoot) "src\version.h"
if (Test-Path $VerHeaderPath) {
    $vh = Get-Content $VerHeaderPath -Raw
    if ($vh -match '#define\s+NE_LAUNCHER_VER_STR\s+"([^"]+)"') { $DisplayVer = $Matches[1] }
} else {
    $pv = (Get-Item $ExeDest).VersionInfo.ProductVersion
    if ($pv) { $DisplayVer = $pv.Trim() }
}
$szKb = [int][Math]::Ceiling((Get-Item $ExeDest).Length / 1024)
New-Item -Path $RegPath -Force | Out-Null
Set-ItemProperty -Path $RegPath -Name "DisplayName"      -Value "NoExcuse Launcher"
Set-ItemProperty -Path $RegPath -Name "DisplayVersion"   -Value $DisplayVer
Set-ItemProperty -Path $RegPath -Name "Publisher"        -Value "versodv"
Set-ItemProperty -Path $RegPath -Name "DisplayIcon"      -Value "$ExeDest,0"
Set-ItemProperty -Path $RegPath -Name "InstallLocation"  -Value $InstallDir
Set-ItemProperty -Path $RegPath -Name "UninstallString"  -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$InstallDir\uninstall.ps1`" -Uninstall"
Set-ItemProperty -Path $RegPath -Name "NoModify"         -Value 1 -Type DWord
Set-ItemProperty -Path $RegPath -Name "NoRepair"         -Value 1 -Type DWord
Set-ItemProperty -Path $RegPath -Name "EstimatedSize"    -Value $szKb -Type DWord

Write-Host "[OK] Installed! Shortcuts created on Desktop and Start Menu." -ForegroundColor Green
if (!$NoLaunch) {
    Start-Process -FilePath $ExeDest -WorkingDirectory $InstallDir
}
