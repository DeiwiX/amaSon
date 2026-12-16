# ADR-0018 · Avisos de Logística al Marketplace por HTTP firmado

**Estado:** Aceptado, provisional **[PROVISIONAL · PI-122]** (16 dic 2026). Completa el punto 3 de
ADR-0015 (retorno de estado hacia el comprador). Decisión del Product Owner del 16 dic 2026 («A, B y
C con 14 días») mientras Logística no fija el esquema de eventos de retorno (RL2 §7.4).

## Contexto

RL2 pide que Logística y el Marketplace se hablen «por API», sin puentes manuales (RL2 §4, §5), y
que Logística sea autónoma: no sabe quién es el comprador ni le avisa ella (RL2 §2, §6.3). Hasta la
PR 84, `envios` avisaba al comprador directamente por `notif`. Eso:

- mezcla lenguajes: Logística mandaba mensajes de venta («tu pedido…»);
- ata `envios` al Marketplace: con otro canal (empresas externas, particulares; RL2 §3) no sirve;
- no deja rastro de qué se avisó ni reintenta si el receptor no está.

El cliente exige que todo funcione en la red local, sin servicios en la nube (RNF-18, ADR-0016), y
el equipo es de gama media-baja (RNF-03).

## Decisión

1. **Bandeja de salida en `envios`.** Cada orden admitida (`orden.admitida`) y cada cambio de
   estado (`orden.estado_cambiado`) deja una fila en `envios_aviso` **en la misma transacción** que
   el cambio (RNF-08): si el cambio se guarda, el aviso también. El cuerpo es JSON versionado
   (`{id, tipo, version: 1, momento, datos}`), sin notas internas de Logística.
2. **Reparto por HTTP en la red local.** Un proceso del servidor manda los avisos pendientes por
   `POST` a `AMASON_AVISOS_LOGISTICA_URL`, en orden y de uno en uno. Solo `http://` y en la red
   local (RNF-18); sin dirección, la del propio servidor si el Marketplace está activo. Si falla, lo
   reintenta con espera creciente (5 s, 10 s, 20 s… hasta 10 min) y no pasa al siguiente para no
   desordenarlos. `no` apaga el reparto sin perder avisos.
3. **Firma HMAC-SHA256.** El cuerpo se firma con una clave compartida
   (`AMASON_AVISOS_LOGISTICA_SECRETO`, 16 caracteres o más) y la firma va en `X-Amason-Firma:
   sha256=…`. El receptor la comprueba en tiempo constante y responde 401 si no cuadra. Sin clave
   configurada, el servidor inventa una al arrancar: vale porque emisor y receptor son el mismo.
4. **Receptor idempotente en `marketplace`.** `POST /api/v1/marketplace/logistica/avisos` apunta
   cada aviso en `marketplace_aviso_logistica` y, si ya estaba, contesta 200 sin repetir nada. Es el
   Marketplace quien decide avisar al comprador (`notif`, RF-88, RF-144) y con qué texto, también
   para las devoluciones.
5. **Dependencias.** `hmac` (0.13) es la única nueva; `sha2` y `getrandom` ya estaban en el árbol.
   El cliente HTTP es una petición HTTP/1.1 escrita a mano sobre `tokio::net::TcpStream`, sin
   añadir un cliente HTTP completo (RNF-03).

## Alternativas

- **Seguir avisando desde `envios` por `notif`:** cero piezas nuevas, pero es lo que RL2 pide
  separar y no sirve para otros canales.
- **Evento del núcleo en memoria:** sencillo, pero se pierde si el servidor se cae entre el cambio
  y el aviso (RNF-08) y no se puede llevar a otro servidor si Logística se despliega aparte.
- **Cola de mensajes (RabbitMQ, Redis…):** reintentos y orden resueltos, pero un servicio más que
  instalar y mantener en un portátil (RNF-03) sin volumen que lo justifique.
- **HTTPS con certificado:** en la red local no hay autoridad de certificación; la firma protege la
  autenticidad y la integridad, que es lo que hace falta. El contenido no lleva datos sensibles más
  allá de códigos y estados.

## Consecuencias

- Si Logística se despliega en otro equipo (RL2 §2), basta con apuntar
  `AMASON_AVISOS_LOGISTICA_URL` al Marketplace y poner la misma clave en los dos.
- El esquema de avisos es **provisional** hasta que Logística lo cierre (PI-122): el receptor
  ignora (solo apunta) los tipos que no conoce, para que se puedan añadir sin romperlo.
- Hay un hilo más en el servidor que mira la bandeja cada `AMASON_AVISOS_LOGISTICA_SEGUNDOS`
  (5 por defecto).
