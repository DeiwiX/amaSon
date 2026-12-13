// Genera src/app/core/auth/matriz-permisos.ts a partir de la matriz aprobada del repositorio
// (docs/requisitos/permisos/matriz-permisos.csv). Uso, desde frontend/: npm run permisos
//
// PROVISIONAL: GET /api/v1/ident/sesion devuelve los roles del usuario pero no sus permisos.
// Mientras el backend no los envíe, el frontend los deduce de esta matriz SOLO para decidir qué
// menús enseña. El servidor vuelve a comprobar cada permiso (RF-14, RF-16), así que un error aquí
// solo muestra u oculta una opción, nunca da acceso.
import { readFileSync, writeFileSync } from 'node:fs';

const csv = readFileSync(new URL('../../docs/requisitos/permisos/matriz-permisos.csv', import.meta.url), 'utf8').replace(/^﻿/, '');
const [cabecera, ...filas] = csv.trim().split(/\r?\n/).map((l) => l.split(';'));

// Columna de la matriz → código de rol del backend (ident_rol.codigo).
const ROLES = {
  Administrador: 'ADMIN', Administrativo: 'ADMINISTRATIVO', 'Jefe de departamento': 'JEFE_DEPTO', Compras: 'COMPRAS',
  Ventas: 'VENTAS', Contabilidad: 'CONTABILIDAD', 'Logística': 'LOGISTICA', 'Almacén': 'ALMACEN',
  Repartidor: 'REPARTIDOR', Cliente: 'CLIENTE', Comercio: 'COMERCIO',
};
const iPermiso = cabecera.indexOf('Permiso');
const porRol = Object.fromEntries(Object.values(ROLES).map((r) => [r, []]));
const todos = [];
for (const fila of filas) {
  const permiso = fila[iPermiso];
  if (!permiso) continue;
  todos.push(permiso);
  cabecera.forEach((col, i) => {
    if (ROLES[col] && fila[i]?.trim()) porRol[ROLES[col]].push(permiso);
  });
}
for (const col of Object.keys(ROLES)) if (!cabecera.includes(col)) throw new Error(`La matriz no tiene la columna «${col}»`);

const ts = `// GENERADO por scripts/permisos-desde-matriz.mjs a partir de docs/requisitos/permisos/matriz-permisos.csv.
// No lo edites a mano: cambia la matriz y ejecuta \`npm run permisos\`.
// PROVISIONAL hasta que GET /api/v1/ident/sesion devuelva los permisos del usuario (ver docs/INTEGRACION.md).

/** Todos los permisos del catálogo aprobado (el superadministrador los tiene todos). */
export const TODOS_LOS_PERMISOS: readonly string[] = ${JSON.stringify(todos)};

/** Permisos de cada rol según la matriz (cualquier alcance: todos, su departamento o lo suyo). */
export const PERMISOS_POR_ROL: Readonly<Record<string, readonly string[]>> = ${JSON.stringify(porRol, null, 2)};
`;
writeFileSync(new URL('../src/app/core/auth/matriz-permisos.ts', import.meta.url), ts);
console.log(`${todos.length} permisos, ${Object.keys(porRol).length} roles → src/app/core/auth/matriz-permisos.ts`);
