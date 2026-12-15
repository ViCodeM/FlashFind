# Registra o quita el clic derecho de FlashFind en el menú corto de Windows 11.
# Lo corre el instalador como el usuario; queda en <FlashFind>\menu\menu.ps1.
#
#   menu.ps1 registrar   quita el anterior (si hay) y registra el paquete
#   menu.ps1 quitar      quita el paquete
#
# El menú clásico (registro) lo pone siempre el instalador. Solo si Windows
# acepta el paquete se quitan sus entradas de archivos y carpetas, para que no
# salgan dos; si no lo acepta, se quedan y el motivo va a
# %LOCALAPPDATA%\FlashFind\menu.log.
#
# Desarrollado por Ing. Víctor Maldonado.

param(
    [Parameter(Mandatory)] [ValidateSet('registrar', 'quitar')] [string] $Accion
)

$ErrorActionPreference = 'Stop'
$nombre = 'FlashFind.MenuExplorador'
$carpeta = Split-Path -Parent $PSScriptRoot
$biblioteca = Join-Path $carpeta 'flashfind_menu.dll'
$bitacora = Join-Path $env:LOCALAPPDATA 'FlashFind\menu.log'
$clasicas = @(
    'HKCU:\Software\Classes\Directory\shell\FlashFind',
    'HKCU:\Software\Classes\Directory\Background\shell\FlashFind',
    'HKCU:\Software\Classes\*\shell\FlashFind'
)

function Write-Bitacora([string] $texto) {
    New-Item -ItemType Directory -Force (Split-Path $bitacora) | Out-Null
    "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')  $texto" | Add-Content -Encoding utf8 $bitacora
}

# El Explorador carga la biblioteca en un dllhost aparte; se suelta para
# poder reemplazarla. Solo los que la tienen cargada.
function Stop-Anfitrion {
    Get-Process dllhost -ErrorAction SilentlyContinue |
        Where-Object { try { $_.Modules.FileName -contains $biblioteca } catch { $false } } |
        Stop-Process -Force -ErrorAction SilentlyContinue
}

function Remove-Clasicas {
    foreach ($llave in $clasicas) {
        # LiteralPath: el «*» es la clase de todos los archivos, no un comodín.
        if (Test-Path -LiteralPath $llave) { Remove-Item -LiteralPath $llave -Recurse -Force }
    }
}

try {
    Stop-Anfitrion
    Get-AppxPackage -Name $nombre | Remove-AppxPackage
    if ($Accion -eq 'quitar') { exit 0 }

    Add-AppxPackage -Path (Join-Path $PSScriptRoot 'FlashFind-menu.msix') -ExternalLocation $carpeta
    $paquete = Get-AppxPackage -Name $nombre
    if (-not $paquete -or $paquete.Status -ne 'Ok') { throw "El paquete quedó en estado '$($paquete.Status)'." }
    Remove-Clasicas
    Write-Bitacora "Menú corto registrado ($($paquete.Version)); el clásico de archivos y carpetas se quitó."
}
catch {
    Write-Bitacora "No se pudo $Accion el menú corto; queda el clásico. $($_.Exception.Message)"
    exit 1
}
