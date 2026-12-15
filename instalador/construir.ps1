# Construye el instalador de FlashFind para Windows:
#   1. compila en release la barra, el servicio y la línea de comandos;
#      también el clic derecho de Windows 11 y arma su paquete firmado
#      (paquete-menu.ps1);
#   2. lee la versión del Cargo.toml;
#   3. compila instalador\flashfind.iss con Inno Setup.
# Queda en target\instalador\FlashFind-<versión>-instalar.exe.
#
# Uso (desde cualquier carpeta): powershell -File instalador\construir.ps1
#
# Desarrollado por Ing. Víctor Maldonado.

$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot

Push-Location $raiz
try {
    cargo build --release -p flashfind-ventana -p flashfind-servicio -p flashfind-cli -p flashfind-menu
    if ($LASTEXITCODE -ne 0) { throw 'No compiló el programa.' }

    # La primera línea «version = "x.y.z"» es la de [workspace.package].
    $cargo = Get-Content -Raw (Join-Path $raiz 'Cargo.toml')
    $hallada = [regex]::Match($cargo, '(?m)^version = "([0-9.]+)"')
    if (-not $hallada.Success) { throw 'No se encontró la versión en Cargo.toml.' }
    $version = $hallada.Groups[1].Value

    $huella = & (Join-Path $PSScriptRoot 'paquete-menu.ps1') -Raiz $raiz -Version $version

    $iscc = @(
        (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 7\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 7\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 7\ISCC.exe')
    ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if (-not $iscc) { throw 'No se encontró Inno Setup 7 (ISCC.exe).' }

    & $iscc "/DVersion=$version" "/DHuella=$huella"(Join-Path $PSScriptRoot 'flashfind.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup no pudo armar el instalador.' }
    Get-Item (Join-Path $raiz "target\instalador\FlashFind-$version-instalar.exe")
}
finally {
    Pop-Location
}
