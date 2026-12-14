// Genera src/app/core/auth/matriz-permisos.ts a partir de la matriz aprobada del repositorio
// (docs/requisitos/permisos/matriz-permisos.csv). Uso, desde frontend/: npm run permisos
//
// GET /api/v1/ident/sesion devuelve los permisos vigentes del usuario. Esta matriz solo se usa
// para los módulos que responde el simulado (desarrollo y demo) y como catálogo del simulado.
// El servidor vuelve a comprobar cada permiso (RF-14, RF-16), así que un error aquí solo muestra
// u oculta una opción, nunca da acceso.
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
const iDescripcion = cabecera.indexOf('Descripción');
const iSensible = cabecera.indexOf('Sensible');
const catalogo = [];
const porRol = Object.fromEntries(Object.values(ROLES).map((r) => [r, []]));
const todos = [];
for (const fila of filas) {
  const permiso = fila[iPermiso];
  if (!permiso) continue;
  todos.push(permiso);
  catalogo.push({ codigo: permiso, modulo: permiso.split('.')[0], descripcion: fila[iDescripcion]?.trim() || null, sensible: fila[iSensible]?.trim() === 'Sí' });
  cabecera.forEach((col, i) => {
    if (ROLES[col] && fila[i]?.trim()) porRol[ROLES[col]].push(permiso);
  });
}
for (const col of Object.keys(ROLES)) if (!cabecera.includes(col)) throw new Error(`La matriz no tiene la columna «${col}»`);

const ts = `// GENERADO por scripts/permisos-desde-matriz.mjs a partir de docs/requisitos/permisos/matriz-permisos.csv.
// No lo edites a mano: cambia la matriz y ejecuta \`npm run permisos\`.
// Los permisos de verdad los envía GET /api/v1/ident/sesion; esto vale para lo simulado (ver docs/INTEGRACION.md).

/** Todos los permisos del catálogo aprobado (el superadministrador los tiene todos). */
export const TODOS_LOS_PERMISOS: readonly string[] = ${JSON.stringify(todos)};

/** Catálogo con descripción y si es sensible, como GET /api/v1/ident/permisos (lo usa el simulado). */
export const CATALOGO_PERMISOS: readonly { codigo: string; modulo: string; descripcion: string | null; sensible: boolean }[] = ${JSON.stringify(catalogo, null, 2)};

/** Permisos de cada rol según la matriz (cualquier alcance: todos, su departamento o lo suyo). */
export const PERMISOS_POR_ROL: Readonly<Record<string, readonly string[]>> = ${JSON.stringify(porRol, null, 2)};
`;
writeFileSync(new URL('../src/app/core/auth/matriz-permisos.ts', import.meta.url), ts);
console.log(`${todos.length} permisos, ${Object.keys(porRol).length} roles → src/app/core/auth/matriz-permisos.ts`);
