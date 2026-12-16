# Vigila main y, si cambia la aplicacion, recompila y publica el ejecutable de escritorio para que
# los demas equipos se actualicen solos al abrir la app (ADR-0019). PROVISIONAL por PI-72.
# Todo en este equipo, sin servicios en la nube (RNF-18): solo consulta el repositorio de GitHub
# con git, como un git pull a mano.
#
# Cada -Minutos (10 por defecto):
#   1. git fetch de origin/main. Si no hay nada nuevo, no hace nada.
#   2. Solo sigue si este clon esta en la rama main y sin cambios propios sin confirmar: nunca
#      pisa tu trabajo. Si no, avisa y espera a la siguiente vuelta.
#   3. git pull --ff-only.
#   4. Si desde la ultima version publicada han cambiado frontend\ (salvo la documentacion), recompila
#      SOLO el instalador de escritorio (npm run ejecutables -- escritorio -SoloPublicar) y lo deja
#      en el servidor. No toca ejecutables\ ni hace commits. Android, iOS y web no se recompilan:
#      tardan demasiado (se compilan a mano con npm run ejecutables).
#   5. Si ha cambiado backend\, avisa de que hay que reiniciar el servidor (no lo reinicia solo:
#      cortaria a quien lo este usando).
#
# Lo lanza despliegue\arrancar-conectado.ps1 en otra ventana; tambien se puede usar suelto:
#   powershell -ExecutionPolicy Bypass -File despliegue\vigilar-main.ps1 [-Minutos 10] [-UnaVez]
param([int]$Minutos = 10, [switch]$UnaVez)

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$front = Join-Path $repo 'frontend'
$registro = Join-Path $repo 'backend\datos\actualizaciones\vigilar-main.log'
$env:Path = "$HOME\.cargo\bin;$env:Path"

function Write-Registro([string]$Texto) {
    $linea = "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')  $Texto"
    Write-Host $linea
    New-Item -ItemType Directory -Force (Split-Path $registro) | Out-Null
    Add-Content -Path $registro -Value $linea -Encoding UTF8
}

# En Windows PowerShell 5.1, con 'Stop', cualquier aviso de git por stderr (por ejemplo, los de
# fin de linea LF/CRLF) se convertiria en un error: aqui solo cuenta el codigo de salida.
function Invoke-Git {
    $ErrorActionPreference = 'Continue'
    $salida = & git -C $repo @args 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE -ne 0) { throw "git $($args -join ' '): $salida" }
    return $salida
}

# Commit de la version publicada en el servidor (de actual.json), o $null si no hay ninguna.
function Get-CommitPublicado {
    $dir = Join-Path $repo 'backend\datos\actualizaciones\escritorio\actual.json'
    if (-not (Test-Path $dir)) { return $null }
    try { return (Get-Content $dir -Raw | ConvertFrom-Json).commit } catch { return $null }
}

function Test-CambiosApp([string]$Desde) {
    if (-not $Desde) { return $true }
    $ErrorActionPreference = 'Continue'
    $cambios = @(& git -C $repo diff --name-only "$Desde" HEAD -- 'frontend/' ':(exclude)frontend/docs/' ':(exclude)frontend/*.md' 2>$null)
    if ($LASTEXITCODE -ne 0) { return $true }   # commit desconocido (historia reescrita): se recompila
    return $cambios.Count -gt 0
}

function Invoke-Vuelta {
    Invoke-Git fetch --quiet origin main | Out-Null
    $rama = (Invoke-Git rev-parse --abbrev-ref HEAD).Trim()
    $local = (Invoke-Git rev-parse HEAD).Trim()
    $remoto = (Invoke-Git rev-parse origin/main).Trim()
    $publicado = Get-CommitPublicado

    if ($local -ne $remoto) {
        if ($rama -ne 'main') { Write-Registro "Hay cambios en main, pero este clon esta en la rama ${rama}: no se actualiza."; return }
        if (Invoke-Git status --porcelain --untracked-files=no) {
            Write-Registro 'Hay cambios en main, pero este clon tiene cambios sin confirmar: no se actualiza.'
            return
        }
        $antes = $local
        Invoke-Git pull --quiet --ff-only origin main | Out-Null
        Write-Registro "main actualizado: $($antes.Substring(0, 7)) -> $($remoto.Substring(0, 7))."
        if (@(& git -C $repo diff --name-only $antes HEAD -- 'backend/').Count -gt 0) {
            Write-Registro 'AVISO: han cambiado cosas del servidor (backend\). Reinicialo cuando nadie lo este usando.'
        }
        if (@(& git -C $repo diff --name-only $antes HEAD -- 'frontend/package-lock.json').Count -gt 0) {
            Write-Registro 'Han cambiado las dependencias del frontend: npm ci...'
            Push-Location $front
            try { & npm.cmd ci --no-audit --no-fund; if ($LASTEXITCODE -ne 0) { throw 'npm ci ha fallado' } } finally { Pop-Location }
        }
    }

    $corto = (Invoke-Git rev-parse --short HEAD).Trim()
    if ($rama -eq 'main' -and $publicado -ne $corto -and (Test-CambiosApp $publicado)) {
        Write-Registro "Recompilando el instalador de escritorio desde $corto (tarda unos minutos)..."
        Push-Location $front
        try {
            & powershell -NoProfile -ExecutionPolicy Bypass -File scripts\ejecutables.ps1 escritorio -SoloPublicar
            if ($LASTEXITCODE -ne 0) { throw 'la compilacion ha fallado (mira esta ventana)' }
        } finally { Pop-Location }
        Write-Registro "Publicada la version de ${corto}: los demas equipos se actualizan al abrir la app."
    }
}

Write-Host "Vigilando main cada $Minutos min. Registro en $registro. Cierra esta ventana para parar."
while ($true) {
    try { Invoke-Vuelta } catch { Write-Registro "ERROR: $_" }
    if ($UnaVez) { break }
    Start-Sleep -Seconds ($Minutos * 60)
}
