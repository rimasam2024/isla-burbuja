param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [string]$PackageName = "IslaBurbuja.Desktop",
    [string]$OutputDirectory = "$PSScriptRoot\dist"
)

$ErrorActionPreference = "Stop"
$exePath = (Resolve-Path -LiteralPath $Executable).Path
$workDirectory = Join-Path $OutputDirectory "package"
$manifest = Join-Path $PSScriptRoot "AppxManifest.xml"
$iconDirectory = Join-Path $PSScriptRoot "../../src-tauri/icons"
$makeappx = (Get-Command makeappx.exe -ErrorAction Stop).Source
$signtool = (Get-Command signtool.exe -ErrorAction Stop).Source

New-Item -ItemType Directory -Force -Path $OutputDirectory, $workDirectory | Out-Null
Copy-Item -LiteralPath $manifest -Destination (Join-Path $workDirectory "AppxManifest.xml") -Force
$externalLocation = [Security.SecurityElement]::Escape((Split-Path -Parent $exePath))
$executableName = [Security.SecurityElement]::Escape((Split-Path -Leaf $exePath))
$packagedManifest = Join-Path $workDirectory "AppxManifest.xml"
$manifestContent = Get-Content -LiteralPath $packagedManifest -Raw
$manifestContent = $manifestContent.Replace("__EXTERNAL_LOCATION__", $externalLocation)
$manifestContent.Replace("__EXECUTABLE_NAME__", $executableName) | Set-Content -LiteralPath $packagedManifest -Encoding UTF8
New-Item -ItemType Directory -Force -Path (Join-Path $workDirectory "Assets") | Out-Null
foreach ($asset in @("StoreLogo.png", "Square150x150Logo.png", "Square44x44Logo.png")) {
    Copy-Item -LiteralPath (Join-Path $iconDirectory $asset) -Destination (Join-Path $workDirectory "Assets\$asset") -Force
}

$packagePath = Join-Path $OutputDirectory "$PackageName.msix"
& $makeappx pack /d $workDirectory /p $packagePath /nv
if ($LASTEXITCODE -ne 0) { throw "makeappx terminó con código $LASTEXITCODE" }

$certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=IslaBurbuja" -CertStoreLocation "Cert:\CurrentUser\My" -KeyUsage DigitalSignature -FriendlyName "Isla Burbuja sparse package"
$pfxPath = Join-Path $OutputDirectory "IslaBurbuja-signing.pfx"
$password = Read-Host "Contraseña temporal del PFX" -AsSecureString
Export-PfxCertificate -Cert $certificate -FilePath $pfxPath -Password $password | Out-Null
$passwordPointer = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($password)
try {
    $plainPassword = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($passwordPointer)
    & $signtool sign /fd SHA256 /f $pfxPath /p $plainPassword $packagePath
} finally {
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($passwordPointer)
    $plainPassword = $null
}
if ($LASTEXITCODE -ne 0) { throw "signtool terminó con código $LASTEXITCODE" }

$certificatePath = Join-Path $OutputDirectory "IslaBurbuja.cer"
Export-Certificate -Cert $certificate -FilePath $certificatePath -Force | Out-Null
Import-Certificate -FilePath $certificatePath -CertStoreLocation "Cert:\CurrentUser\TrustedPeople" | Out-Null
Add-AppxPackage -Path $packagePath -ExternalLocation (Split-Path -Parent $exePath)
