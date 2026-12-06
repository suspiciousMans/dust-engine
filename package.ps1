<#
.SYNOPSIS
    Builds a game in release mode and assembles a distributable folder under dist/<game>/.

.EXAMPLE
    .\package.ps1 -Game sandbox
    .\package.ps1 -Game phosphor -Zip   # also writes dist\phosphor.zip
#>
param(
    [Parameter(Mandatory = $true)][string]$Game,
    [switch]$Zip
)

$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$gameDir = Join-Path $root "games\$Game"

if (-not (Test-Path $gameDir)) {
    Write-Error "No such game: games\$Game"
    exit 1
}

Write-Host "Building '$Game' in release mode..." -ForegroundColor Cyan
& cargo build --release -p $Game
if ($LASTEXITCODE -ne 0) {
    Write-Error "cargo build failed"
    exit $LASTEXITCODE
}

$exePath = Join-Path $root "target\release\$Game.exe"
if (-not (Test-Path $exePath)) {
    Write-Error "Expected build output not found: $exePath"
    exit 1
}

$distDir = Join-Path $root "dist\$Game"
if (Test-Path $distDir) {
    Remove-Item -Recurse -Force $distDir
}
New-Item -ItemType Directory -Path $distDir | Out-Null

Copy-Item $exePath $distDir

# Every folder a game's asset root can hold, except "saves" — checkpoints
# are pure runtime state (re-created empty on first launch, see
# Sandbox::init), so shipping the dev's own checkpoint.ron would just hand
# players a stale position instead of a fresh game.
foreach ($folder in @("assets", "profiles", "levels", "rigs", "classes", "scripts", "sfx", "music")) {
    $src = Join-Path $gameDir $folder
    if (Test-Path $src) {
        Copy-Item $src (Join-Path $distDir $folder) -Recurse
    }
}

# Script build caches (.ox-build) are machine-specific; the game rebuilds its
# Oxidized scripts on first run (needs oxidized + rustc, see docs/SCRIPTING-OXIDIZED.md section 7).
Get-ChildItem $distDir -Recurse -Directory -Filter ".ox-build" -Force | Remove-Item -Recurse -Force

Write-Host "Packaged to $distDir" -ForegroundColor Green
Get-ChildItem $distDir -Recurse | Select-Object -ExpandProperty FullName | ForEach-Object {
    Write-Host "  $($_.Substring($distDir.Length + 1))"
}

if ($Zip) {
    $zipPath = Join-Path $root "dist\$Game.zip"
    if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
    # Folder is included so the archive unpacks to <game>\.
    Compress-Archive -Path $distDir -DestinationPath $zipPath
    Write-Host "Zipped to $zipPath" -ForegroundColor Green
}
