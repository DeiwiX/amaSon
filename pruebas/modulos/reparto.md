# Catálogo de pruebas · Reparto y simulador (`reparto`)

**Responsable:** Kenneth · **Revisa:** David · **Requisitos:** RF-37, RF-38, RF-40, RF-41, RF-44,
RF-47, RF-48, RF-49, RF-51, RF-52, RF-55, RF-56, RF-57, RF-82, RF-132, RF-135, RN-01, RN-03,
RN-10, RN-14, RN-15, RN-25, RN-26, ADR-0023, PI-28, PI-29, PI-31, PI-49, PI-50, PI-107, PI-108,
**[PROVISIONAL]** PI-36, PI-38, PI-109, PI-110, PI-112

## Lo que ya hay

Unitarias (11), `modulos/reparto/tests/bd_real.rs`, `crates/api/tests/reparto_real.rs` (PR 120),
frontend `reparto` (3 ficheros: Mi reparto, escaneo y mapa). El simulador está planificado
(ADR-0023) y aún no está en `main`: sus casos (sección G) se escriben con él.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-REP-A01 | RN-01 | Un paquete no se asigna a una furgoneta sin capacidad (peso, volumen) |
| T-REP-A02 | RF-38 | Las asignaciones tienen en cuenta características del vehículo y del paquete |
| T-REP-A03 | RF-44, PI-29 | Ordenación de la ruta (inserción más barata + 2-opt): nunca peor que el orden de entrada; casos pequeños con óptimo conocido |
| T-REP-A04 | PI-31 | Distancia en línea recta con factor de rodeo; horas estimadas crecen con cada parada |
| T-REP-A05 | RN-15, RF-47, RF-56 | Una ruta mezcla entregas y recogidas de devolución de la misma zona |
| T-REP-A06 | — | Intento con destinatario ausente → segundo intento al final; tras el segundo fallo, vuelta al almacén (D-15) |
| T-REP-A07 | PI-28 | Código postal → zona; uno fuera de zonas se informa, no se asigna en silencio |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-REP-B01 | PI-28 | Zonas: alta, cambio, baja, reactivación; un código postal en dos zonas → conflicto |
| T-REP-B02 | PI-107 | Cada cambio sube la versión de la ruta |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-REP-C01 | RF-37 | Planificar usa solo furgonetas de alta, fuera del taller, con repartidor asignado y no ausente (`flota`, `rrhh`) |
| T-REP-C02 | — | Al planificar, las órdenes pasan a «en tránsito» y las recogidas a «recogida pendiente» |
| T-REP-C03 | RF-55, RN-10 | `atender_cancelacion`: anula la parada, recalcula horas y avisa al repartidor con confirmación |
| T-REP-C04 | RF-82 | Cerrar ruta: lo no entregado y lo recogido entra en el almacén |
| T-REP-C05 | RF-57, RN-03 | Recogida de devolución sin pago exigible → no se admite [P · PI-112] |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-REP-D01 | RF-37 | `POST /reparto/planificar` sin paquetes, sin furgonetas o sin repartidores → resultado vacío con motivo, no error 500 |
| T-REP-D02 | RF-37 | Planificar dos veces el mismo día no duplica rutas |
| T-REP-D03 | RF-49 | `mis-rutas`: el repartidor ve solo las suyas |
| T-REP-D04 | — | Iniciar, registrar intentos y cerrar; registrar en una ruta cerrada → 409 |
| T-REP-D05 | RF-52, RN-02 | Entrega con DNI y firma [P · PI-112]: se exigen y se guardan como dato sensible |
| T-REP-D06 | RF-132, RN-25 | Añadir parada fuera de ruta: advierte y deja continuar; avisa al repartidor |
| T-REP-D08 | RF-39 | Efectividad de las entregas: entregadas / intentadas por repartidor y día (cuando exista) |
| T-REP-D07 | RF-26 | `seguimiento/{numero}`: estado, paradas que quedan y hora estimada, sin posición |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-REP-E01 | P-15 | El repartidor solo ve y actúa sobre sus rutas; la de otro → 404 |
| T-REP-E02 | — | Planificar y tocar zonas solo logística |
| T-REP-E03 | RNF-14 | El cliente solo ve el seguimiento de lo suyo |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-REP-F01 | RF-106 | Intentos y cierres con quién y cuándo |
| T-REP-F02 | RNF-08 | Dos repartidores no pueden cerrar la misma parada a la vez |

### G. Simulador y tiempo real (cuando llegue, ADR-0023)

| ID | Requisito | Caso |
|---|---|---|
| T-REP-G01 | RF-48 | Apagado por defecto; con él encendido, las rutas avanzan con las mismas acciones que la app |
| T-REP-G02 | RF-40, RNF-12 | Posición simulada por WebSocket con la frecuencia acordada (PI-35) |
| T-REP-G03 | RF-41, RN-14 | Desviación de ruta: alerta con umbral por parámetro, sin repetir avisos [P · PI-36, PI-38] |
| T-REP-G04 | RF-135, RN-26 | El cliente ve el mapa solo con menos de siete paradas para su entrega [P · PI-109, PI-110] |
| T-REP-G05 | RNF-14 | El mapa del cliente no muestra otras paradas ni otros clientes |
| T-REP-G06 | RF-55, RNF-12 | La cancelación en reparto llega al repartidor en tiempo real |
| T-REP-G08 | RF-130 | Mensajes de administración al repartidor llegan a su app |
| T-REP-G07 | — | Solo actúa sobre órdenes posteriores a encenderlo (D-16 del plan) |

### H. Frontend (Kenneth)

| ID | Requisito | Caso |
|---|---|---|
| T-REP-H01 | RF-49, RNF-11 | «Mi reparto» en vista móvil: lista de paradas en orden y horas |
| T-REP-H02 | RF-21, RF-51 | Escaneo QR: código válido, ajeno a la ruta e ilegible |
| T-REP-H03 | — | Registrar intento con cada resultado |
| T-REP-H04 | RF-55 | Aviso de cancelación bloquea la entrega y pide confirmación |
| T-REP-H05 | — | Planificación del día y rutas para logística |
| T-REP-H06 | RF-135 | Mapa del cliente (cuando exista el simulador) |
