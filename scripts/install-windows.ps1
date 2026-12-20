# Installs mpc-rs for the signed-in person: %LOCALAPPDATA%\Programs\mpc-rs and a Start menu entry.
param([switch]$Remove)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\mpc-rs'
$exe = Join-Path $dir 'mpc-rs.exe'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'mpc-rs.lnk'

if (Get-Process mpc-rs -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
    Write-Host 'mpc-rs is open: close it, then run this again.'
    exit 1
}
if ($Remove) {
    foreach ($f in $link, $exe) { if (Test-Path $f) { Remove-Item $f } }
    if ((Test-Path $dir) -and -not (Get-ChildItem $dir)) { Remove-Item $dir }
    Write-Host "Removed. Your projects and settings are still in $env:APPDATA\mpc-rs."
    exit 0
}

Set-Location (Split-Path $PSScriptRoot)
cargo build --release -p mpc-app
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item (Join-Path $target 'release\mpc-rs.exe') $exe -Force
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$s.TargetPath = $exe
$s.WorkingDirectory = $dir
$s.Description = 'Pad sampler with a touch interface'
$s.Save()
Write-Host 'mpc-rs is in the Start menu.'
