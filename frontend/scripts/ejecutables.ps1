# Compila los ejecutables de amaSon, que hablan con el servidor real en la red local (ADR-0014,
# ADR-0016; PROVISIONAL por PI-72), y los deja en <repo>\ejecutables.
# Uso, desde frontend\:  npm run ejecutables                los tres
#                        npm run ejecutables -- escritorio  solo uno: escritorio, web o android
#
# Se compilan en el equipo del servidor: dejan dentro su nombre y su IP (public\conexion.local.json,
# fuera del repositorio), para que las apps lo encuentren al momento.
#
# El de escritorio es un instalador de Windows (NSIS, por usuario, sin pedir administrador) que se
# actualiza solo desde el servidor de la red local (ADR-0019) y lleva dentro el propio servidor
# (backend, compilado en release), que la app arranca en el equipo marcado como servidor
# (ADR-0021). Va firmado con la clave de este equipo y, salvo con -SinPublicar, se deja tambien en
# el directorio de actualizaciones del servidor (backend\datos\actualizaciones), de donde lo cogen
# las apps al abrirse.
# La web (la misma que va dentro del instalador) se publica tambien en el servidor, que la sirve
# en http://<servidor>:8080 (ADR-0025).
#   -SinPublicar  no lo deja en el servidor (ni el instalador ni la web)
#   -SoloPublicar no lo copia a <repo>\ejecutables (para publicar una version nueva en el servidor
#                 sin cambiar ficheros del repositorio)
param(
    [ValidateSet('todos', 'escritorio', 'web', 'android')][string]$Cual = 'todos',
    [switch]$SinPublicar,
    [switch]$SoloPublicar
)

$ErrorActionPreference = 'Stop'
$front = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $front -Parent
$salida = Join-Path $repo 'ejecutables'
$tauriConfig = @('--config', 'src-tauri\tauri.conectado.conf.json')
# Sin la pregunta de analitica de Angular: la contestaria escribiendo en angular.json y dejaria
# el clon con cambios.
$env:NG_CLI_ANALYTICS = 'false'
$env:Path = "$HOME\.cargo\bin;$env:Path"

# Ojo en las funciones que devuelven algo: lo que escribe el paso sale por la salida de la
# funcion. Ahi hay que mandarlo a la pantalla con | Out-Host.
function Invoke-Paso([scriptblock]$Paso) {
    & $Paso
    if ($LASTEXITCODE -ne 0) { throw "Ha fallado: $Paso" }
}
function Copy-Salida([string]$Origen, [string]$Carpeta, [string]$Nombre) {
    if ($SoloPublicar) { return }
    $destino = New-Item -ItemType Directory -Force (Join-Path $salida $Carpeta)
    Copy-Item $Origen (Join-Path $destino $Nombre) -Force
}

# Clave con la que se firman las actualizaciones (ADR-0019). Se crea la primera vez, sin
# contrasena, en la carpeta del usuario: NUNCA va al repositorio. La publica va dentro de la app,
# que solo instala lo que este firmado con esta clave. Si se pierde, hay que reinstalar la app a
# mano en cada equipo con el instalador nuevo.
function Get-ClaveFirma {
    $carpeta = New-Item -ItemType Directory -Force (Join-Path $HOME '.amason')
    $clave = Join-Path $carpeta.FullName 'actualizador.key'
    # Sin la publica la pareja no sirve (por ejemplo, si se corto al crearla): se crea de nuevo.
    if (-not (Test-Path $clave) -or -not (Test-Path "$clave.pub")) {
        Write-Host "Creando la clave de firma de las actualizaciones en $clave (no la subas a ningun sitio)."
        # Lo que escribe npm va a la pantalla y no a la salida de la funcion: si no, la funcion
        # devolveria esas lineas junto con la ruta de la clave.
        Invoke-Paso { npm.cmd run tauri -- signer generate --ci --force -w $clave } | Out-Host
    }
    return $clave
}

# Version SemVer que crece con main: 0.1.<numero de commits>. El actualizador solo instala una
# version mayor que la que hay.
function Get-Version {
    $n = (& git -C $repo rev-list --count HEAD).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $n) { throw 'No se puede contar los commits (git).' }
    return "0.1.$n"
}

# Directorio de actualizaciones del servidor (AMASON_ACTUALIZACIONES_DIRECTORIO del .env, o
# backend\datos\actualizaciones).
function Get-DirActualizaciones {
    $backend = Join-Path $repo 'backend'
    $dir = 'datos\actualizaciones'
    $fichEnv = Join-Path $backend '.env'
    if (Test-Path $fichEnv) {
        foreach ($linea in Get-Content $fichEnv) {
            if ($linea -match '^\s*AMASON_ACTUALIZACIONES_DIRECTORIO\s*=\s*(.*?)\s*(#.*)?$') { $dir = $Matches[1].Trim('"', "'") }
        }
    }
    if (-not [IO.Path]::IsPathRooted($dir)) { $dir = Join-Path $backend $dir }
    return $dir
}

# Deja la web conectada (dist\conectado\browser) en la carpeta web del directorio de
# actualizaciones, de donde la sirve el servidor en http://<servidor>:8080 (ADR-0025). Se copia
# aparte y se cambia de nombre al final, para que el servidor no sirva nunca una web a medias.
function Publicar-Web {
    $origen = Join-Path $front 'dist\conectado\browser'
    if (-not (Test-Path (Join-Path $origen 'index.html'))) { throw "No esta compilada la web en $origen." }
    $dir = New-Item -ItemType Directory -Force (Get-DirActualizaciones)
    $web = Join-Path $dir.FullName 'web'
    $nueva = Join-Path $dir.FullName 'web.nueva'
    $vieja = Join-Path $dir.FullName 'web.anterior'
    foreach ($d in $nueva, $vieja) { if (Test-Path $d) { Remove-Item $d -Recurse -Force } }
    Copy-Item $origen $nueva -Recurse -Force
    if (Test-Path $web) { Rename-Item $web 'web.anterior' }
    Rename-Item $nueva 'web'
    if (Test-Path $vieja) { Remove-Item $vieja -Recurse -Force }
    Write-Host "Publicada la web en ${web}: se abre en el navegador en http://<servidor>:8080."
}

# Deja el instalador firmado y actual.json en el directorio de actualizaciones del servidor.
function Publicar-Escritorio([string]$Instalador, [string]$Version) {
    $dir = Get-DirActualizaciones
    $destino = New-Item -ItemType Directory -Force (Join-Path $dir 'escritorio')
    $nombre = Split-Path $Instalador -Leaf
    Copy-Item $Instalador (Join-Path $destino $nombre) -Force
    $actual = [ordered]@{
        version    = $Version
        commit     = (& git -C $repo rev-parse --short HEAD).Trim()
        fecha      = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
        instalador = $nombre
        firma      = (Get-Content "$Instalador.sig" -Raw).Trim()
    } | ConvertTo-Json
    # actual.json se escribe al final y de una vez: el servidor nunca ve uno a medias.
    $tmp = Join-Path $destino 'actual.json.tmp'
    [IO.File]::WriteAllText($tmp, $actual, (New-Object Text.UTF8Encoding $false))
    Move-Item $tmp (Join-Path $destino 'actual.json') -Force
    # Se quedan los tres ultimos instaladores; los anteriores ya no los pide nadie.
    Get-ChildItem $destino -Filter '*-setup.exe' | Sort-Object LastWriteTime -Descending |
        Select-Object -Skip 3 | Remove-Item -Force
    Write-Host "Publicada la version $Version en ${destino}: las apps se actualizan al abrirse."
}

# Escribe public\conexion.local.json con el nombre y las IP de este equipo (el del servidor), que
# la app prueba antes de recorrer la red. Si no responden (otra red, IP nueva), la de escritorio y
# la de Android lo buscan solas en la red en la que esten.
function Write-Conexion {
    $puerto = '8080'
    $fichEnv = Join-Path $repo 'backend\.env'
    if (Test-Path $fichEnv) {
        foreach ($linea in Get-Content $fichEnv) {
            if ($linea -match '^\s*AMASON_DIRECCION\s*=\s*(.*?)\s*(#.*)?$') { $puerto = ($Matches[1].Trim('"', "'") -split ':')[-1] }
        }
    }
    $nombre = $env:COMPUTERNAME.ToLower()
    # Solo las conexiones de verdad (cable o wifi con puerta de enlace): fuera VirtualBox, Hyper-V,
    # Tailscale y demas adaptadores virtuales, que la app probaria en balde.
    $ips = @(Get-NetIPConfiguration -ErrorAction SilentlyContinue |
        Where-Object { $_.IPv4DefaultGateway -and $_.NetAdapter.Status -eq 'Up' } |
        ForEach-Object { $_.IPv4Address } |
        Where-Object { $_.IPAddress -notmatch '^(127\.|169\.254\.)' } |
        Sort-Object InterfaceMetric | Select-Object -ExpandProperty IPAddress)
    # El nombre con .local lo anuncia Windows en la red (mDNS): lo encuentran aunque cambie la IP.
    $servidores = @("http://${nombre}.local:$puerto", "http://${nombre}:$puerto") + @($ips | ForEach-Object { "http://${_}:$puerto" })
    $json = @{ servidores = $servidores } | ConvertTo-Json
    [IO.File]::WriteAllText((Join-Path $front 'public\conexion.local.json'), $json, (New-Object Text.UTF8Encoding $false))
    Write-Host "Direcciones del servidor dentro de la app: $($servidores -join ', ')"
}

# Compila el servidor (backend, release) y lo deja donde Tauri lo mete en el instalador
# (src-tauri\binaries, fuera del repositorio). Devuelve la ruta sin el triple, para externalBin.
function Build-Servidor {
    Invoke-Paso { cargo build --release -p servidor --manifest-path (Join-Path $repo 'backend\Cargo.toml') } | Out-Host
    $triple = ((& rustc -vV) | Where-Object { $_ -like 'host:*' }) -replace '^host:\s*', ''
    if (-not $triple) { throw 'No se sabe la plataforma de Rust (rustc -vV).' }
    $carpeta = New-Item -ItemType Directory -Force (Join-Path $front 'src-tauri\binaries')
    Copy-Item (Join-Path $repo 'backend\target\release\amason.exe') (Join-Path $carpeta "amason-servidor-$triple.exe") -Force
    return (Join-Path $carpeta.FullName 'amason-servidor')
}

Push-Location $front
try {
    Write-Conexion
    if ($Cual -in 'todos', 'escritorio') {
        # Instalador NSIS con el actualizador (ADR-0019): version, clave publica y permiso para
        # descargar por HTTP del servidor de la red local (la firma es la que protege). Lleva
        # dentro el servidor (ADR-0021).
        $version = Get-Version
        $clave = Get-ClaveFirma
        $servidorBin = Build-Servidor
        $env:TAURI_SIGNING_PRIVATE_KEY = $clave
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
        $extra = [ordered]@{
            version = $version
            bundle  = [ordered]@{ createUpdaterArtifacts = $true; externalBin = @($servidorBin) }
            plugins = @{ updater = [ordered]@{
                    pubkey                            = (Get-Content "$clave.pub" -Raw).Trim()
                    dangerousInsecureTransportProtocol = $true
                    windows                           = @{ installMode = 'passive' }
                } }
        } | ConvertTo-Json -Depth 5
        $fichExtra = Join-Path $env:TEMP 'amason-actualizador.conf.json'
        [IO.File]::WriteAllText($fichExtra, $extra, (New-Object Text.UTF8Encoding $false))
        Invoke-Paso { npm.cmd run tauri -- build --bundles nsis --features conectado @tauriConfig --config $fichExtra }
        Remove-Item $fichExtra -Force
        $instalador = (Get-ChildItem 'src-tauri\target\release\bundle\nsis' -Filter "*_${version}_x64-setup.exe").FullName
        if (-not $instalador -or -not (Test-Path "$instalador.sig")) { throw 'No se ha generado el instalador firmado.' }
        Copy-Salida $instalador 'escritorio' 'amaSon-escritorio-instalador.exe'
        # La web publicada en el servidor es la misma que lleva dentro el instalador (ADR-0025).
        if (-not $SinPublicar) { Publicar-Escritorio $instalador $version; Publicar-Web }
    }
    if ($Cual -in 'todos', 'web') {
        Invoke-Paso { npm.cmd run build:conectado }
        if (-not $SinPublicar) { Publicar-Web }
        Invoke-Paso { cargo build --release --manifest-path ejecutable-web\Cargo.toml --features conectado }
        Copy-Salida 'ejecutable-web\target\release\amason-web-demo.exe' 'web' 'amaSon-web.exe'
    }
    if ($Cual -in 'todos', 'android') {
        if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk" }
        if (-not $env:JAVA_HOME) { $env:JAVA_HOME = 'C:\Program Files\Android\Android Studio\jbr' }
        if (-not $env:NDK_HOME) {
            $env:NDK_HOME = (Get-ChildItem "$env:ANDROID_HOME\ndk" | Sort-Object { [version]$_.Name } | Select-Object -Last 1).FullName
        }
        if (-not (Test-Path 'src-tauri\gen\android')) { Invoke-Paso { npm.cmd run tauri -- android init --ci } }
        $main = 'src-tauri\gen\android\app\src\main'
        Copy-Item 'src-tauri\android\MainActivity.kt' "$main\java\es\amason\demo\MainActivity.kt" -Force
        Copy-Item 'src-tauri\icons\android\*' "$main\res" -Recurse -Force
        # Cámara para leer el QR de los bultos: wry pide el permiso al usarla, pero el manifiesto tiene que declararlo.
        $manifiesto = "$main\AndroidManifest.xml"
        $xml = Get-Content $manifiesto -Raw
        if ($xml -notmatch 'android\.permission\.CAMERA') {
            $permiso = "<uses-permission android:name=`"android.permission.CAMERA`" />`n    <uses-feature android:name=`"android.hardware.camera`" android:required=`"false`" />`n    <application"
            Set-Content $manifiesto ($xml -replace '<application', $permiso) -NoNewline
        }
        # La app habla con el servidor de la red local por HTTP (ADR-0016, PROVISIONAL): Android lo
        # bloquea en la compilacion de produccion si no se permite el trafico sin cifrar.
        $xml = Get-Content $manifiesto -Raw
        if ($xml -match 'android:usesCleartextTraffic="[^"]*"') {
            $xml = $xml -replace 'android:usesCleartextTraffic="[^"]*"', 'android:usesCleartextTraffic="true"'
        } else {
            $xml = $xml -replace '<application', '<application android:usesCleartextTraffic="true"'
        }
        Set-Content $manifiesto $xml -NoNewline
        Invoke-Paso { npm.cmd run tauri -- android build --apk --target aarch64 armv7 --ci @tauriConfig }

        # Firma de pruebas: vale para instalarla a mano, no para publicarla en Google Play.
        $clave = "$HOME\.android\debug.keystore"
        if (-not (Test-Path $clave)) {
            Invoke-Paso { & "$env:JAVA_HOME\bin\keytool.exe" -genkeypair -keystore $clave -storepass android -keypass android -alias androiddebugkey -keyalg RSA -validity 10000 -dname 'CN=Android Debug,O=Android,C=US' }
        }
        $bt = (Get-ChildItem "$env:ANDROID_HOME\build-tools" | Sort-Object { [version]$_.Name } | Select-Object -Last 1).FullName
        $sin = (Get-ChildItem 'src-tauri\gen\android\app\build\outputs\apk' -Recurse -Filter '*release-unsigned.apk' | Select-Object -First 1).FullName
        $ali = "$env:TEMP\amason-alineada.apk"
        Invoke-Paso { & "$bt\zipalign.exe" -f -P 16 4 $sin $ali }
        Invoke-Paso { & "$bt\apksigner.bat" sign --ks $clave --ks-pass pass:android --key-pass pass:android $ali }
        Copy-Salida $ali 'android' 'amaSon-android.apk'
        Remove-Item $ali -Force
    }
    if (-not $SoloPublicar) {
        Get-ChildItem $salida -Recurse -File | Where-Object { $_.Extension -in '.exe', '.apk' } |
            Select-Object FullName, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } } | Format-Table -AutoSize
    }
}
finally { Pop-Location }
