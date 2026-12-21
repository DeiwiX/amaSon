import { conContenidos } from '../../core/contenidos/contenidos';
import { toApiError } from '../../core/api/api-error';
import type { Caracteristica, Situacion, SituacionAsignacion, TipoMantenimiento, TipoVehiculo } from './flota.api';

/**
 * Textos de «Flota» y «Mi vehículo», con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_FLOTA = conContenidos({
  'flota.titulo': 'Flota',
  'flota.aviso':
    'Furgonetas de reparto, sus entradas en el taller y a quién se asigna cada una. ' +
    'Cuando falten pocos días para la revisión o la ITV de un vehículo, Logística recibe un aviso.',
  'flota.pestana_vehiculos': 'Vehículos',
  'flota.pestana_mantenimiento': 'Mantenimiento',
  'flota.pestana_asignaciones': 'Asignaciones',
  'flota.pestana_talleres': 'Talleres',
  'flota.pestana_bases': 'Bases',
  'flota.pestana_rutas': 'Rutas fijas',
  'flota.pestana_servicios': 'Servicios',
  'flota.nueva_base': 'Nueva base',
  'flota.nueva_ruta': 'Nueva ruta fija',
  'flota.nuevo_servicio': 'Nuevo servicio',
  'flota.vacio_bases': 'No hay bases con ese filtro.',
  'flota.vacio_rutas': 'No hay rutas fijas con esos filtros.',
  'flota.vacio_servicios': 'No hay servicios con esos filtros.',
  'flota.bases_ayuda':
    'Cada vehículo sale de una base. El código (de 2 a 10 letras o cifras, por ejemplo MLG) no cambia una vez creada. ' +
    'Para dar de baja una base no puede tener vehículos ni rutas fijas de alta; para eliminarla, no puede tener ninguno.',
  'flota.rutas_ayuda':
    'Una ruta fija es el recorrido habitual por varios puntos de entrega, en orden. Un punto puede estar en varias rutas. ' +
    'El vehículo que la hace tiene que salir de la misma base. No es el viaje de un día: ese se planifica en «Rutas».',
  'flota.servicios_ayuda':
    'Cada punto numera sus servicios desde 1: el 1 del punto A y el 1 del punto B son distintos. Si dejas el número vacío se usa el ' +
    'siguiente libre. Al iniciar una ruta del día se apunta solo un servicio de entrega en cada punto por el que pasa.',
  'flota.ruta_vehiculo_ayuda': 'Solo salen las rutas fijas de alta de la base elegida.',
  'flota.puntos_ruta_ayuda': 'Añade los puntos en el orden en que se recorren. Puedes subirlos, bajarlos o quitarlos.',
  'flota.nuevo_vehiculo': 'Nuevo vehículo',
  'flota.nuevo_taller': 'Nuevo taller',
  'flota.registrar_entrada': 'Registrar una entrada en el taller',
  'flota.asignar': 'Asignar un vehículo',
  'flota.vacio_vehiculos': 'No hay vehículos con esos filtros.',
  'flota.vacio_mantenimiento': 'No hay entradas en el taller con esos filtros.',
  'flota.vacio_asignaciones': 'No hay asignaciones con esos filtros.',
  'flota.vacio_talleres': 'No hay talleres dados de alta.',
  'flota.capacidad_ayuda': 'Si dejas la carga vacía se usa la capacidad por defecto (500 kg).',
  'flota.tipo_base_ayuda':
    'El tipo solo puede ser furgoneta o monovolumen. La base es de dónde sale el vehículo y numera sus viajes del día: ' +
    'MLG-F-000001 (furgoneta) o MLG-M-000001 (monovolumen). Sin base, se usa MLG (Málaga).',
  'flota.entrada_ayuda':
    'Sin fecha de salida, el vehículo pasa a «en el taller» y no se puede asignar. Al apuntar la salida vuelve a estar disponible. ' +
    'Las fechas de la próxima revisión e ITV se guardan en el vehículo.',
  'flota.asignar_ayuda':
    'Solo se asignan vehículos de alta que no estén en el taller, y a repartidores de alta con permiso de conducir (RN-01). ' +
    'Sin fecha de fin, la asignación sigue hasta que la termines. Al repartidor le llega un aviso.',
  'flota.ausente_aviso': 'Ojo: este repartidor tiene hoy vacaciones o una ausencia aprobada.',
  'flota.baja_ayuda': 'La baja conserva el vehículo y su historial; se puede reactivar.',
  'flota.eliminar_ayuda': 'Eliminar borra el vehículo para siempre. Solo se puede si está de baja y no tiene mantenimientos ni asignaciones.',
  'flota.historial': 'Entradas en el taller',
  'flota.historial_vacio': 'Este vehículo no ha pasado por el taller.',
  'mi_vehiculo.titulo': 'Mi vehículo',
  'mi_vehiculo.sin_ficha': 'Tu cuenta no está enlazada a ninguna ficha de empleado. Pídeselo a administración.',
  'mi_vehiculo.sin_vehiculo': 'Hoy no tienes ningún vehículo asignado. Pregunta en Logística.',
  'mi_vehiculo.proximas': 'Tus asignaciones',
  'mi_vehiculo.proximas_vacio': 'No tienes más asignaciones previstas.',
} as const);

export type ClaveFlota = keyof typeof TEXTOS_FLOTA;
export const tr = (k: ClaveFlota): string => TEXTOS_FLOTA[k];

export const SITUACIONES: Record<Situacion, string> = {
  disponible: 'Disponible',
  en_ruta: 'En ruta',
  en_taller: 'En el taller',
};

export const TIPOS_VEHICULO: Record<TipoVehiculo, string> = {
  furgoneta: 'Furgoneta',
  monovolumen: 'Monovolumen',
};

export const TIPOS_MANTENIMIENTO: Record<TipoMantenimiento, string> = {
  revision: 'Revisión',
  averia: 'Avería',
  itv: 'ITV',
  otro: 'Otro',
};

export const CARACTERISTICAS: Record<Caracteristica, string> = {
  refrigerado: 'Refrigerado',
  rampa: 'Rampa',
  isotermo: 'Isotermo',
};

export const SITUACIONES_ASIGNACION: Record<SituacionAsignacion, string> = {
  vigente: 'En curso',
  futura: 'Prevista',
  terminada: 'Terminada',
};

/** 2026-12-16 → 16/12/2026 */
export function fecha(iso: string | null | undefined): string {
  if (!iso) return '';
  const [a, m, d] = iso.slice(0, 10).split('-');
  return d && m && a ? `${d}/${m}/${a}` : iso;
}

/** RFC 3339 (UTC) → «16/12/2026 08:00» en la hora local. */
export function fechaHora(iso: string | null | undefined): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const dos = (n: number) => String(n).padStart(2, '0');
  return `${dos(d.getDate())}/${dos(d.getMonth() + 1)}/${d.getFullYear()} ${dos(d.getHours())}:${dos(d.getMinutes())}`;
}

/** Valor de un `<input type="datetime-local">` (hora local) → RFC 3339 en UTC; vacío → null. */
export function aUtc(local: string): string | null {
  if (!local) return null;
  const d = new Date(local);
  return Number.isNaN(d.getTime()) ? null : d.toISOString().replace(/\.\d{3}Z$/, 'Z');
}

/** 18050 → «180,50 €» */
export function euros(cent: number | null | undefined, moneda = 'EUR'): string {
  if (cent === null || cent === undefined) return '';
  return (cent / 100).toLocaleString('es-ES', { style: 'currency', currency: moneda });
}

/** 12345 → «12.345 km» */
export function km(n: number | null | undefined): string {
  return n === null || n === undefined ? '' : `${n.toLocaleString('es-ES')} km`;
}

/** Días que faltan hasta `iso` (negativo si ya pasó). */
export function diasHasta(iso: string | null | undefined, hoy = new Date()): number | null {
  if (!iso) return null;
  const base = Date.UTC(hoy.getFullYear(), hoy.getMonth(), hoy.getDate());
  return Math.round((Date.parse(`${iso.slice(0, 10)}T00:00:00Z`) - base) / 86_400_000);
}

/** Aviso corto para una fecha de revisión o ITV: «vencida», «en 5 días» o null si queda lejos. */
export function urgencia(iso: string | null | undefined, plazo = 15, hoy = new Date()): string | null {
  const d = diasHasta(iso, hoy);
  if (d === null || d > plazo) return null;
  if (d < 0) return 'vencida';
  if (d === 0) return 'hoy';
  return d === 1 ? 'mañana' : `en ${d} días`;
}

/** Nombre de cada campo en los mensajes de error del servidor. */
export const NOMBRES_CAMPO: Record<string, string> = {
  matricula: 'Matrícula', marca: 'Marca', modelo: 'Modelo', carga_max_kg: 'Carga máxima', volumen_max_m3: 'Volumen',
  caracteristicas: 'Características', kilometros: 'Kilómetros', taller_id: 'Taller', proxima_revision: 'Próxima revisión',
  proxima_itv: 'Próxima ITV', situacion: 'Situación', nombre: 'Nombre', documento_fiscal: 'NIF', telefono: 'Teléfono', email: 'Correo',
  vehiculo_id: 'Vehículo', tipo: 'Tipo', entrada: 'Entrada', salida: 'Salida', coste_cent: 'Coste', moneda: 'Moneda',
  descripcion: 'Descripción', empleado_id: 'Repartidor', desde: 'Desde', hasta: 'Hasta', motivo: 'Motivo', fichero: 'Fichero',
  cambios: 'Cambios', codigo: 'Código', base: 'Base', ruta_fija_id: 'Ruta fija', puntos: 'Puntos', direccion: 'Dirección',
  punto_id: 'Punto', ruta_id: 'Ruta del día', fecha: 'Fecha', observaciones: 'Observaciones', referencia: 'Referencia', datos: 'Datos',
};

/** Mensaje de error para la pantalla y el campo que lo causa (si el servidor lo nombra). */
export function errorFlota(e: unknown): { campo: string | null; texto: string } {
  const err = toApiError(e);
  const campo = Object.keys(err.fieldErrors)[0] ?? null;
  if (!campo) return { campo: null, texto: err.detail || err.title };
  const msg = err.fieldErrors[campo][0].replace(/^dato no válido en «[^»]*»:\s*/, '');
  return { campo, texto: `${NOMBRES_CAMPO[campo] ?? campo}: ${msg}` };
}
