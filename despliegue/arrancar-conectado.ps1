# Arranca de un tiron el servidor de amaSon para los ejecutables conectados (ADR-0014).
# PROVISIONAL por PI-72: es para ensenar la aplicacion, no un despliegue de produccion.
#
#   1. Arranca el servidor (backend\, con su .env) si no esta ya en marcha.
#   2. Abre un tunel rapido de Cloudflare (gratis y sin cuenta) hacia el servidor. Su direccion
#      https://....trycloudflare.com cambia cada vez.
#   3. Publica esa direccion en un gist secreto de GitHub, de donde la leen las aplicaciones al
#      abrirse. La primera vez crea el gist y escribe frontend\public\conexion.local.json: a partir
#      de ahi hay que compilar los ejecutables conectados una vez (npm run ejecutables:conectados).
#   4. Abre la aplicacion de escritorio conectada, si esta compilada.
#   Ctrl+C (o cerrar la ventana) cierra el tunel y, si lo arranco este script, el servidor.
#
# Uso, desde la raiz del repositorio:  powershell -ExecutionPolicy Bypass -File despliegue\arrancar-conectado.ps1
#   -SinApp      no abre la aplicacion de escritorio
#   -SinPublicar no toca el gist (la direccion hay que escribirla a mano en la pantalla Servidor)
#
# Para publicar hace falta un token de GitHub con permiso de gists: el de `gh auth token` (si tienes
# GitHub CLI con sesion iniciada) o AMASON_GITHUB_TOKEN en backend\.env. Nunca en el repositorio.
param([switch]$SinApp, [switch]$SinPublicar)

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$backend = Join-Path $repo 'backend'
$conexion = Join-Path $repo 'frontend\public\conexion.local.json'
$herramientas = Join-Path $PSScriptRoot 'herramientas'

function Read-Env([string]$Clave) {
    $fichero = Join-Path $backend '.env'
    if (-not (Test-Path $fichero)) { return $null }
    foreach ($linea in Get-Content $fichero) {
        if ($linea -match "^\s*$Clave\s*=\s*(.*?)\s*(#.*)?$") { return $Matches[1].Trim('"', "'") }
    }
    return $null
}

function Test-Salud([string]$Base) {
    try {
        $r = Invoke-WebRequest "$Base/api/v1/salud" -UseBasicParsing -TimeoutSec 5
        return $r.StatusCode -eq 200
    } catch {
        # 503: el servidor responde aunque la base de datos no; se avisa mas abajo.
        return $_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 503
    }
}

# --- 1. Servidor -------------------------------------------------------------------------------
$direccion = Read-Env 'AMASON_DIRECCION'
if (-not $direccion) { $direccion = '127.0.0.1:8080' }
$puerto = ($direccion -split ':')[-1]
$local = "http://127.0.0.1:$puerto"

$servidor = $null
if (Test-Salud $local) {
    Write-Host "El servidor ya esta en marcha en $local."
} else {
    Write-Host "Arrancando el servidor (cargo run -p servidor) en otra ventana..."
    $env:Path = "$HOME\.cargo\bin;$env:Path"
    $servidor = Start-Process cargo -ArgumentList 'run', '-p', 'servidor' -WorkingDirectory $backend -PassThru
    $limite = (Get-Date).AddMinutes(15)   # la primera compilacion tarda
    while (-not (Test-Salud $local)) {
        if ($servidor.HasExited) { throw 'El servidor se ha cerrado al arrancar: mira su ventana (backend\.env, base de datos).' }
        if ((Get-Date) -gt $limite) { throw "El servidor no responde en $local." }
        Start-Sleep -Seconds 3
    }
    Write-Host "Servidor en marcha en $local."
}

# --- 2. Tunel de Cloudflare --------------------------------------------------------------------
$cf = (Get-Command cloudflared -ErrorAction SilentlyContinue).Source
if (-not $cf) {
    $cf = Join-Path $herramientas 'cloudflared.exe'
    if (-not (Test-Path $cf)) {
        Write-Host 'Descargando cloudflared (una sola vez)...'
        New-Item -ItemType Directory -Force $herramientas | Out-Null
        Invoke-WebRequest 'https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe' -OutFile $cf -UseBasicParsing
    }
}
$registro = Join-Path $env:TEMP 'amason-tunel.log'
Remove-Item $registro -ErrorAction SilentlyContinue
$tunel = Start-Process $cf -ArgumentList 'tunnel', '--url', $local, '--no-autoupdate' -RedirectStandardError $registro -WindowStyle Hidden -PassThru

try {
    $publica = $null
    $limite = (Get-Date).AddSeconds(60)
    while (-not $publica) {
        if ($tunel.HasExited) { throw "cloudflared se ha cerrado. Registro: $registro" }
        if ((Get-Date) -gt $limite) { throw "El tunel no ha dado direccion en un minuto. Registro: $registro" }
        Start-Sleep -Seconds 1
        $texto = Get-Content $registro -Raw -ErrorAction SilentlyContinue
        # api.trycloudflare.com sale en los errores: no es la direccion del tunel.
        if ($texto -match 'https://(?!api\.)[a-z0-9-]+\.trycloudflare\.com') { $publica = $Matches[0] }
    }
    Write-Host "Tunel abierto: $publica"
    $limite = (Get-Date).AddSeconds(90)
    while (-not (Test-Salud $publica)) {
        if ((Get-Date) -gt $limite) { Write-Warning 'El tunel aun no responde; puede tardar un poco mas.'; break }
        Start-Sleep -Seconds 3
    }

    # --- 3. Publicar la direccion --------------------------------------------------------------
    if ($SinPublicar) {
        Write-Host 'No se publica: escribe la direccion a mano en la pantalla Servidor de la app.'
    } else {
        $token = $null
        if (Get-Command gh -ErrorAction SilentlyContinue) { $token = (gh auth token 2>$null) }
        if (-not $token) { $token = Read-Env 'AMASON_GITHUB_TOKEN' }
        if (-not $token) {
            Write-Warning ('Sin token de GitHub (gh auth login, o AMASON_GITHUB_TOKEN en backend\.env con permiso de gists): ' +
                'la direccion no se publica y hay que escribirla a mano en la pantalla Servidor.')
        } else {
            $cabeceras = @{ Authorization = "Bearer $token"; Accept = 'application/vnd.github+json'; 'User-Agent' = 'amason-arrancar-conectado' }
            $contenido = @{ url = $publica; actualizado = (Get-Date).ToUniversalTime().ToString('o') } | ConvertTo-Json -Compress
            $cuerpo = @{ files = @{ 'servidor.json' = @{ content = $contenido } } }
            $gist = $null
            if (Test-Path $conexion) {
                $gist = (Get-Content $conexion -Raw | ConvertFrom-Json).descubrimiento
            }
            if ($gist) {
                Invoke-RestMethod $gist -Method Patch -Headers $cabeceras -Body ($cuerpo | ConvertTo-Json -Depth 5) -ContentType 'application/json' | Out-Null
                Write-Host 'Direccion publicada: las aplicaciones la cogeran al abrirse.'
            } else {
                $cuerpo.description = 'amaSon: direccion del servidor para los ejecutables conectados'
                $cuerpo.public = $false
                $nuevo = Invoke-RestMethod 'https://api.github.com/gists' -Method Post -Headers $cabeceras -Body ($cuerpo | ConvertTo-Json -Depth 5) -ContentType 'application/json'
                $json = @{ descubrimiento = "https://api.github.com/gists/$($nuevo.id)" } | ConvertTo-Json
                [IO.File]::WriteAllText($conexion, $json, (New-Object Text.UTF8Encoding $false))
                Write-Warning ("Primera vez: creado el gist secreto $($nuevo.html_url) y frontend\public\conexion.local.json. " +
                    'Compila ahora los ejecutables conectados (cd frontend; npm run ejecutables:conectados) para que lo lleven dentro.')
            }
        }
    }

    # --- 4. Aplicacion de escritorio -----------------------------------------------------------
    $app = Join-Path $repo 'ejecutables\conectados\escritorio\amaSon-escritorio-conectado.exe'
    if (-not $SinApp -and (Test-Path $app)) { Start-Process $app }

    Write-Host ''
    Write-Host "Listo. Servidor: $local  ->  $publica"
    Write-Host 'Deja esta ventana abierta mientras se use la aplicacion. Ctrl+C para cerrar.'
    Wait-Process -Id $tunel.Id
} finally {
    if (-not $tunel.HasExited) { Stop-Process -Id $tunel.Id -Force -ErrorAction SilentlyContinue }
    if ($servidor -and -not $servidor.HasExited) {
        # cargo lanza el servidor como proceso hijo: se cierra el arbol entero.
        & taskkill /PID $servidor.Id /T /F | Out-Null
    }
    Write-Host 'Tunel cerrado.'
}
