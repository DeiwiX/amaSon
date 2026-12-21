import { conContenidos } from '../../core/contenidos/contenidos';
import { toApiError } from '../../core/api/api-error';
import type { EstadoAusencia, TipoAusencia, TipoDocumento, Turno } from './rrhh.api';

/**
 * Textos de «Plantilla» y «Mi ficha», con claves `pantalla.elemento` (RF-139, RN-27, ADR-0012).
 * Copia de respaldo en castellano (RN-27). Los textos vigentes llegan de
 * `/contenidos` y se editan desde la aplicación (RF-140).
 */
export const TEXTOS_RRHH = conContenidos({
  'plantilla.titulo': 'Plantilla',
  'plantilla.aviso':
    'Datos personales y laborales de la plantilla. Solo los ve quien tiene el permiso, y cada consulta de una ficha queda apuntada en la auditoría. ' +
    'Pendiente de validación legal (PI-112): de momento se trabaja con datos ficticios.',
  'plantilla.pestana_empleados': 'Empleados',
  'plantilla.pestana_horarios': 'Horarios',
  'plantilla.pestana_ausencias': 'Ausencias',
  'plantilla.pestana_calendario': 'Calendario',
  'plantilla.nueva_ficha': 'Nueva ficha',
  'plantilla.vacio_empleados': 'No hay empleados con esos filtros.',
  'plantilla.vacio_horarios': 'No hay horarios que enseñar.',
  'plantilla.vacio_ausencias': 'No hay ausencias con esos filtros.',
  'plantilla.vacio_calendario': 'Nadie está de vacaciones ni ausente este mes.',
  'plantilla.calendario_ayuda': 'Vacaciones y ausencias aprobadas. El motivo de una ausencia no se enseña: solo que la persona no está.',
  'plantilla.horario_ayuda': 'El horario nuevo se aplica desde la fecha que elijas; los días anteriores conservan el que tenían.',
  'plantilla.registrar_ausencia': 'Registrar una ausencia',
  'plantilla.registrar_ayuda': 'Lo que registra administración queda aprobado. Las solicitudes de los empleados llegan aquí para aprobarlas o rechazarlas.',
  'ficha.documentos': 'Contratos y nóminas',
  'ficha.documentos_vacio': 'Sin documentos archivados.',
  'ficha.baja_ayuda': 'La baja conserva la ficha, su horario y sus documentos; se puede reactivar.',
  'ficha.eliminar_ayuda': 'Eliminar borra la ficha para siempre. Solo se puede si está de baja y no tiene documentos archivados.',
  'ficha.cuenta': 'Cuenta con la que entra (opcional)',
  'ficha.cuenta_ninguna': 'Sin cuenta',
  'ficha.cuenta_ayuda': 'Al elegir la cuenta se rellenan solos el nombre, el correo y el departamento.',
  'alta_ficha.crear': 'Crear también su ficha de empleado',
  'alta_ficha.ayuda':
    'Así le sale «Mi ficha» al entrar. El nombre, el correo y el departamento se copian de la cuenta; aquí solo faltan sus datos personales.',
  'alta_ficha.sin_permiso': 'La ficha de empleado la crea administración desde Plantilla.',
  'alta_ficha.nombre_completo': 'Escribe el nombre y al menos un apellido para crear la ficha.',
  'alta_ficha.departamento': 'Elige el departamento para crear la ficha.',
  'alta_ficha.cuenta_sin_ficha': 'La cuenta ya está creada, pero la ficha no se ha podido crear:',
  'alta_ficha.reintentar': 'Corrígelo y pulsa «Crear la ficha».',
  'cuenta.ficha_titulo': 'Ficha de empleado',
  'cuenta.ficha_abrir': 'Abrir y editar su ficha',
  'cuenta.sin_ficha': 'Esta cuenta no tiene ficha de empleado, así que no le sale «Mi ficha».',
  'cuenta.ficha_crear': 'Crear su ficha',
  'mi_ficha.titulo': 'Mi ficha',
  'mi_ficha.sin_ficha': 'Tu cuenta no está enlazada a ninguna ficha de empleado. Pídeselo a administración.',
  'mi_ficha.sin_ficha_admin': 'Tu cuenta no está enlazada a ninguna ficha de empleado. Puedes crearla desde Plantilla.',
  'mi_ficha.crear': 'Crear mi ficha',
  'mi_ficha.editar': 'Editar mis datos',
  'mi_ficha.pedir': 'Pedir vacaciones o un permiso',
  'mi_ficha.pedir_ayuda': 'La solicitud llega a administración, que la aprueba o la rechaza. Te llegará un aviso con la respuesta.',
  'mi_ficha.vacio_ausencias': 'No tienes vacaciones ni ausencias este año.',
  'mi_ficha.dias': 'días laborables de vacaciones aprobadas este año',
} as const);

export type ClaveRrhh = keyof typeof TEXTOS_RRHH;
export const tr = (k: ClaveRrhh): string => TEXTOS_RRHH[k];

export const TIPOS_AUSENCIA: Record<TipoAusencia, string> = {
  vacaciones: 'Vacaciones',
  permiso: 'Permiso',
  baja_medica: 'Baja médica',
  otro: 'Otro motivo',
};

export const ESTADOS_AUSENCIA: Record<EstadoAusencia, string> = {
  solicitada: 'Pendiente',
  aprobada: 'Aprobada',
  rechazada: 'Rechazada',
};

export const TIPOS_DOCUMENTO: Record<TipoDocumento, string> = {
  contrato: 'Contrato',
  nomina: 'Nómina',
  otro: 'Otro',
};

export const DIAS = ['Lunes', 'Martes', 'Miércoles', 'Jueves', 'Viernes', 'Sábado', 'Domingo'];
export const DIAS_CORTOS = ['L', 'M', 'X', 'J', 'V', 'S', 'D'];

/** «38 h 30 min» */
export function horas(minutos: number): string {
  const h = Math.floor(minutos / 60);
  const m = minutos % 60;
  return m ? `${h} h ${m} min` : `${h} h`;
}

/** Resumen del horario por días: «L–V 08:00–15:00», o día a día si cambian. */
export function resumenHorario(turnos: Turno[]): string {
  if (!turnos.length) return 'Sin horario';
  const porDia = new Map<number, string>();
  for (const t of turnos) {
    const prev = porDia.get(t.dia_semana);
    const tramo = `${t.hora_inicio}–${t.hora_fin}`;
    porDia.set(t.dia_semana, prev ? `${prev} y ${tramo}` : tramo);
  }
  const partes: string[] = [];
  let inicio = 0;
  const dias = [...porDia.keys()].sort();
  for (let i = 1; i <= dias.length; i++) {
    const seguido = i < dias.length && dias[i] === dias[i - 1] + 1 && porDia.get(dias[i]) === porDia.get(dias[inicio]);
    if (!seguido) {
      const a = DIAS_CORTOS[dias[inicio] - 1];
      const b = DIAS_CORTOS[dias[i - 1] - 1];
      partes.push(`${inicio === i - 1 ? a : `${a}–${b}`} ${porDia.get(dias[inicio])}`);
      inicio = i;
    }
  }
  return partes.join(' · ');
}

/** 2026-12-16 → 16/12/2026 */
export function fecha(iso: string | null | undefined): string {
  if (!iso) return '';
  const [a, m, d] = iso.slice(0, 10).split('-');
  return d && m && a ? `${d}/${m}/${a}` : iso;
}

export function tamano(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** Guarda un fichero descargado con su nombre. */
export function guardarFichero(blob: Blob, nombre: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = nombre;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** Nombre de cada campo en los mensajes de error del servidor. */
export const NOMBRES_CAMPO: Record<string, string> = {
  nombre: 'Nombre', apellidos: 'Apellidos', documento_identidad: 'DNI o NIE', email_corporativo: 'Correo corporativo',
  telefono: 'Teléfono', linea1: 'Dirección', linea2: 'Piso, puerta…', codigo_postal: 'Código postal', localidad: 'Localidad',
  provincia: 'Provincia', pais: 'País', departamento: 'Departamento', sector: 'Sector', puesto: 'Puesto',
  permiso_conducir: 'Permiso de conducir', usuario_id: 'Cuenta enlazada', motivo: 'Motivo', tipo: 'Tipo', desde: 'Desde',
  hasta: 'Hasta', vigente_desde: 'Desde', turnos: 'Turnos', periodo: 'Mes de la nómina', fichero: 'Fichero', empleado_id: 'Empleado',
};

/** Mensaje de error para la pantalla y el campo que lo causa (si el servidor lo nombra). */
export function errorRrhh(e: unknown): { campo: string | null; texto: string } {
  const err = toApiError(e);
  const campo = Object.keys(err.fieldErrors)[0] ?? null;
  if (!campo) return { campo: null, texto: err.detail || err.title };
  // El servidor ya nombra el campo («dato no válido en «telefono»: …»): se cambia por su nombre visible.
  const msg = err.fieldErrors[campo][0].replace(/^dato no válido en «[^»]*»:\s*/, '');
  return { campo, texto: `${NOMBRES_CAMPO[campo] ?? campo}: ${msg}` };
}
