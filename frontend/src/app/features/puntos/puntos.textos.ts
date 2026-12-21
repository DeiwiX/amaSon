import { conContenidos } from '../../core/contenidos/contenidos';
import { toApiError } from '../../core/api/api-error';
import type { Turno } from './puntos.api';

/**
 * Textos de «Puntos de recogida», «Mi punto» y «Puntos de recogida cerca de ti», con claves
 * `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_PUNTOS = conContenidos({
  'puntos.titulo': 'Puntos de recogida',
  'puntos.aviso':
    'Comercios colaboradores donde los clientes recogen y dejan paquetes. Un punto desactivado sigue de alta, ' +
    'pero no se ofrece a los clientes; uno de baja conserva su ficha y se puede reactivar.',
  'puntos.nuevo': 'Nuevo punto',
  'puntos.nuevo_ayuda':
    'Un punto se da de alta aceptando la solicitud del comercio (RN-13). Ábrela en «Solicitudes» y elige «Punto de recogida».',
  'puntos.buscar': 'Código, nombre, correo o CIF',
  'puntos.vacio': 'No hay puntos de recogida con esos filtros.',
  'puntos.bloque_datos': 'Datos del comercio',
  'puntos.bloque_condiciones': 'Condiciones',
  'puntos.bloque_horario': 'Horario de apertura',
  'puntos.bloque_contadores': 'Actividad del punto',
  'puntos.contador_servicios': 'Servicios',
  'puntos.contador_entregados': 'Entregados en el punto',
  'puntos.contador_recogidos': 'Recogidos en el punto',
  'puntos.contadores_ayuda':
    'Servicios: veces que un vehículo ha pasado por el punto para entregar o recoger. Entregados: pedidos con destino ' +
    'en este punto que ya han llegado. Recogidos: pedidos recogidos aquí, por el cliente o por Logística cuando el ' +
    'punto es su origen. Se actualizan solos.',
  'puntos.bloque_cuenta': 'Cuenta del comercio',
  'puntos.bloque_origen': 'Origen',
  'puntos.capacidad_ayuda': 'Paquetes que puede guardar a la vez (de 1 a 10.000).',
  'puntos.custodia_ayuda': 'Días que guarda un paquete antes de que vuelva al almacén (de 1 a 30).',
  'puntos.comision_ayuda': 'Lo que cobra el comercio por cada paquete que gestiona.',
  'puntos.sin_cuenta': 'Sin cuenta: el comercio todavía no puede entrar a «Mi punto».',
  'puntos.cuenta_ayuda':
    'Busca la cuenta de tipo comercio por su correo o su nombre. Si no existe, créala antes en «Usuarios y roles».',
  'puntos.cuenta_vacia': 'No hay cuentas de comercio activas con ese texto.',
  'puntos.desactivar_ayuda': 'Desactivado, el punto sigue de alta pero los clientes no lo ven.',
  'puntos.baja_ayuda': 'La baja conserva la ficha y se puede reactivar. Antes conviene desactivarlo.',
  'puntos.eliminar_ayuda': 'Eliminar borra el punto para siempre; su ficha queda copiada en la auditoría. Solo se puede si está de baja.',
  'puntos.eliminar_confirmar': 'Se va a eliminar para siempre el punto {codigo}. ¿Seguro?',
  'puntos.paquetes_pendiente': 'Sus paquetes los registra el comercio desde «Mi punto» y Logística los sigue en su bandeja de envíos.',
  'horario.sin_turnos': 'Cerrado',
  'horario.anadir': 'Añadir turno',
  'horario.copiar': 'Copiar el lunes al resto de laborables',
  'horario.vaciar': 'Vaciar el horario',
  'horario.ayuda': 'Hasta 4 turnos por día, sin solaparse. Un día sin turnos es un día cerrado.',
  'mi_punto.titulo': 'Mi punto',
  'mi_punto.sin_punto': 'Tu cuenta todavía no está vinculada a ningún punto de recogida. Escribe a amaSón para que lo hagan.',
  'mi_punto.de_baja': 'Tu punto está dado de baja. Si crees que es un error, escribe a amaSón.',
  'mi_punto.desactivado': 'Ahora mismo tu punto no se ofrece a los clientes.',
  'mi_punto.activo': 'Los clientes pueden elegir tu punto para recoger sus paquetes.',
  'mi_punto.cambios': 'Si algún dato o el horario no es correcto, pídele a amaSón que lo cambie.',
  'mi_punto.paquetes': 'Paquetes en tu punto',
  'mi_punto.paquetes_ayuda':
    'Cuando llegue un paquete, márcalo como llegado: desde ese momento lo guardas {dias} días. Al entregarlo, pide el DNI o NIE y la firma a quien lo recoge.',
  'mi_punto.ocupacion': '{n} de {max} huecos ocupados',
  'mi_punto.sin_paquetes': 'No hay paquetes de camino ni esperando en tu punto.',
  'mi_punto.llegada_codigo': 'Ha llegado el paquete',
  'mi_punto.llegada_codigo_ayuda': 'Escribe el número de la etiqueta, por ejemplo ENV-2026-000123',
  'mi_punto.llegada_boton': 'Marcar como llegado',
  'mi_punto.llegada_hecha': 'Paquete {codigo} en tu punto. Guárdalo hasta el {fecha}.',
  'mi_punto.entrega_hecha': 'Paquete {codigo} entregado a {nombre}.',
  'mi_punto.col_codigo': 'Paquete',
  'mi_punto.col_destinatario': 'Lo recoge',
  'mi_punto.col_estado': 'Estado',
  'mi_punto.col_plazo': 'Guardar hasta',
  'mi_punto.col_bultos': 'Bultos',
  'mi_punto.estado.en_transito': 'De camino',
  'mi_punto.estado.en_reparto': 'En reparto hacia tu punto',
  'mi_punto.estado.en_punto': 'En tu punto',
  'mi_punto.estado.entregada': 'Recogido',
  'mi_punto.estado.incidencia': 'Con incidencia',
  'mi_punto.vencido': 'Plazo vencido: vuelve al almacén',
  'mi_punto.ha_llegado': 'Ha llegado',
  'mi_punto.entregar': 'Entregar',
  'mi_punto.entregar_titulo': 'Entregar el paquete {codigo}',
  'mi_punto.entregar_nombre': 'Nombre y apellidos de quien lo recoge',
  'mi_punto.entregar_documento': 'DNI o NIE',
  'mi_punto.entregar_firma': 'Firma de quien lo recoge',
  'mi_punto.entregar_confirmar': 'Confirmar la entrega',
  'mi_punto.entregar_falta': 'Faltan el nombre, el documento o la firma.',
  'mi_punto.entregar_aviso': 'El documento y la firma solo los ve amaSón (provisional, PI-112).',
  'mi_punto.cancelar': 'Cancelar',
  'puntos_disponibles.titulo': 'Puntos de recogida',
  'puntos_disponibles.subtitulo': 'Comercios cerca de ti donde puedes recoger o dejar tus paquetes.',
  'puntos_disponibles.buscar': 'Código postal o localidad',
  'puntos_disponibles.buscar_ayuda': 'Por ejemplo, 29010 o Málaga. Con «29» ves toda la provincia.',
  'puntos_disponibles.vacio': 'No hay puntos de recogida disponibles con esa búsqueda.',
  'puntos_disponibles.hoy': 'Hoy',
  'puntos_disponibles.cerrado_hoy': 'Hoy cerrado',
  'puntos_disponibles.semana': 'Horario de la semana',
  'puntos_disponibles.como_llegar': 'Cómo llegar',
  'puntos_disponibles.elegir': 'Elegir este punto',
  'puntos_disponibles.elegido': 'Elegido',
  'puntos_disponibles.seguir': 'Seguir un pedido',
  'puntos_disponibles.entrar': 'Iniciar sesión',
  'puntos_disponibles.panel': 'Mi panel',
  'paquete.ver_puntos': '¿Dónde puedo recoger? Ver los puntos de recogida',
} as const);

export type ClavePuntos = keyof typeof TEXTOS_PUNTOS;
export const tp = (k: ClavePuntos, valores: Record<string, string> = {}): string =>
  Object.entries(valores).reduce<string>((t, [n, v]) => t.replace(`{${n}}`, v), TEXTOS_PUNTOS[k]);

export const DIAS: Record<number, string> = { 1: 'Lunes', 2: 'Martes', 3: 'Miércoles', 4: 'Jueves', 5: 'Viernes', 6: 'Sábado', 7: 'Domingo' };
export const DIAS_CORTOS: Record<number, string> = { 1: 'L', 2: 'M', 3: 'X', 4: 'J', 5: 'V', 6: 'S', 7: 'D' };

/** Turnos de un día, ordenados: «09:30–14:00, 17:00–20:30» o «Cerrado». */
export function turnosDelDia(h: Turno[], dia: number): string {
  const del = h.filter((t) => t.dia_semana === dia).sort((a, b) => a.apertura.localeCompare(b.apertura));
  return del.length ? del.map((t) => `${t.apertura}–${t.cierre}`).join(', ') : TEXTOS_PUNTOS['horario.sin_turnos'];
}

/** Día de la semana de hoy con 1 = lunes … 7 = domingo. */
export function diaDeHoy(hoy = new Date()): number {
  return ((hoy.getDay() + 6) % 7) + 1;
}

const HHMM = /^([01]\d|2[0-3]):[0-5]\d$/;

/**
 * Comprueba el horario como el servidor (`dominio::horario`): formato HH:MM, cierre después de la
 * apertura, sin solapes en el mismo día y como mucho 4 turnos por día. null si está bien.
 */
export function errorHorario(h: Turno[]): string | null {
  for (const t of h) {
    if (!HHMM.test(t.apertura) || !HHMM.test(t.cierre)) return `${DIAS[t.dia_semana]}: las horas van con el formato HH:MM.`;
    if (t.cierre <= t.apertura) return `${DIAS[t.dia_semana]}: la hora de cierre debe ser posterior a la de apertura.`;
  }
  for (let dia = 1; dia <= 7; dia++) {
    const del = h.filter((t) => t.dia_semana === dia).sort((a, b) => a.apertura.localeCompare(b.apertura));
    if (del.length > 4) return `${DIAS[dia]}: como mucho 4 turnos.`;
    for (let i = 1; i < del.length; i++) if (del[i].apertura < del[i - 1].cierre) return `${DIAS[dia]}: hay turnos que se solapan.`;
  }
  return null;
}

/** 2026-12-16 → 16/12/2026 */
export function fecha(iso: string | null | undefined): string {
  if (!iso) return '';
  const [a, m, d] = iso.slice(0, 10).split('-');
  return d && m && a ? `${d}/${m}/${a}` : iso;
}

/** 150 → «1,50 €» */
export function euros(cent: number, moneda = 'EUR'): string {
  return (cent / 100).toLocaleString('es-ES', { style: 'currency', currency: moneda });
}

/** Una línea con la dirección completa. */
export function direccionEnLinea(d: { linea1: string; linea2?: string | null; codigo_postal: string; localidad: string; provincia: string } | null | undefined): string {
  if (!d) return '';
  return [d.linea1, d.linea2, `${d.codigo_postal} ${d.localidad}`, d.provincia !== d.localidad ? d.provincia : null].filter(Boolean).join(', ');
}

/**
 * Enlace para abrir la dirección en la aplicación de mapas del dispositivo. Es un enlace normal: la
 * app no carga mapas (RNF-03) ni llama a ningún servicio (RNF-18).
 */
export function enlaceMapa(d: Parameters<typeof direccionEnLinea>[0]): string {
  return `https://www.openstreetmap.org/search?query=${encodeURIComponent(direccionEnLinea(d))}`;
}

/** Nombre de cada campo en los mensajes de error del servidor. */
export const NOMBRES_CAMPO: Record<string, string> = {
  nombre_comercio: 'Nombre', documento_fiscal: 'CIF o NIF', persona_contacto: 'Persona de contacto', email: 'Correo',
  telefono: 'Teléfono', direccion: 'Dirección', linea1: 'Dirección', codigo_postal: 'Código postal', localidad: 'Localidad',
  provincia: 'Provincia', pais: 'País', capacidad_maxima: 'Capacidad', dias_custodia: 'Días de custodia', comision: 'Comisión',
  horarios: 'Horario', usuario_id: 'Cuenta', motivo: 'Motivo', cambios: 'Cambios', buscar: 'Búsqueda', pagina: 'Página', tam: 'Tamaño',
};

/** Mensaje de error para la pantalla y el campo que lo causa (si el servidor lo nombra). */
export function errorPuntos(e: unknown): { campo: string | null; texto: string } {
  const err = toApiError(e);
  const campo = Object.keys(err.fieldErrors)[0] ?? null;
  if (!campo) return { campo: null, texto: err.detail || err.title };
  const msg = err.fieldErrors[campo][0].replace(/^dato no válido en «[^»]*»:\s*/, '');
  return { campo, texto: `${NOMBRES_CAMPO[campo] ?? campo}: ${msg}` };
}
