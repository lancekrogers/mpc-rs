# Installs mpc-rs for the signed-in person: %LOCALAPPDATA%\Programs\mpc-rs and a Start menu entry.
# The latest release, or with -Build this checkout.
param([switch]$Build, [switch]$Remove)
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

if ($Build) {
    Set-Location (Split-Path $PSScriptRoot)
    cargo build --release -p mpc-app
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
    $made = Join-Path $target 'release\mpc-rs.exe'
} else {
    $from = $env:MPC_RS_DOWNLOADS
    if (-not $from) { $from = 'https://github.com/lancekrogers/mpc-rs/releases/latest/download' }
    $file = 'mpc-rs-windows.zip'
    $work = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory $work | Out-Null
    Write-Host "Downloading $file"
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $web = New-Object Net.WebClient
        $web.DownloadFile("$from/$file", "$work\$file")
        $web.DownloadFile("$from/SHA256SUMS", "$work\SHA256SUMS")
    } catch {
        Write-Host 'The download failed. To build it here instead: just install windows --build'
        exit 1
    }
    $got = (Get-FileHash "$work\$file" -Algorithm SHA256).Hash
    if (-not (Select-String -Quiet -Path "$work\SHA256SUMS" -Pattern "^$got  $([regex]::Escape($file))$")) {
        Write-Host "$file is not the file that was released; nothing was installed."
        exit 1
    }
    Expand-Archive "$work\$file" "$work\new"
    $made = "$work\new\mpc-rs.exe"
}
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $made $exe -Force
if (-not $Build) { Remove-Item -Recurse -LiteralPath $work }
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$s.TargetPath = $exe
$s.WorkingDirectory = $dir
$s.Description = 'Pad sampler with a touch interface'
$s.Save()
Write-Host 'mpc-rs is in the Start menu.'
