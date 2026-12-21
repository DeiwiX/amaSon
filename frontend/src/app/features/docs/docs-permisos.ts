import { User } from '../../core/auth/auth.models';

/** Nivel de privilegio en una carpeta (RF-149, ADR-0024). */
export type Nivel = 'oculto' | 'leer' | 'escribir' | 'gestionar';

export const NIVELES: readonly Nivel[] = ['oculto', 'leer', 'escribir', 'gestionar'];

/** Lo que se puede hacer en la gestión documental; cada acción pide un nivel en la carpeta. */
export type AccionDoc = 'ver' | 'crear' | 'modificar' | 'dar_baja' | 'gestionar' | 'eliminar';

/**
 * Nivel que pide cada acción: ver, leer; subir, modificar y enviar documentos a la papelera,
 * escribir; renombrar, mover o enviar carpetas a la papelera y conceder privilegios, gestionar;
 * eliminar para siempre, gestionar y además el permiso `docs.documentos_eliminar` (P-08).
 */
const NIVEL_DE: Record<AccionDoc, Nivel> = {
  ver: 'leer',
  crear: 'escribir',
  modificar: 'escribir',
  dar_baja: 'escribir',
  gestionar: 'gestionar',
  eliminar: 'gestionar',
};

/** Qué significa cada nivel, para el panel de privilegios (RF-149). */
export const NIVEL_TEXTO: Record<Nivel, { nombre: string; ayuda: string }> = {
  oculto: { nombre: 'Oculto', ayuda: 'No ve la carpeta ni lo que hay dentro' },
  leer: { nombre: 'Leer', ayuda: 'Ve y descarga los documentos' },
  escribir: { nombre: 'Escribir', ayuda: 'Además crea subcarpetas, sube documentos y versiones nuevas; renombra, mueve y manda a la papelera solo lo suyo' },
  gestionar: { nombre: 'Gestionar', ayuda: 'Además toca lo de otros, renombra, mueve y borra carpetas y da privilegios' },
};

/** Si `nivel` llega a `requerido`. */
export function llega(nivel: Nivel | null | undefined, requerido: Nivel): boolean {
  return NIVELES.indexOf(nivel ?? 'oculto') >= NIVELES.indexOf(requerido);
}

/** Administración y superadministración lo ven y lo gestionan todo (RF-149). */
export function esAdministracion(user: Pick<User, 'isSuperAdmin' | 'roles'> | null): boolean {
  return !!user && (user.isSuperAdmin || user.roles.includes('ADMIN'));
}

/**
 * Si el usuario puede hacer `accion` en una carpeta (o en un documento de ella) en la que tiene el
 * nivel `nivel`, que el servidor manda con cada carpeta y documento (RF-149). La gestión
 * documental la usa quien tiene `docs.documentos_ver` en la matriz. Sirve solo para ocultar
 * botones: quien decide es el servidor (RNF-05).
 */
export function puedeDoc(user: User | null, accion: AccionDoc, nivel: Nivel | null | undefined): boolean {
  if (!user || !user.permissions.includes('docs.documentos_ver')) return false;
  if (accion === 'eliminar' && !user.permissions.includes('docs.documentos_eliminar')) return false;
  return llega(nivel, NIVEL_DE[accion]);
}

/** Departamentos en los que puede crear carpetas raíz: todos para administración y ninguno para los demás (RF-149). */
export function departamentosParaCrear(user: User | null, todos: readonly string[]): string[] {
  return esAdministracion(user) && user!.permissions.includes('docs.documentos_ver') ? [...todos] : [];
}

/** A quién se da un privilegio. */
export type Destinatario = { usuario_id: string } | { rol: string; departamento?: string | null };

/** Asignación de privilegio en una carpeta, para calcular niveles (la usa el backend simulado). */
export interface AsignacionNivel {
  carpeta_id: string;
  usuario_id?: string | null;
  rol?: string | null;
  departamento?: string | null;
  nivel: Nivel;
}

/**
 * Nivel efectivo de un usuario en una carpeta, con la misma regla que el servidor
 * (backend/modulos/docs/src/privilegios.rs): manda la asignación más cercana subiendo hacia la raíz;
 * en una carpeta, la personal pesa más que las de sus roles y, entre roles, gana la mayor. Sin
 * ninguna, oculto. Administración, gestionar.
 */
export function nivelEn(
  user: Pick<User, 'id' | 'isSuperAdmin' | 'roles' | 'roleAssignments'>,
  carpetaId: string | null | undefined,
  padreDe: (id: string) => string | null | undefined,
  asignaciones: readonly AsignacionNivel[],
): Nivel {
  if (esAdministracion(user)) return 'gestionar';
  let actual = carpetaId ?? null;
  for (let pasos = 0; actual && pasos < 64; pasos++) {
    const aqui = asignaciones.filter((a) => a.carpeta_id === actual);
    const personal = aqui.find((a) => a.usuario_id && a.usuario_id === user.id);
    if (personal) return personal.nivel;
    const deRoles = aqui
      .filter((a) => a.rol && user.roleAssignments.some((r) => r.role === a.rol && (!a.departamento || r.department === a.departamento)))
      .map((a) => a.nivel);
    if (deRoles.length) return deRoles.reduce((m, n) => (llega(n, m) ? n : m));
    actual = padreDe(actual) ?? null;
  }
  return 'oculto';
}
