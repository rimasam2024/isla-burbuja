# Compila la APK release firmada de Isla Burbuja y la instala en el móvil conectado.
# Uso:  .\tools\instalar-android.ps1            (compila, copia a dist\ e instala si hay móvil)
#       .\tools\instalar-android.ps1 -SoloApk   (solo compila y deja dist\IslaBurbuja.apk)
param([switch]$SoloApk)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$android = Join-Path $root 'isla-android'
$props = Join-Path $android 'keystore.properties'
$jks = Join-Path $android 'isla-release.jks'

# 1. Clave de firma propia (se crea una sola vez; guárdala: sin ella no se puede actualizar la app).
if (-not (Test-Path $props)) {
    $keytool = if ($env:JAVA_HOME) { Join-Path $env:JAVA_HOME 'bin\keytool.exe' } else { 'keytool' }
    $pass = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | ForEach-Object { [char]$_ })
    & $keytool -genkeypair -v -keystore $jks -alias isla -keyalg RSA -keysize 2048 -validity 10000 `
        -storepass $pass -keypass $pass -dname 'CN=Isla Burbuja'
    if ($LASTEXITCODE -ne 0) { throw 'No se pudo crear la clave (¿JAVA_HOME apunta a un JDK?).' }
    "storeFile=isla-release.jks`nstorePassword=$pass`nkeyAlias=isla`nkeyPassword=$pass" | Set-Content $props -Encoding ascii
    Write-Host "Clave creada: $jks (haz copia de este archivo y de keystore.properties)."
}

# 2. Compilar.
Push-Location $android
try { & .\gradlew.bat assembleRelease --console=plain; if ($LASTEXITCODE -ne 0) { throw 'Falló la compilación.' } } finally { Pop-Location }
$apk = Join-Path $android 'app\build\outputs\apk\release\app-release.apk'
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item $apk (Join-Path $dist 'IslaBurbuja.apk') -Force
Write-Host "APK lista: $dist\IslaBurbuja.apk"
if ($SoloApk) { return }

# 3. Instalar por adb (cable con depuración USB, o Wi-Fi tras 'adb pair' / 'adb connect').
if (-not (Get-Command adb -ErrorAction SilentlyContinue)) { Write-Host 'adb no está en el PATH: pasa dist\IslaBurbuja.apk al móvil y ábrelo.'; return }
$devices = (& adb devices) | Select-Object -Skip 1 | Where-Object { $_ -match '\sdevice$' }
if (-not $devices) { Write-Host 'No hay móvil conectado: pasa dist\IslaBurbuja.apk al móvil y ábrelo.'; return }
& adb install -r (Join-Path $dist 'IslaBurbuja.apk')
if ($LASTEXITCODE -ne 0) {
    Write-Host 'Si falló por firma distinta (la app instalada es de depuración), desinstálala una vez: adb uninstall com.islaburbuja.android (se pierden sus ajustes) y vuelve a ejecutar.'
}
