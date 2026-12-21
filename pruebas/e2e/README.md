# Batería de pruebas de extremo a extremo (E2E)

Recorre el sistema entero **como lo usaría la gente**: crea una cuenta de cada perfil, da de alta
clientes, artículos y almacenes, hace pedidos y facturas, compra en el Marketplace, reparte, devuelve,
manda correos, sube documentos por SFTP y abre las pantallas en un navegador. Al terminar deja un
**informe completo** para revisar y corregir lo que falle.

Está pensada para lanzarse **en el portátil del servidor cuando estén todos los módulos hechos**.
Lo que aún no exista en el servidor que se prueba (un módulo sin activar, una ruta nueva) se salta con
aviso y entra solo en cuanto el servidor lo active.

Requisitos de referencia: v0.4 (`docs/requisitos/requisitos.md`). Complementa, no sustituye, al plan
de pruebas por módulos de `pruebas/` y a las pruebas `*_real.rs` del backend.

## Qué hace falta

| Qué | Para qué | Obligatorio |
|-----|----------|-------------|
| Python 3.10 o superior | Todo. Solo usa la biblioteca estándar (RNF-03) | Sí |
| Un servidor amaSón **de pruebas** con su BD de pruebas y una cuenta de superadministrador | Contra lo que se prueba | Sí |
| Cliente `mysql` | Dos pasos que la API aún no permite (ver «Hallazgos conocidos») | Recomendado |
| `pip install asyncssh` | Escenario de SFTP (el servidor solo ofrece el cifrado chacha20-poly1305, que `paramiko` no tiene) | No: sin él se salta |
| `pip install playwright` y el frontend en marcha | Sección de pantallas. Usa el Edge o el Chrome del equipo si no instalas el Chromium de Playwright | No: sin él se salta |

## Cómo lanzarla en el portátil (Windows)

> **No la lances contra el servidor real ni contra la base de datos del instituto** salvo que lo
> decidas expresamente: crea cuentas, clientes, pedidos, facturas y correos de prueba (con el
> prefijo `E2E…`) y, aunque al final los da de baja, las facturas y los movimientos de almacén no
> se pueden borrar.

### 1. Servidor de pruebas, aparte del de la app

La app de escritorio ya tiene su servidor en el 8080 y los puertos de correo y SFTP. El de pruebas va
en otros puertos y con otra base de datos, para que no se pisen.

1. Base de datos de pruebas: la MariaDB de Docker (`docker compose --profile bd up -d` en
   `despliegue/`) o cualquier MariaDB local. **Nunca** la del instituto.
2. Crea `backend\.env.pruebas` (no se sube al repositorio) con algo así:

   ```
   AMASON_ENTORNO=pruebas
   AMASON_DIRECCION=127.0.0.1:8090
   AMASON_BD_URL=mysql://amason:<clave>@127.0.0.1:3306/amason_dev
   AMASON_MODULOS=ident,docs,terceros,catalogo,almacen,pedidos,envios,facturacion,marketplace,notif,correo,puntos,rrhh,flota,reparto,compras
   AMASON_MIGRAR_AL_ARRANCAR=si
   AMASON_DOCS_DIRECTORIO=C:\amason-pruebas\docs
   AMASON_LIMITE_SESION_MINUTO=500
   AMASON_BUZON_SMTP=127.0.0.1:2587
   AMASON_BUZON_POP3=127.0.0.1:2110
   AMASON_BUZON_IMAP=127.0.0.1:2143
   AMASON_SFTP_DIRECCION=127.0.0.1:2322
   AMASON_CONSOLA_TELNET=127.0.0.1:2324
   ```

   Para probar también el cifrado del correo, añade un certificado propio
   (`AMASON_BUZON_CERTIFICADO` y `AMASON_BUZON_CLAVE_TLS`, en PEM). Sin él, el correo solo atiende
   en el propio equipo y la batería lo marca como aviso.
3. Arráncalo desde `backend\` con esas variables (por ejemplo, copiándolo como `.env` en otra copia
   del repositorio) y crea el superadministrador de pruebas:

   ```
   cargo run -p servidor -- alta-superadmin super.e2e@amason.es "Superadmin E2E"
   cargo run -p servidor
   ```

4. (Opcional) Frontend para la sección de pantallas: si el servidor de pruebas sirve la web
   publicada (ADR-0026), basta `--web` con su misma dirección (`http://127.0.0.1:8090`). Si no, en
   `frontend\` `npm run start:servidor` redirige `/api` al 8080; para el 8090 cambia el destino en
   `proxy.conf.json` solo en tu copia y usa `--web http://localhost:4200`.

### 2. Lanzar la batería

Desde la raíz del repositorio, en PowerShell:

```powershell
$env:MYSQL_PWD = "<clave de la BD de pruebas>"     # solo si usas --mysql
python pruebas\e2e\ejecutar.py --servidor http://127.0.0.1:8090 --correo super.e2e@amason.es `
  --entorno pruebas --escritura --mysql "mysql -h 127.0.0.1 -u amason amason_dev" `
  --puerto-smtp 2587 --puerto-pop3 2110 --puerto-imap 2143 --puerto-sftp 2322 --puerto-telnet 2324 `
  --web http://localhost:4200 --abrir
```

Pide la contraseña por teclado (o la lee de `AMASON_E2E_CONTRASENA`); nunca se guarda en el informe.
Tarda unos 3 minutos. Al acabar escribe la carpeta del informe y, con `--abrir`, lo abre.

Opciones útiles:

| Opción | Qué hace |
|--------|----------|
| `--lista` | Lista los escenarios con su ID y su sección, sin lanzar nada |
| `--solo PED-01 FAC-*` / `--solo "4 · Pedidos y facturación"` | Solo esos escenarios (con sus dependencias) |
| `--excepto "15 · Pantallas"` | Todo menos eso |
| `--sin-limpieza` | No da de baja los datos de prueba al terminar, para mirarlos en la app |
| `--entorno real` | Contra el servidor de verdad: **sin `--escritura`** solo lee (listados, permisos, tiempos, contrato). Con `--escritura` pide escribir «SI» y se salta lo irreversible |

Sin `--escritura` solo se lanzan los escenarios de lectura.

## El informe

Cada ejecución deja una carpeta `pruebas/e2e/informes/<fecha_hora>/` (no se sube al repositorio):

- **`informe.html`**: datos de la ejecución; (1) qué corregir primero; (2) hallazgos, huecos frente a
  los requisitos que no paran ninguna prueba; (3) resumen por sección y saltados por motivo;
  (4) detalle de cada escenario con sus pasos, avisos, capturas y las peticiones con sus cuerpos
  cuando algo falla; (5) qué RF, RNF, RN y PI se han tocado; (6) qué rutas del contrato
  (`backend/openapi/openapi.json`) se han probado y cuáles no; (7) tiempos de respuesta;
  (8) respuestas 5xx con su `x-request-id` para buscarlas en el registro del servidor;
  (9) lo que no se pudo limpiar.
- **`fallos.md`**: los fallos y hallazgos con sus últimas peticiones y un prompt para pegárselo a
  Claude y que los corrija.
- **`resultados.json`**: lo mismo en datos, para comparar ejecuciones.
- **`adjuntos/`**: capturas de las pantallas.

Estados: **Correcto**, **Correcto con avisos** (funciona pero algo merece una mirada), **Fallo** (no
hace lo que dicen los requisitos), **Error** (el servidor respondió 5xx, no contestó o falló la propia
batería) y **Saltado** (módulo sin activar, falta una dependencia o una herramienta opcional).

## Secciones

| Sección | IDs | Qué cubre |
|---------|-----|-----------|
| 0 · Entorno y contrato | ENT-01…05 | Salud, módulos activos, todos los listados del contrato, formato de errores, 401 sin sesión |
| 1 · Identidad y permisos | IDE-01…09 | Una cuenta por perfil, sesiones, contraseñas, matriz de permisos, roles propios, jefes, auditoría, parámetros |
| 2 · Clientes y proveedores | TER-01…04 | Fichas, validaciones, filtros, solicitudes de colaboración por correo |
| 3 · Catálogo y almacén | CAT-01…03, ALM-01…02 | Impuestos, artículos, proveedores, ubicaciones, movimientos, inventario y alertas |
| 4 · Pedidos y facturación | PED-01…02, FAC-01…05 | Pedidos, estados, albaranes, facturas, cobros, rectificativas, reembolsos, reclamaciones, IVA |
| 5 · RR. HH. y flota | RRH-01…03, FLO-01…02 | Empleados, horarios, vacaciones, nóminas, vehículos, talleres, averías |
| 6 · Marketplace, envío y reparto (§7) | MKT-01…03, LOG-01, REP-01…05, DEV-01, SIM-01 | Registro de la clienta en el portal y alta por administración, compra con correo de confirmación y factura en PDF, orden de envío, reparto automático, intentos, entrega, cancelación en reparto, devolución y simulador |
| 7 · Puntos de recogida | PUN-01…02 | Solicitud del comercio, alta, puntos disponibles |
| 8 · Gestión documental | DOC-01…03 | Privilegios por carpeta (ADR-0024), versiones, vínculos, búsqueda, papelera y zona de documentos del cliente con la regla de 30 minutos (RF-150, RN-28) |
| 9 · Correo interno | COR-01…04 | Enviar, responder, borradores con adjunto, exterior solo para rangos superiores, reglas del filtro |
| 10 · Avisos y textos | NOT-01, CON-01…02 | Avisos del ERP y textos en la BD con historial (RF-139) |
| 11 · Protocolos de red | PRO-01…06 | SMTP, POP3, IMAP, SFTP, WebSocket y Telnet (RNF-17) |
| 12 · Compras | COM-01…04 | Pedido a proveedor, recepciones parciales que entran en el almacén, factura y pago por Contabilidad, IVA soportado, exportación para la gestoría, cancelar y reactivar, reposición sin duplicar y margen (lo provisional del módulo se respeta como está) |
| 13 · Seguridad y auditoría | SEG-01…05 | CORS, textos raros en buscadores, bajas, auditoría, seguimiento público sin datos personales |
| 14 · Tiempos de respuesta | RND-01…02 | Mediana de los listados y 20 usuarios a la vez (RNF-03, RNF-04) |
| 15 · Pantallas | PAN-01…02 | Cada perfil abre sus pantallas sin errores de JavaScript, sin 5xx, sin claves sin traducir, y no ve las ajenas |
| 16 · Hoja del cliente (21 dic) | HOJ-01…06 | Tipo y base del vehículo, servicios numerados por base y tipo, contadores del punto, borrar documentos ajenos solo con «gestionar», foto del justificante y aviso a Flota en la entrega fallida, auditoría exportada a CSV y PDF. Se lanzan solos con `--solo "HOJ-*"`; informe de la actividad en [`../informes/2026-12-21-hoja-cliente.md`](../informes/2026-12-21-hoja-cliente.md) |

## Hallazgos conocidos (18 dic 2026)

Con la PR 171 en el servidor, la batería no deja hallazgos abiertos: Almacén marca la orden como
preparada (`POST /envios/ordenes/{id}/preparada`), la clienta cancela su envío
(`POST /envios/mis-envios/{pedido_id}/cancelacion`, RF-74) y los títulos de los errores van en
castellano. Contra un servidor sin esos cambios, LOG-01 y REP-05 siguen funcionando por el camino
antiguo (`--mysql` y cancelación por Logística) y apuntan el hallazgo.

## Sesión única en el servidor de pruebas

Con el parámetro `ident.sesion_unica` en `true` (RF-151) la segunda entrada de una misma cuenta
responde 409 y la batería, que vuelve a entrar con cada perfil, falla en IDE-01. En la base de datos
**de pruebas** (nunca en la real) hay que apagarlo antes de lanzarla:

```sql
UPDATE nucleo_parametro SET valor = 'false' WHERE clave = 'ident.sesion_unica';
```

## Cómo añadir escenarios

Cada fichero `escenarios/sNN_*.py` es una sección. Un escenario es una función con el decorador
`@escenario`:

```python
@escenario("COM-03", "Devolución a proveedor", seccion=SECCION, escritura=True,
           modulos=["compras"], requisitos=["RF-xx"], depende=["COM-02"])
def devolucion_proveedor(c: Contexto):
    """Qué comprueba, en una frase: sale en el informe."""
    compras = c.sesion("COMPRAS")
    with c.paso("Pedir la devolución"):
        r = c.esperar(compras.post("/compras/devoluciones", {...}), 201)
        c.al_terminar("devolución", lambda: compras.delete(f"/compras/devoluciones/{r['id']}"))
```

- `c.esperar(respuesta, 200, 201)`: un 5xx es **Error**; si la ruta aún no existe en el servidor, el
  escenario se **salta** en vez de fallar.
- `c.comprobar(...)`, `c.igual(...)`: **Fallo** si no se cumple. `c.aviso(...)` y `c.hallazgo(...)` no
  paran el escenario.
- `c.al_terminar(...)`: limpieza al final, en orden inverso.
- Los datos son ficticios (`bateria/datos.py`) y llevan el prefijo de la ejecución (`c.nombre(...)`).
- Usa los identificadores activos de los requisitos y marca **[PROVISIONAL]** lo que dependa de un PI.
