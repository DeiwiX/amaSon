# amaSón · frontend

Aplicación Angular 22 del ERP de amaSón (web; más adelante, Tauri 2 para escritorio y móvil, ADR-0004).

```powershell
npm ci
npm start                # con el backend simulado → http://localhost:4200
npm run start:servidor   # con el servidor real del equipo (backend/, puerto 8080)
npm run start:demo       # servidor real + correo y seguimiento por pedido simulados (demostraciones)
npm test
npm run build
```

- Conexión con el backend, qué es real y qué es propuesta: [`docs/INTEGRACION.md`](docs/INTEGRACION.md).
- Contrato real: [`../backend/openapi/openapi.json`](../backend/openapi/openapi.json). Propuesta para correo y seguimiento: [`docs/api/openapi.yaml`](docs/api/openapi.yaml).
- Permisos por rol (provisional, PI-67): `npm run permisos` los genera desde [`../docs/requisitos/permisos/matriz-permisos.csv`](../docs/requisitos/permisos/matriz-permisos.csv).
- Requisitos que cubre: RF-14, RF-16 y RNF-05 (acceso por rol y departamento), RNF-01 y RNF-03 (interfaz ligera).
