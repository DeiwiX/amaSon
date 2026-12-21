// QA · núcleo del frontend (T-FE-N09): el backend simulado (core/mock/) no entra en la compilación de
// producción, en la de los ejecutables conectados ni en la de `servidor` (CLAUDE.md §7).
// Compila cada configuración en una carpeta temporal y busca en el JavaScript datos que solo tiene
// el simulado. Para comprobar que la búsqueda sirve, la compilación de demostración sí debe llevarlos.
// Uso, desde frontend\:  npm run comprobar:sin-simulado
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** Datos ficticios que solo están en core/mock/ (una cuenta y un bulto de la ruta de prueba). */
const MARCAS = ['irene.vidal@amason.es', 'QR-AMS-2038'];
/** Configuración de angular.json → ¿debe llevar el simulado? */
const CONFIGURACIONES = {
  production: false,
  conectado: false,
  servidor: false,
  'demo-local': true,
};

function ficherosJs(carpeta) {
  return readdirSync(carpeta).flatMap((nombre) => {
    const ruta = join(carpeta, nombre);
    if (statSync(ruta).isDirectory()) return ficherosJs(ruta);
    return nombre.endsWith('.js') ? [ruta] : [];
  });
}

const base = mkdtempSync(join(tmpdir(), 'amason-sin-simulado-'));
let fallos = 0;
try {
  for (const [configuracion, debeLlevarlo] of Object.entries(CONFIGURACIONES)) {
    const salida = join(base, configuracion);
    execFileSync(
      'npx',
      ['ng', 'build', '--configuration', configuracion, '--output-path', salida],
      {
        stdio: 'ignore',
        shell: true,
      },
    );
    const conSimulado = ficherosJs(salida).filter((f) =>
      MARCAS.some((m) => readFileSync(f, 'utf8').includes(m)),
    );
    const lleva = conSimulado.length > 0;
    const bien = lleva === debeLlevarlo;
    if (!bien) fallos++;
    console.log(
      `${bien ? 'bien ' : 'MAL  '} ${configuracion}: ${lleva ? 'lleva' : 'no lleva'} el simulado${debeLlevarlo ? ' (debe llevarlo)' : ''}`,
    );
  }
} finally {
  rmSync(base, { recursive: true, force: true });
}
process.exit(fallos ? 1 : 0);
