# Arma y firma el paquete del clic derecho para el menú corto de Windows 11.
# Lo llama construir.ps1; deja en target\menu-windows11:
#   FlashFind-menu.msix   el paquete firmado
#   flashfind-menu.cer    el certificado público que el instalador confía
# Devuelve la huella del certificado (el desinstalador la usa para quitarlo).
#
# La firma es propia: el certificado se crea una vez en el almacén del
# usuario que construye (CurrentUser\My) y su clave nunca sale de ahí.
#
# Desarrollado por Ing. Víctor Maldonado.

param(
    [Parameter(Mandatory)] [string] $Raiz,
    [Parameter(Mandatory)] [string] $Version
)

$ErrorActionPreference = 'Stop'
$sujeto = 'CN=FlashFind'

function Find-Herramienta([string] $nombre) {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $hallada = Get-ChildItem $kits -Recurse -Filter $nombre -ErrorAction SilentlyContinue |
        Where-Object { $_.Directory.Name -eq 'x64' } |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $hallada) { throw "No se encontró $nombre (SDK de Windows 10/11)." }
    $hallada.FullName
}

function Get-Firma {
    $vigente = Get-ChildItem Cert:\CurrentUser\My |
        Where-Object { $_.Subject -eq $sujeto -and $_.NotAfter -gt (Get-Date).AddDays(30) -and $_.HasPrivateKey } |
        Sort-Object NotAfter -Descending | Select-Object -First 1
    if ($vigente) { return $vigente }
    New-SelfSignedCertificate -Type Custom -Subject $sujeto -KeyUsage DigitalSignature `
        -FriendlyName 'FlashFind (firma del menú)' -CertStoreLocation Cert:\CurrentUser\My `
        -NotAfter (Get-Date).AddYears(5) `
        -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
}

$salida = Join-Path $Raiz 'target\menu-windows11'
$contenido = Join-Path $salida 'contenido'
Remove-Item $salida -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $contenido | Out-Null

$plantilla = Get-Content -Raw -Encoding utf8 (Join-Path $PSScriptRoot 'menu-windows11\AppxManifest.xml')
$manifiesto = $plantilla.Replace('{VERSION}', "$Version.0")
[IO.File]::WriteAllText((Join-Path $contenido 'AppxManifest.xml'), $manifiesto, [Text.UTF8Encoding]::new($false))
Copy-Item (Join-Path $Raiz 'recursos\icono\flashfind-instalador.png') (Join-Path $contenido 'logo.png')

$paquete = Join-Path $salida 'FlashFind-menu.msix'
& (Find-Herramienta 'makeappx.exe') pack /o /nv /d $contenido /p $paquete | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makeappx no pudo armar el paquete del menú.' }

$firma = Get-Firma
& (Find-Herramienta 'signtool.exe') sign /q /fd SHA256 /sha1 $firma.Thumbprint /s My $paquete
if ($LASTEXITCODE -ne 0) { throw 'signtool no pudo firmar el paquete del menú.' }

Export-Certificate -Cert $firma -FilePath (Join-Path $salida 'flashfind-menu.cer') | Out-Null
$firma.Thumbprint
