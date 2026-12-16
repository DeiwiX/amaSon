# Arranca de un tiron el servidor de amaSon en la red local para los ejecutables conectados
# (ADR-0014, ADR-0016). Sin tuneles ni servicios en la nube: requisito del cliente (RNF-18).
# PROVISIONAL por PI-72: es para ensenar la aplicacion, no un despliegue de produccion.
#
#   1. Deja backend\.env listo para la red local: la API (HTTP), el SFTP de los documentos y los
#      servidores de correo (POP3, IMAP y SMTP de envio, con un certificado propio) escuchan en
#      todas las interfaces, no solo en este equipo. Solo cambia lo que este en 127.0.0.1 o falte.
#   2. La primera vez crea una regla del cortafuegos de Windows que abre esos puertos SOLO a la red
#      local (pide permiso de administrador una vez).
#   3. Escribe frontend\public\conexion.local.json con el nombre y la IP de este equipo, de donde
#      los ejecutables conectados sacan la direccion del servidor. Si no responden (otra red, IP
#      nueva), la app de escritorio y la de Android recorren la red en la que esten y lo encuentran.
#   3b. Si backend\.env tiene AMASON_REDES_WIFI (redes wifi por orden de preferencia, separadas
#      por ;), las deja en ese orden y en conexion automatica: si la primera no esta, Windows salta
#      a la siguiente.
#   4. Arranca el servidor (backend\, con su .env) si no esta ya en marcha y abre la aplicacion de
#      escritorio, si esta instalada o compilada.
#   5. En otra ventana, vigila main (despliegue\vigilar-main.ps1, ADR-0019): si cambia la
#      aplicacion, recompila el instalador de escritorio y lo deja en el servidor, y los demas
#      equipos se actualizan solos al abrir la app.
#   Ctrl+C (o cerrar la ventana) cierra el servidor, si lo arranco este script.
#
# Uso, desde la raiz del repositorio:  powershell -ExecutionPolicy Bypass -File despliegue\arrancar-conectado.ps1
#   -SinApp         no abre la aplicacion de escritorio
#   -SinCortafuegos no toca el cortafuegos de Windows
#   -SinVigilar     no vigila main ni recompila el ejecutable de escritorio
param([switch]$SinApp, [switch]$SinCortafuegos, [switch]$SinVigilar)

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$backend = Join-Path $repo 'backend'
$fichEnv = Join-Path $backend '.env'
$conexion = Join-Path $repo 'frontend\public\conexion.local.json'
$regla = 'amaSon (red local)'

function Read-Env([string]$Clave) {
    if (-not (Test-Path $fichEnv)) { return $null }
    foreach ($linea in Get-Content $fichEnv) {
        if ($linea -match "^\s*$Clave\s*=\s*(.*?)\s*(#.*)?$") { return $Matches[1].Trim('"', "'") }
    }
    return $null
}

# Pone Clave=Valor en backend\.env: cambia la linea si existe y la anade al final si no.
function Set-Env([string]$Clave, [string]$Valor) {
    $lineas = @()
    if (Test-Path $fichEnv) { $lineas = @(Get-Content $fichEnv) }
    $hecho = $false
    $lineas = $lineas | ForEach-Object {
        if ($_ -match "^\s*$Clave\s*=") { $hecho = $true; "$Clave=$Valor" } else { $_ }
    }
    if (-not $hecho) { $lineas += "$Clave=$Valor" }
    [IO.File]::WriteAllLines($fichEnv, [string[]]$lineas, (New-Object Text.UTF8Encoding $false))
}

# Devuelve el puerto de la clave y, si escucha solo en este equipo (o no esta), la pasa a 0.0.0.0.
function Abrir-A-La-Red([string]$Clave, [string]$PorDefecto) {
    $valor = Read-Env $Clave
    if ($valor -eq 'no') { return $null }
    if (-not $valor) { $valor = $PorDefecto }
    $puerto = ($valor -split ':')[-1]
    if ($valor -match '^(127\.0\.0\.1|localhost|\[::1\]):') {
        Set-Env $Clave "0.0.0.0:$puerto"
        Write-Host "  $Clave=0.0.0.0:$puerto"
    }
    return $puerto
}

function Test-Salud([string]$Base) {
    try {
        $r = Invoke-WebRequest "$Base/api/v1/salud" -UseBasicParsing -TimeoutSec 5
        return $r.StatusCode -eq 200
    } catch {
        # 503: el servidor responde aunque la base de datos no; se avisa en su ventana.
        return $_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 503
    }
}

# --- 1. Configuracion para la red local --------------------------------------------------------
if (-not (Test-Path $fichEnv)) { throw "Falta $fichEnv (copia despliegue\.env.example y rellena la base de datos)." }
Write-Host 'Configuracion para la red local (backend\.env):'
$puertos = @()
$puertos += Abrir-A-La-Red 'AMASON_DIRECCION' '127.0.0.1:8080'
$puertoApi = ($puertos[0])
$puertos += Abrir-A-La-Red 'AMASON_SFTP_DIRECCION' '127.0.0.1:2222'
# El correo solo acepta contrasenas cifradas fuera de este equipo (RNF-05): con certificado propio.
if (-not (Read-Env 'AMASON_BUZON_CERTIFICADO')) {
    Set-Env 'AMASON_BUZON_CERTIFICADO' 'datos/buzon_certificado.pem'
    Set-Env 'AMASON_BUZON_CLAVE_TLS' 'datos/buzon_clave.pem'
    Write-Host '  AMASON_BUZON_CERTIFICADO=datos/buzon_certificado.pem (se crea al arrancar)'
}
$puertos += Abrir-A-La-Red 'AMASON_BUZON_POP3' '127.0.0.1:1100'
$puertos += Abrir-A-La-Red 'AMASON_BUZON_IMAP' '127.0.0.1:1430'
$puertos += Abrir-A-La-Red 'AMASON_BUZON_SMTP' '127.0.0.1:1587'
$puertos = @($puertos | Where-Object { $_ } | Select-Object -Unique)
if (Read-Env 'AMASON_CORREO_CUENTA') {
    # Gmail se mantiene para el correo con el exterior [PROVISIONAL, PI-86]; el interno no lo usa.
    Write-Host ('Correo con el exterior por ' + (Read-Env 'AMASON_CORREO_CUENTA') + ' (el correo entre trabajadores es interno).')
}

# --- 2. Cortafuegos ----------------------------------------------------------------------------
if (-not $SinCortafuegos) {
    $actual = Get-NetFirewallRule -DisplayName $regla -ErrorAction SilentlyContinue
    $abiertos = @()
    if ($actual) { $abiertos = @(($actual | Get-NetFirewallPortFilter).LocalPort) }
    $faltan = @($puertos | Where-Object { $abiertos -notcontains $_ })
    if ($faltan.Count -gt 0) {
        Write-Host "Abriendo en el cortafuegos, solo para la red local, los puertos $($puertos -join ', ') (pide permiso)..."
        $lista = $puertos -join ','
        $orden = "Remove-NetFirewallRule -DisplayName '$regla' -ErrorAction SilentlyContinue; " +
            "New-NetFirewallRule -DisplayName '$regla' -Direction Inbound -Action Allow -Protocol TCP " +
            "-LocalPort $lista -RemoteAddress LocalSubnet -Profile Any | Out-Null"
        try {
            $p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', $orden
            if ($p.ExitCode -ne 0) { throw "codigo $($p.ExitCode)" }
        } catch {
            Write-Warning ("No se ha podido crear la regla del cortafuegos ($_). Los demas equipos no llegaran al servidor " +
                'hasta que se abra; vuelve a arrancar y acepta el permiso de administrador.')
        }
    }
}

# --- 2b. Redes wifi por orden de preferencia (AMASON_REDES_WIFI) -------------------------------
$redesWifi = @(((Read-Env 'AMASON_REDES_WIFI') -split ';') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
if ($redesWifi.Count -gt 0) {
    $wifi = Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object { $_.PhysicalMediaType -match '802\.11' } | Select-Object -First 1
    if (-not $wifi) {
        Write-Warning 'AMASON_REDES_WIFI: este equipo no tiene adaptador wifi.'
    } else {
        $guardadas = (& netsh wlan show profiles) -join "`n"
        $prioridad = 1
        foreach ($red in $redesWifi) {
            if ($guardadas -notmatch [regex]::Escape($red)) {
                Write-Warning "La red wifi '$red' no esta guardada: conectate a ella una vez y vuelve a lanzar el script."
                continue
            }
            & netsh wlan set profileparameter name="$red" connectionmode=auto | Out-Null
            & netsh wlan set profileorder name="$red" interface="$($wifi.Name)" priority=$prioridad | Out-Null
            Write-Host "  Wifi $prioridad. $red (conexion automatica)"
            $prioridad++
        }
    }
}

# --- 3. Direccion para las aplicaciones --------------------------------------------------------
$nombre = $env:COMPUTERNAME.ToLower()
# Solo las conexiones de verdad (cable o wifi con puerta de enlace): fuera VirtualBox, Hyper-V,
# Tailscale y demas adaptadores virtuales, que la app probaria en balde.
$ips = @(Get-NetIPConfiguration -ErrorAction SilentlyContinue |
    Where-Object { $_.IPv4DefaultGateway -and $_.NetAdapter.Status -eq 'Up' } |
    ForEach-Object { $_.IPv4Address } |
    Where-Object { $_.IPAddress -notmatch '^(127\.|169\.254\.)' } |
    Sort-Object InterfaceMetric | Select-Object -ExpandProperty IPAddress)
if (-not $ips) {
    $ips = @(Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object { $_.IPAddress -notmatch '^(127\.|169\.254\.)' -and $_.AddressState -eq 'Preferred' } |
        Sort-Object InterfaceMetric | Select-Object -ExpandProperty IPAddress)
}
# El nombre con .local lo anuncia Windows en la red (mDNS): lo encuentran Windows, macOS e iOS
# aunque cambie la IP. Las IP van detras; si ninguna responde, la app recorre su red.
$servidores = @("http://${nombre}.local:$puertoApi", "http://${nombre}:$puertoApi") + @($ips | ForEach-Object { "http://${_}:$puertoApi" })
$json = @{ servidores = $servidores } | ConvertTo-Json
$anterior = if (Test-Path $conexion) { Get-Content $conexion -Raw } else { $null }
if ($anterior -ne $json) {
    [IO.File]::WriteAllText($conexion, $json, (New-Object Text.UTF8Encoding $false))
    Write-Warning ('Escrito frontend\public\conexion.local.json con la direccion de este equipo. Compila otra vez los ' +
        'ejecutables (cd frontend; npm run ejecutables) para que la lleven dentro, o escribe ' +
        'la direccion a mano en la pantalla Servidor de la app.')
}

# --- 4. Servidor y aplicacion ------------------------------------------------------------------
$local = "http://127.0.0.1:$puertoApi"
$servidor = $null
if (Test-Salud $local) {
    Write-Host "El servidor ya esta en marcha. Si acabas de cambiar backend\.env, reinicialo para que escuche en la red local."
} else {
    Write-Host 'Arrancando el servidor (cargo run -p servidor) en otra ventana...'
    $env:Path = "$HOME\.cargo\bin;$env:Path"
    $servidor = Start-Process cargo -ArgumentList 'run', '-p', 'servidor' -WorkingDirectory $backend -PassThru
    $limite = (Get-Date).AddMinutes(15)   # la primera compilacion tarda
    while (-not (Test-Salud $local)) {
        if ($servidor.HasExited) { throw 'El servidor se ha cerrado al arrancar: mira su ventana (backend\.env, base de datos).' }
        if ((Get-Date) -gt $limite) { throw "El servidor no responde en $local." }
        Start-Sleep -Seconds 3
    }
}

# La app instalada (se actualiza sola, ADR-0019) o, si no, la del repositorio.
$app = Get-ChildItem (Join-Path $env:LOCALAPPDATA 'amaSon-conectado') -Filter '*.exe' -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -notmatch '^uninstall' } | Select-Object -First 1 -ExpandProperty FullName
if (-not $app) { $app = Join-Path $repo 'ejecutables\escritorio\amaSon-escritorio.exe' }
if (-not $SinApp -and (Test-Path $app)) { Start-Process $app }

if (-not $SinVigilar) {
    Write-Host 'Vigilando main en otra ventana: si cambia la app, se recompila y los demas equipos se actualizan solos.'
    Start-Process powershell -WindowStyle Minimized -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
        (Join-Path $PSScriptRoot 'vigilar-main.ps1')
}

Write-Host ''
Write-Host 'Listo. Desde otro equipo de la misma red:'
foreach ($s in $servidores) { Write-Host "  App (pantalla Servidor): $s" }
Write-Host "  Instalar la app de escritorio (navegador): $($servidores[-1])/api/v1/app/escritorio/instalador"
$destino = if ($ips.Count -gt 0) { ($ips -join ' o ') + ' (la de su red)' } else { $nombre }
$sftp = Read-Env 'AMASON_SFTP_DIRECCION'
if ($sftp -ne 'no') { Write-Host "  SFTP (FileZilla, WinSCP): $destino, puerto $(($sftp -split ':')[-1]), con el correo y la contrasena de amaSon" }
Write-Host "  Correo (Thunderbird): $destino, IMAP $(((Read-Env 'AMASON_BUZON_IMAP') -split ':')[-1]) y SMTP $(((Read-Env 'AMASON_BUZON_SMTP') -split ':')[-1]) con STARTTLS; acepta el certificado la primera vez"
if ($servidor) {
    Write-Host 'Deja esta ventana abierta mientras se use la aplicacion. Ctrl+C para cerrar el servidor.'
    try { Wait-Process -Id $servidor.Id } finally {
        # cargo lanza el servidor como proceso hijo: se cierra el arbol entero.
        if (-not $servidor.HasExited) { & taskkill /PID $servidor.Id /T /F | Out-Null }
        Write-Host 'Servidor cerrado.'
    }
}
