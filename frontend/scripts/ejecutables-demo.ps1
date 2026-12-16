# Compila los ejecutables de demostracion (datos ficticios) y los deja en <repo>\ejecutables.
# Uso, desde frontend\:  npm run ejecutables            los tres
#                        npm run ejecutables -- web     solo uno: escritorio, web o android
# Con -Conectados (npm run ejecutables:conectados) compila los que hablan con el servidor real
# en la red local (ADR-0014, ADR-0016; PROVISIONAL por PI-72) y los deja en <repo>\ejecutables\conectados.
param(
    [ValidateSet('todos', 'escritorio', 'web', 'android')][string]$Cual = 'todos',
    [switch]$Conectados
)

$ErrorActionPreference = 'Stop'
$front = Split-Path $PSScriptRoot -Parent
$salida = Join-Path (Split-Path $front -Parent) 'ejecutables'
# Lo que cambia entre los de demostracion y los conectados.
$tauriConfig = @()
$buildWeb = 'build:demo-local'
$featuresWeb = @()
$sufijo = ''
if ($Conectados) {
    $salida = Join-Path $salida 'conectados'
    $tauriConfig = @('--config', 'src-tauri\tauri.conectado.conf.json')
    $buildWeb = 'build:conectado'
    $featuresWeb = @('--features', 'conectado')
    $sufijo = '-conectado'
    if (-not (Test-Path (Join-Path $front 'public\conexion.local.json'))) {
        Write-Warning ('Falta public\conexion.local.json: la app no sabra el nombre ni la IP del equipo del servidor ' +
            'y habra que escribirla a mano en la pantalla Servidor. Arranca antes una vez despliegue\arrancar-conectado.ps1 ' +
            'en el equipo del servidor.')
    }
}
$env:Path = "$HOME\.cargo\bin;$env:Path"

function Invoke-Paso([scriptblock]$Paso) {
    & $Paso
    if ($LASTEXITCODE -ne 0) { throw "Ha fallado: $Paso" }
}
function Copy-Salida([string]$Origen, [string]$Carpeta, [string]$Nombre) {
    $destino = New-Item -ItemType Directory -Force (Join-Path $salida $Carpeta)
    Copy-Item $Origen (Join-Path $destino $Nombre) -Force
}

Push-Location $front
try {
    if ($Cual -in 'todos', 'escritorio') {
        Invoke-Paso { npm.cmd run tauri -- build --no-bundle @tauriConfig }
        Copy-Salida 'src-tauri\target\release\amason-demo.exe' 'escritorio' "amaSon-escritorio$sufijo.exe"
    }
    if ($Cual -in 'todos', 'web') {
        Invoke-Paso { npm.cmd run $buildWeb }
        Invoke-Paso { cargo build --release --manifest-path ejecutable-web\Cargo.toml @featuresWeb }
        Copy-Salida 'ejecutable-web\target\release\amason-web-demo.exe' 'web' "amaSon-web$sufijo.exe"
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
        # Los conectados hablan con el servidor de la red local por HTTP (ADR-0016, PROVISIONAL): Android
        # lo bloquea en la compilacion de produccion si no se permite el trafico sin cifrar.
        $xml = Get-Content $manifiesto -Raw
        $permitir = if ($Conectados) { 'true' } else { 'false' }
        if ($xml -match 'android:usesCleartextTraffic="[^"]*"') {
            $xml = $xml -replace 'android:usesCleartextTraffic="[^"]*"', "android:usesCleartextTraffic=`"$permitir`""
        } elseif ($Conectados) {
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
        Copy-Salida $ali 'android' "amaSon-android$sufijo.apk"
        Remove-Item $ali -Force
    }
    Get-ChildItem $salida -Recurse -File | Where-Object { $_.Extension -in '.exe', '.apk' } |
        Select-Object FullName, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } } | Format-Table -AutoSize
}
finally { Pop-Location }
