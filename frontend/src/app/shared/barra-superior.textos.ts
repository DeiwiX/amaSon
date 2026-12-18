/**
 * Textos de la barra superior común, con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * [PROVISIONAL · RF-139] Están aquí hasta que el backend sirva /contenidos; entonces se leerán de allí
 * con las mismas claves.
 */
export const TEXTOS_BARRA = {
  'barra.inicio': 'Ir a mi inicio',
  'barra.atajos': 'Atajos de esta pantalla',
  'barra.panel': 'Mi panel',
  'barra.salir': 'Cerrar sesión',
  'barra.marketplace': 'Marketplace',
  'barra.mis_pedidos': 'Mis pedidos',
  'barra.pedidos': 'Pedidos',
  'barra.nuevo_pedido': 'Nuevo pedido',
  'barra.seguir': 'Seguir un pedido',
  'barra.ordenes': 'Envíos',
  'barra.articulos': 'Artículos',
  'barra.impuestos': 'Tipos de impuesto',
  'barra.configuracion': 'Configuración',
  'barra.clientes': 'Clientes',
  'barra.proveedores': 'Proveedores',
  'barra.solicitudes': 'Solicitudes',
  'barra.documentos': 'Documentos',
  'barra.correo': 'Correo',
  'barra.usuarios': 'Usuarios y roles',
  'barra.auditoria': 'Auditoría',
  'barra.mi_reparto': 'Mi reparto',
  'barra.escanear': 'Escanear bultos',
  'barra.plantilla': 'Plantilla',
  'barra.mi_ficha': 'Mi ficha',
  'barra.flota': 'Flota',
  'barra.mi_vehiculo': 'Mi vehículo',
  'barra.puntos': 'Puntos de recogida',
  'barra.avisos': 'Avisos',
  'barra.avisos_sin_leer': 'sin leer',
  'barra.avisos_leer_todos': 'Marcar todos como leídos',
  'barra.avisos_cargando': 'Cargando avisos…',
  'barra.avisos_vacio': 'No tienes avisos.',
  'barra.avisos_error': 'No se han podido cargar los avisos. Inténtalo de nuevo.',
  'barra.avisos_confirmar': 'Confirmar',
} as const;

export type ClaveBarra = keyof typeof TEXTOS_BARRA;
export const tb = (k: ClaveBarra): string => TEXTOS_BARRA[k];
