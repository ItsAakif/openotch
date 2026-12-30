# Builds the Openotch installer with Inno Setup 6.
# Requires ..\dist\Openotch.exe (the static-CRT release build).
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File installer\build-installer.ps1

$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$AppRoot = (Resolve-Path (Join-Path $ScriptDir '..')).Path
$IssPath = Join-Path $ScriptDir 'openotch.iss'
$ExePath = Join-Path $AppRoot 'dist\Openotch.exe'
$InstallerPath = Join-Path $AppRoot 'dist\Openotch-Setup-0.1.0.exe'

if (-not (Test-Path -PathType Leaf $ExePath)) {
    Write-Host ("ERROR: missing {0}. Build the release exe and copy it to dist\Openotch.exe first." -f $ExePath)
    exit 1
}

$candidates = @()
if ($env:INNO_SETUP) {
    if (Test-Path -PathType Container $env:INNO_SETUP) {
        $candidates += (Join-Path $env:INNO_SETUP 'ISCC.exe')
    } else {
        $candidates += $env:INNO_SETUP
    }
}
if ($env:LOCALAPPDATA) {
    $candidates += (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
}
$programFilesX86 = [Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
if ($programFilesX86) {
    $candidates += (Join-Path $programFilesX86 'Inno Setup 6\ISCC.exe')
}
if ($env:ProgramFiles) {
    $candidates += (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
}

$iscc = $null
foreach ($candidate in $candidates) {
    if ($candidate -and (Test-Path -PathType Leaf $candidate)) {
        $iscc = $candidate
        break
    }
}
if (-not $iscc) {
    Write-Host 'ERROR: ISCC.exe not found. Set INNO_SETUP to the full path of ISCC.exe.'
    exit 1
}

Write-Host ("Using ISCC: {0}" -f $iscc)
& $iscc /Qp $IssPath
if ($LASTEXITCODE -ne 0) {
    Write-Host ("ERROR: ISCC failed with exit code {0}." -f $LASTEXITCODE)
    exit $LASTEXITCODE
}

if (-not (Test-Path -PathType Leaf $InstallerPath)) {
    Write-Host ("ERROR: installer was not produced at {0}." -f $InstallerPath)
    exit 1
}

$file = Get-Item $InstallerPath
$sha = (Get-FileHash $InstallerPath -Algorithm SHA256).Hash
Write-Host ("Installer: {0}" -f $file.FullName)
Write-Host ("Size: {0} bytes ({1:N1} MB)" -f $file.Length, ($file.Length / 1MB))
Write-Host ("SHA-256: {0}" -f $sha)
exit 0
