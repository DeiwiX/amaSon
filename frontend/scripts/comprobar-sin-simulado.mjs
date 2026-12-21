// QA · núcleo del frontend (T-FE-N09): el backend simulado (src/app/core/mock/) no entra en la
// compilación de producción, en la de los ejecutables conectados ni en la de `servidor` (CLAUDE.md §7).
// Compila cada configuración con mapas de código en una carpeta temporal y mira qué ficheros fuente
// han acabado en el paquete: si alguno es de core/mock/, el simulado ha entrado. Para comprobar que
// la comprobación sirve, la compilación de demostración sí debe llevarlo.
// Uso, desde frontend\:  npm run comprobar:sin-simulado
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** Configuración de angular.json → ¿debe llevar el simulado? */
const CONFIGURACIONES = {
  production: false,
  conectado: false,
  servidor: false,
  'demo-local': true,
};

function ficheros(carpeta, extension) {
  return readdirSync(carpeta).flatMap((nombre) => {
    const ruta = join(carpeta, nombre);
    if (statSync(ruta).isDirectory()) return ficheros(ruta, extension);
    return nombre.endsWith(extension) ? [ruta] : [];
  });
}

/** Ficheros de core/mock/ que han entrado en el paquete, según sus mapas de código. */
function delSimulado(salida) {
  const fuentes = new Set();
  for (const mapa of ficheros(salida, '.js.map')) {
    for (const fuente of JSON.parse(readFileSync(mapa, 'utf8')).sources ?? []) {
      if (fuente.replaceAll('\\', '/').includes('src/app/core/mock/')) fuentes.add(fuente);
    }
  }
  return [...fuentes].sort();
}

const base = mkdtempSync(join(tmpdir(), 'amason-sin-simulado-'));
let fallos = 0;
try {
  for (const [configuracion, debeLlevarlo] of Object.entries(CONFIGURACIONES)) {
    const salida = join(base, configuracion);
    execFileSync(
      'npx',
      ['ng', 'build', '--configuration', configuracion, '--source-map', '--output-path', salida],
      { stdio: 'ignore', shell: true },
    );
    const mapas = ficheros(salida, '.js.map').length;
    if (!mapas) throw new Error(`${configuracion}: la compilación no ha dejado mapas de código`);
    const fuentes = delSimulado(salida);
    const lleva = fuentes.length > 0;
    const bien = lleva === debeLlevarlo;
    if (!bien) fallos++;
    console.log(
      `${bien ? 'bien ' : 'MAL  '} ${configuracion}: ${lleva ? `lleva el simulado (${fuentes.length} ficheros)` : 'no lleva el simulado'}${debeLlevarlo ? ', como debe' : ''}`,
    );
    if (!bien && lleva) for (const f of fuentes) console.log(`        ${f}`);
  }
} finally {
  rmSync(base, { recursive: true, force: true });
}
process.exit(fallos ? 1 : 0);
