import { User } from '../../core/auth/auth.models';

export type AccionDoc = 'ver' | 'crear' | 'modificar' | 'dar_baja' | 'eliminar';

const PERMISO: Record<AccionDoc, string> = {
  ver: 'docs.documentos_ver',
  crear: 'docs.documentos_crear',
  modificar: 'docs.documentos_modificar',
  dar_baja: 'docs.documentos_dar_baja',
  eliminar: 'docs.documentos_eliminar',
};

/** Roles con ámbito «Todos» en la matriz para todos los permisos de documentos. */
const ROLES_TODOS = ['SUPERADMIN', 'ADMIN'];

/**
 * Si el usuario puede hacer `accion` en los documentos del departamento `departamento`, según la
 * matriz aprobada (docs/requisitos/permisos/matriz-permisos.csv) y §8.1:
 *   - los permisos de documentos se dan por departamento propietario de la carpeta (P-16);
 *   - administración y superadministración actúan en todos (P-07);
 *   - el jefe de departamento consulta los de todos y modifica solo los del suyo (P-03, RN-24);
 *   - el resto trabaja solo con su departamento (P-02).
 *
 * [PROVISIONAL] La sesión solo dice qué permisos tiene el usuario, no su ámbito, así que el ámbito
 * se deduce de sus roles. Sirve solo para ocultar botones: quien decide es el servidor (RNF-05), y
 * si un administrador concede un ámbito distinto, el servidor manda y la pantalla enseña su error.
 */
export function puedeDoc(user: User | null, accion: AccionDoc, departamento: string | null | undefined): boolean {
  if (!user || !user.permissions.includes(PERMISO[accion])) return false;
  if (user.isSuperAdmin || user.roles.some((r) => ROLES_TODOS.includes(r))) return true;
  if (accion === 'ver' && user.roles.includes('JEFE_DEPTO')) return true;
  return !!departamento && user.roleAssignments.some((a) => a.department === departamento);
}

/** Departamentos en los que puede crear carpetas raíz (los de sus roles, o todos si es administración). */
export function departamentosParaCrear(user: User | null, todos: readonly string[]): string[] {
  if (!user || !user.permissions.includes(PERMISO.crear)) return [];
  if (user.isSuperAdmin || user.roles.some((r) => ROLES_TODOS.includes(r))) return [...todos];
  return [...new Set(user.roleAssignments.map((a) => a.department).filter((d): d is string => !!d))];
}
