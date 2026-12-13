# Genera el instalador de Windows de Isla Burbuja y lo ejecuta.
# Uso:  .\tools\instalar-pc.ps1             (compila, deja dist\IslaBurbuja-Setup.exe y lo instala)
#       .\tools\instalar-pc.ps1 -SoloExe   (solo compila el instalador)
# El instalador es por usuario (sin administrador), crea acceso directo y la app
# se registra sola para iniciarse con Windows la primera vez que se abre.
param([switch]$SoloExe)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$desktop = Join-Path $root 'isla-desktop'
Push-Location $desktop
try {
    if (-not (Test-Path 'node_modules')) { npm install; if ($LASTEXITCODE -ne 0) { throw 'Falló npm install.' } }
    npm run tauri -- build --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw 'Falló la compilación del instalador.' }
} finally { Pop-Location }
$setup = Get-ChildItem -Path $root -Recurse -Filter '*-setup.exe' -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match 'bundle\\nsis' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $setup) { throw 'No se encontró el instalador generado.' }
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$dest = Join-Path $dist 'IslaBurbuja-Setup.exe'
Copy-Item $setup.FullName $dest -Force
Write-Host "Instalador listo: $dest"
if (-not $SoloExe) { Start-Process $dest }
