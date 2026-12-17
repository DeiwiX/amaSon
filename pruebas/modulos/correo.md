# Catálogo de pruebas · Correo (`correo`) con SMTP, POP3 e IMAP

**Responsable:** David · **Revisa:** Carlos · **Requisitos:** RF-93, RF-95, RF-96, RF-98, RF-99,
RF-100, RN-19, RN-20, RN-21, RNF-17, RNF-18, ADR-0017, PI-86, PI-90, PI-114

## Lo que ya hay

- Unitarias (32), sobre todo del filtro de spam y del formato.
- `crates/api/tests/`: `correo_real`, `correo_carpetas_real`, `correo_departamento_real`,
  `correo_entrega_smtp_real`, `correo_pop3imap_real`, `correo_smtp_pop3_real`,
  `correo_smtp_programa_real`, `qa_correo_entrada_real` (filtro `no-reply@`).
- Frontend: `mail.page.spec.ts` y los de `mail/data`.

## Casos

Marca: **[P]** provisional, **(hay)** ya cubierto.

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-CORREO-A01 | RF-99 | Cada regla del filtro suma sus puntos; a partir del umbral (4, parámetro) va a spam |
| T-CORREO-A02 | RF-99 | Remitentes automáticos (`no-reply@`, `mailer-daemon`…) se descartan (hay) |
| T-CORREO-A03 | — | Direcciones: se normalizan mayúsculas y `+etiqueta`; las mal formadas se rechazan |
| T-CORREO-A04 | — | Cabeceras con saltos de línea (inyección de cabeceras) se rechazan |
| T-CORREO-A05 | RF-93 | Reglas de usuario: condición y acción (mover, marcar) se aplican en orden |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-CORREO-B01 | RF-93 | Carpetas: entrada, enviados, borradores, archivo, spam y papelera con totales y no leídos correctos |
| T-CORREO-B02 | RF-93 | Conversaciones: respuestas agrupadas por hilo |
| T-CORREO-B03 | RNF-08 | Borrar manda a la papelera; restaurar devuelve a la carpeta original |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-CORREO-C01 | RF-98 | Correo de un remitente no registrado → solicitud en `terceros`, no llega al buzón |
| T-CORREO-C02 | RF-95, PI-114 | Los puntos de recogida de alta cuentan como colaboradores validados |
| T-CORREO-C03 | — | Adjuntos se guardan en `docs` por la interfaz |
| T-CORREO-C04 | RF-96 | El correo de un colaborador validado llega solo al trabajador al que va dirigido |
| T-CORREO-C05 | RN-21 | Un cliente del portal no envía solicitud ni tiene buzón |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-CORREO-D01 | RF-100 | Enviar a otro trabajador: aparece en sus entradas y en mis enviados |
| T-CORREO-D02 | — | Borradores: crear, cambiar, adjuntar, quitar adjunto, enviar |
| T-CORREO-D03 | — | Mensajes: leído, destacado, mover, archivar, borrar, restaurar, ver hilo |
| T-CORREO-D04 | RF-93 | Buzones de departamento: crear, cambiar, leer con permiso |
| T-CORREO-D05 | — | Destinatarios: solo trabajadores y colaboradores validados |
| T-CORREO-D06 | RF-98 | `POST /correo/entrada` (público): 202 siempre; límite de peticiones (QA-02, hay); no revela si el correo es de un trabajador (QA-03, hay) |
| T-CORREO-D07 | — | Adjunto demasiado grande o de tipo peligroso (`.exe`, `.js`) → 422 |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-CORREO-E01 | — | Nadie lee el buzón personal de otro, ni siquiera el administrador por la API |
| T-CORREO-E02 | RN-20 | Solo rangos superiores reciben las solicitudes de remitentes no registrados |
| T-CORREO-E03 | RN-19 | Un empleado no puede enviar a una dirección externa no registrada |
| T-CORREO-E04 | — | Enviar desde un programa de correo solo lo pueden administración, superadmin y jefes (decisión del 14 dic) (hay) |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-CORREO-F01 | RNF-08 | Si el SMTP propio no responde, el mensaje queda en la cola de salida y se reintenta; no se pierde |
| T-CORREO-F02 | — | Envío a varios destinatarios: todos o ninguno reciben la copia |

### G. Protocolos (RNF-17)

| ID | Requisito | Caso |
|---|---|---|
| T-CORREO-G01 | ADR-0017 | El correo interno viaja por el SMTP propio (hay) |
| T-CORREO-G02 | RNF-17 | POP3: listar, descargar y borrar con la cuenta corporativa (hay) |
| T-CORREO-G03 | RNF-17 | IMAP: carpetas, marcas de leído sincronizadas con la aplicación (hay en parte) |
| T-CORREO-G04 | RNF-17 | SMTP sin autenticar no permite reenviar a fuera (no es relé abierto) |
| T-CORREO-G05 | PI-86 | Correo exterior por Gmail solo a destinatarios dados de alta; sin la cuenta configurada, se simula y la prueba no sale a internet |

### H. Frontend (Juanjo, ver [frontend.md](frontend.md))

Bandeja, redactar, leer, carpetas, buzones de departamento, reglas y aviso de correo nuevo.

## Pendiente de decidir

- Si un correo de fuera a una dirección que no existe debe abrir solicitud (observación QA).
