# Registra o quita el clic derecho de FlashFind en el menú corto de Windows 11.
# Lo corre el instalador; queda en <FlashFind>\menu\menu.ps1.
#
#   menu.ps1 registrar   quita el anterior (si hay) y registra el paquete
#   menu.ps1 quitar      quita el paquete
#
# Desarrollado por Ing. Víctor Maldonado.

param(
    [Parameter(Mandatory)] [ValidateSet('registrar', 'quitar')] [string] $Accion
)

$ErrorActionPreference = 'Stop'
$nombre = 'FlashFind.MenuExplorador'
$carpeta = Split-Path -Parent $PSScriptRoot
$biblioteca = Join-Path $carpeta 'flashfind_menu.dll'

# El Explorador carga la biblioteca en un dllhost aparte; se suelta para
# poder reemplazarla. Solo los que la tienen cargada.
Get-Process dllhost -ErrorAction SilentlyContinue |
    Where-Object { try { $_.Modules.FileName -contains $biblioteca } catch { $false } } |
    Stop-Process -Force -ErrorAction SilentlyContinue

Get-AppxPackage -Name $nombre | Remove-AppxPackage

if ($Accion -eq 'registrar') {
    Add-AppxPackage -Path (Join-Path $PSScriptRoot 'FlashFind-menu.msix') -ExternalLocation $carpeta
}
