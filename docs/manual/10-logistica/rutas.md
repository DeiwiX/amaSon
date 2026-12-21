---
id: logistica.rutas
titulo: Planificar y seguir las rutas de reparto («Rutas»)
roles: [ADMIN, JEFE_DEPTO, LOGISTICA]
requisitos: [RN-25, RF-40, RF-48, ADR-0023]
pi_abiertos: [PI-36, PI-38, PI-108]
pantallas: [rutas]
estado: borrador
version_erp: "2026-12-21"
---

# Planificar y seguir las rutas de reparto

**Para qué sirve.** Reparte automáticamente entre las furgonetas con repartidor los envíos que el almacén ya ha
preparado y deja una ruta por furgoneta. **Hasta que no se planifica el día, ningún repartidor ve
su ruta en «Mi reparto».** Después se siguen las rutas parada a parada.

**Antes de empezar.** Para ver la pantalla necesitas `reparto.rutas_ver`; para planificar,
`reparto.rutas_crear`; para iniciar o cerrar rutas y resolver los envíos pendientes,
`reparto.rutas_modificar`. Cada repartidor tiene que tener su ficha de empleado enlazada a su
cuenta y una furgoneta asignada en «Flota».

## Pasos

1. En el menú, pulsa «Rutas». Sale el día de hoy; cambia el «Día» para ver otro.
2. Si el día no tiene rutas, pulsa «Planificar el día». Verás cuántas rutas y paradas se han creado
   y qué envíos no caben o tienen un código postal sin coordenadas.
3. Cada ruta enseña su repartidor, su furgoneta, su **número de servicio** (por base y tipo de
   vehículo, como `MLG-F-000001`), su estado y cuántas paradas lleva hechas. Pulsa
   «Ver paradas» para ver el orden, la hora, el envío, el destinatario y la dirección.
4. «Iniciar» pone en curso una ruta planificada; «Cerrar» termina una en curso. El repartidor
   también puede hacerlo desde «Mi reparto».
5. Para cambiar una ruta (planificada o en curso):
   - **Añadir envíos**: marca uno o varios de los envíos preparados que aún no tienen ruta y pulsa
     «Añadir los marcados». Cada uno entra en el hueco que menos alarga la ruta.
   - **Reordenar**: en «Ver paradas», sube (↑) o baja (↓) las paradas pendientes. El repartidor
     recibe un aviso.
   - **Cambiar de repartidor** (solo si la ruta aún no ha empezado): elígelo en el desplegable. La
     ruta pasa a la furgoneta que tenga asignada en «Flota»; no se puede elegir a uno ausente ese día
     o que ya tenga otra ruta.
6. Si con las rutas en marcha llega un envío que alarga alguna, sale en «Envíos pendientes de ruta»:
   mételo en la ruta propuesta o déjalo para otro día (RN-25).
7. **Foto de una entrega fallida.** En «Ver paradas», una parada fallida con foto del justificante
   tiene el botón «Ver foto»: la foto se abre debajo de la tabla y se cierra con «Cerrar la foto».
   Solo la abre quien tiene el permiso de ver las pruebas de entrega
   (`reparto.pruebas_entrega_ver`: administración y el jefe de Logística, o quien lo reciba en el
   panel); los demás ven «Con foto» y, si la piden, el servidor la deniega y lo apunta en la
   auditoría. Cada vez que alguien la abre también queda apuntado.

**Capturas.** Pendientes de hacer con datos ficticios.
