# Construye el instalador de FlashFind para Windows:
#   1. compila en release la barra, el servicio y la línea de comandos;
#      también el clic derecho de Windows 11 y arma su paquete firmado
#      (paquete-menu.ps1);
#   2. lee la versión del Cargo.toml;
#   3. baja mpv (el reproductor de los videos, trae ffmpeg) a target\mpv si
#      no está, y revisa su huella;
#   4. compila instalador\flashfind.iss con Inno Setup.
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

    # mpv: una compilación fija, revisada por su huella SHA-256. Se baja una
    # vez; para cambiarla, cambiar las tres líneas y borrar target\mpv.
    $mpvVersion = '20261210'
    $mpvArchivo = 'mpv-x86_64-20261210-git-afd386480c.7z'
    $mpvHuella = 'F91B579ECBBF620C7DCD4DE100E5A79589FB5EA224E9D2E95C78C792D5EEA63A'
    $mpv = Join-Path $raiz 'target\mpv'
    if (-not (Test-Path (Join-Path $mpv 'mpv.exe'))) {
        $descarga = Join-Path $raiz 'target\mpv-descarga'
        New-Item -ItemType Directory -Force $descarga | Out-Null
        gh release download $mpvVersion -R shinchiro/mpv-winbuild-cmake -p $mpvArchivo -D $descarga --clobber
        if ($LASTEXITCODE -ne 0) { throw 'No se pudo bajar mpv.' }
        $paquete = Join-Path $descarga $mpvArchivo
        if ((Get-FileHash -Algorithm SHA256 $paquete).Hash -ne $mpvHuella) { throw 'La huella de mpv no coincide.' }
        $siete = (Get-Command 7z.exe -ErrorAction SilentlyContinue).Source
        if (-not $siete) { throw 'Hace falta 7-Zip (7z.exe) para abrir el paquete de mpv.' }
        & $siete x -y "-o$mpv" $paquete mpv.exe mpv\fonts.conf | Out-Null
        if ($LASTEXITCODE -ne 0) { throw 'No se pudo abrir el paquete de mpv.' }
        Remove-Item -Recurse -Force $descarga
    }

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
