@echo off
rem Arranca el servidor de amaSon en la red local y la app de escritorio
rem (ADR-0014, ADR-0016, ADR-0019).
rem PROVISIONAL por PI-72. Doble clic para usarlo; es lo mismo que:
rem   powershell -ExecutionPolicy Bypass -File despliegue\arrancar-conectado.ps1
rem Para no abrir la app de escritorio: arrancar-servidor.bat -SinApp
cd /d "%~dp0.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0arrancar-conectado.ps1" %*
if errorlevel 1 pause
