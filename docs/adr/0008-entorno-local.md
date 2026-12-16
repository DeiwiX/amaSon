# ADR-0008 · Entorno local, base de datos proporcionada y copias

**Estado:** Aceptado (11 dic 2026; decisiones C-08, C-22, D-01, D-02, D-08). El 16 dic 2026
ADR-0020 sustituye D-08: los documentos se guardan en el disco del servidor, no en MinIO.

## Contexto

La instancia de MariaDB la proporcionan terceros y el equipo no asume costes. De momento todo se
ejecuta en local, en el equipo del responsable del proyecto. PI-74 pide copias diarias y RNF-08
prohíbe perder información.

## Decisión

- El servidor se configura con variables `AMASON_*`, leídas de un `.env` local que nunca se sube al
  repositorio. Las credenciales de la BD viven solo ahí.
- Docker Compose (`despliegue/`) levanta únicamente servicios auxiliares: Mailpit (correo simulado,
  PI-86) y MinIO (almacenamiento compatible con S3 para documentos; sustituido por el disco del
  servidor en ADR-0020). Con el perfil `bd` añade una
  MariaDB local para quien no use la proporcionada.
- Backend y frontend se ejecutan fuera de Docker para no cargar portátiles modestos (RNF-03).
- Las copias diarias de la BD y de los documentos las hace el equipo con un volcado programado; se
  definirá en la fase 3, antes de guardar documentos reales. Desde ADR-0020 la copia de los
  documentos es la del directorio `AMASON_DOCS_DIRECTORIO`.

## Alternativas

- **Servidor en la nube:** accesible desde fuera, con coste mensual.
- **Todo en contenedores (devcontainer):** entorno idéntico pero pesado.

## Consecuencias

- Mientras el servidor sea local, el portal del cliente y la app del repartidor solo funcionan
  dentro de esa red. Para una demostración externa hará falta un servidor accesible.
- La BD proporcionada es compartida: las migraciones solo las aplica el backend, y las pruebas de
  integración usan una BD aparte (`AMASON_BD_URL_PRUEBAS`), nunca la proporcionada.
