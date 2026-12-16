# Guía de Arquitectura y Toma de Requisitos — 2ª Reunión con Logística (Proyecto amaSon)

> **Fuente RL2 del Product Backlog v0.4.** Transcripción en Markdown del documento entregado por el equipo; las secciones conservan su numeración porque el backlog las cita como «RL2 §n». Todo lo que sale de aquí es **[PROPUESTA]** hasta que sus RF y PI se aprueben en `docs/requisitos/requisitos.md`. El original en PDF está junto a este fichero: `2026-12-15_reunion-logistica-2.pdf`.

Documento técnico de consolidación, análisis arquitectónico y preparación de sesión funcional para el ecosistema amaSon.

## 1. Marco de trabajo: metodologías ágiles y relación con el cliente

El marco de trabajo trasciende la organización operativa interna del equipo: se asume como mitigación de riesgo en el ciclo de vida del software.

- **Propósito real:** evitar completar largos periodos de desarrollo aislados para descubrir en la entrega final que el software no satisface la operativa real del cliente. La meta es erradicar brechas de entendimiento.
- **Enfoque centrado en el cliente:** las sesiones de seguimiento y refinamiento no son trámites ni reportes de estado. El cliente es el eje del diseño. Cada iteración expone incrementos funcionales tempranos para validar hipótesis, absorber cambios de forma controlada y mantener la alineación con el negocio.

## 2. Visión general de la arquitectura (bloques desacoplados)

- **Separación estratégica:** Logística es una plataforma autónoma e independiente, no un submódulo del comercio electrónico, con su propio ciclo de vida e infraestructura.
- **Modelo de negocio y escalabilidad:** Logística es viable por sí misma y da servicio a la vez al Marketplace amaSon, a clientes corporativos externos (por ejemplo, grandes cuentas como Zara o marcas de retail independientes) y a particulares.
- **Papel del Marketplace (amaSon):** escaparate público y canal de comercialización centralizado. Delega la resolución física y de distribución en Logística.

## 3. Actores, roles y flujos de acceso

| Dominio | Actor / rol | Vía de acceso | Naturaleza de la operación |
|---|---|---|---|
| Logística | Usuarios particulares | Portal web de Logística | Contratación directa punto a punto (recogida y entrega a domicilio de paquetería o cartas). |
| Logística | Empresas externas | API pública / panel de administración | Integración B2B directa para gestión masiva de envíos. |
| Logística | Puntos de recogida | App / registro web (aprobación manual) | Solicitud de adhesión a la red física, validada por el Gestor de Logística. |
| Marketplace | Compradores finales | Escaparate web amaSon | Navegación libre, carritos y compras B2C. |
| Marketplace | Empresas vendedoras | API de vendedor / panel de administración | Publicación de catálogos y gestión de pedidos bajo convenio comercial previo. |

**Bloque 1: Logística**

- *Particulares:* acceso libre al front-end de Logística para cotizar, contratar y gestionar envíos de origen a destino sin intermediación del Marketplace.
- *Empresas externas (entrada y salida por API o administración):* clientes corporativos con infraestructura propia que consumen el transporte mediante contratos API o paneles dedicados.
- *Puntos de recogida:* locales o comercios que solicitan su incorporación como puntos nodales; el Gestor de Logística evalúa y valida manualmente el alta.

**Bloque 2: Marketplace (amaSon)**

- *Compradores:* acceso público sin barreras para explorar productos, pagar y seguir sus compras.
- *Empresas vendedoras:* requieren onboarding contractual y acuerdos económicos previos; gestionan inventario, catálogos y órdenes por API o interfaces administrativas.

## 4. Integración entre bloques y automatización

- **Conexión bidireccional automatizada (API):** Marketplace y Logística se comunican de forma desacoplada por API, sin intervenciones manuales ni puentes humanos.
- **Flujo de compra y despacho:** al confirmarse una orden en el Marketplace se dispara de forma asíncrona una instrucción a Logística con el manifiesto completo: unidades a retirar del almacén, origen de la mercancía, dirección de destino, plazos acordados y metadatos de entrega.
- **Relación Marketplace — Administración:** la capa de Administración se coordina con el Marketplace con el mismo principio de desacoplamiento por API, y mantiene la independencia de los módulos administrativos y de facturación respecto a la venta directa.

## 5. Modelo de datos y reglas de negocio definidas en la reunión

- **Etiqueta transversal «Colaborador»:** clasificador común de las empresas vendedoras del Marketplace y de los puntos de recogida de Logística.
- **Separación estricta de controladores:** pese a esa unificación conceptual, no se comparten controladores. La lógica, los endpoints y los flujos de Logística (puntos de recogida) y del Marketplace (ventas y catálogo) quedan segregados en sus capas de servicio.
- **Gestión híbrida de inventario y almacenamiento («depende»):** coexisten productos almacenados y gestionados en almacenes propios de amaSon con mercancías custodiadas en las instalaciones del vendedor (modelo descentralizado o dropshipping).

## 6. Auditoría técnica: incongruencias detectadas

### 6.1 Etiqueta única («Colaborador») frente a controladores segregados y dominios disjuntos

Se etiqueta como Colaborador a dos actores de dominios distintos y se exige que no compartan controladores. Si la unificación llega a la base de datos como una única tabla polimórfica, se acoplan dominios desacoplados. Además se omite el caso de un mismo comercio que sea a la vez punto de recogida y vendedor, con riesgo de colisión de esquemas, permisos y seguridad.

### 6.2 Almacenamiento condicional («depende») frente a despacho automático unidireccional

La orden de Logística asume «coger del almacén», mientras las reglas dicen que la ubicación del stock depende del acuerdo con cada vendedor. Si el producto está en las instalaciones de un tercero, la orden no puede asumir la recogida estándar: hace falta un subproceso previo de ruteo que decida entre consolidación previa (cross-docking), recogida directa en el local del vendedor o expedición directa de almacén propio.

### 6.3 Desviación del lenguaje ubicuo («venderlos» en la orden logística)

Las notas dicen que el evento del Marketplace instruye a Logística sobre «dónde venderlos». La venta se consuma en el Marketplace antes del despacho; trasladar términos de venta a Logística contamina el lenguaje ubicuo. Logística opera con admisión, transporte, ruteo y entrega, nunca con intermediación comercial.

### 6.4 Ambigüedad en el alcance del módulo de «Administración»

El esquema asocia entradas «API/ADMIN» a empresas de ambos bloques y a la vez dice que Marketplace y Administración se conectan por API. No se ha definido si Administración es un backoffice central (gobernanza, facturación global y acuerdos comerciales de ambos dominios) o si cada bloque tiene su propia consola.

### 6.5 Dicotomía en el proceso de alta (validación manual frente a consumo por API)

Los puntos de recogida requieren aprobación manual y los vendedores validación de acuerdos comerciales, pero el esquema define accesos directos por API desde el inicio. Falta delimitar el ciclo de vida de las credenciales de API: no debe haber interacción programática hasta que el expediente de la empresa o del punto complete la validación humana en el backoffice.

## 7. Batería de preguntas para la próxima reunión

1. **Topología de la capa de Administración.** ¿Sistema independiente centralizado que expone endpoints a Logística y Marketplace para finanzas y acuerdos, o un panel aislado por bloque? ¿Dónde reside el control maestro de liquidaciones y contratos?
2. **Parametrización del almacenamiento híbrido.** ¿El criterio de ubicación del inventario («depende») es un atributo estático del proveedor (contrato marco) o una propiedad dinámica del SKU o variante en cada orden?
3. **Modelado del concepto «Colaborador».** ¿Entidad jurídica unificada en base de datos o tablas independientes (puntos de recogida en Logística y vendedores en Marketplace) que solo comparten interfaces de liquidación? ¿Cómo se gestiona la identidad de quien ejerza ambos roles?
4. **Contratos bidireccionales (API 2).** Conocida la orden de envío del Marketplace a Logística, ¿cuál es el esquema exacto de eventos de retorno (tracking en tiempo real, webhooks de entrega fallida, incidencias por rotura, circuitos de devolución logística)?
5. **Especificación funcional de la API de terceros.** ¿Qué catálogo de endpoints habrá (cotización previa, guías de envío, confirmación de stock, etiquetas de transporte, conciliación de facturas)?
6. **Definición y priorización del MVP.** Para la primera demostración iterativa, ¿cuál es el flujo de valor mínimo: la compra en el Marketplace con derivación automática del despacho a Logística, o la contratación directa de transporte punto a punto por un particular en Logística?
