@echo off
rem Arranca el servidor de amaSon, el tunel de Cloudflare y la app conectada (ADR-0014).
rem PROVISIONAL por PI-72. Doble clic para usarlo; es lo mismo que:
rem   powershell -ExecutionPolicy Bypass -File despliegue\arrancar-conectado.ps1
rem Para no abrir la app de escritorio: arrancar-servidor.bat -SinApp
cd /d "%~dp0.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0arrancar-conectado.ps1" %*
if errorlevel 1 pause
