# ADR-0004 · Estructura del repositorio y reglas de dependencias

**Estado:** Aceptado (11 dic 2026; decisiones C-15, C-16, D-12; reparto del equipo comunicado el mismo día)

## Contexto

Seis personas trabajan en el mismo repositorio: una en backend y estructura (que además integra y
fusiona), una en la API, dos en el frontend y dos en la base de datos. Hay que reducir los
conflictos y dejar claro quién revisa qué.

## Decisión

```
docs/        requisitos, BD, backlog y adr/
backend/     workspace de Cargo
  crates/nucleo     servicios transversales (sin HTTP, sin módulos)
  crates/api        capa HTTP y contrato
  crates/servidor   binario `amason`
  modulos/<codigo>  un crate por módulo, con su carpeta migraciones/
  openapi/          contrato generado
frontend/    Angular y Tauri
despliegue/  Docker Compose y .env.example
.github/     CI, CODEOWNERS, plantilla de PR
```

Reglas de dependencias:

1. `nucleo` no depende de ningún módulo ni de `api`.
2. Un módulo depende de `nucleo` y, si lo necesita, de la interfaz pública de otro módulo; nunca de
   sus tablas ni de su código interno.
3. `api` depende de los módulos; los módulos no saben nada de HTTP.
4. Las versiones de dependencias externas se fijan solo en `backend/Cargo.toml`.
5. Cada módulo escribe solo en sus tablas, que llevan su prefijo (`correo_`, `ident_`).

Flujo de trabajo: ramas cortas `feature/HU-xx-descripcion` contra `main`, PR pequeña, revisión del
dueño del área (CODEOWNERS), CI en verde y fusión por *squash* desde la cuenta del responsable.

## Alternativas

- **Git Flow con `develop`:** más ceremonia de la necesaria para seis personas.
- **Una rama larga por persona:** conflictos grandes y tardíos.
- **Repositorios separados por capa:** complica el contrato y las versiones.

## Consecuencias

- `main` no tiene protección técnica (decisión C-14, plan gratuito): se sustituye por normas y por
  un flujo que avisa de pushes directos.
- `CODEOWNERS` recoge el reparto por área. Con el plan gratuito y repositorio privado GitHub no
  solicita las revisiones automáticamente: se piden a mano a los dueños del área.
