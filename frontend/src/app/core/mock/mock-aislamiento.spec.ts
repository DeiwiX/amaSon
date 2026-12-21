import { MockBackend } from './mock-backend';

const MARCA = '«cambiado por otra prueba»';

/** Todos los objetos y listas que se alcanzan desde el simulado, con el camino para llegar a cada uno. */
function recorrer(raiz: object): Map<object, string> {
  const vistos = new Map<object, string>();
  const pendientes: [unknown, string][] = [[raiz, 'backend']];
  while (pendientes.length) {
    const [valor, camino] = pendientes.pop()!;
    if (valor === null || typeof valor !== 'object' || vistos.has(valor)) continue;
    vistos.set(valor, camino);
    const hijos: [string, unknown][] =
      valor instanceof Map
        ? [...valor.entries()].map(([k, v]) => [String(k), v])
        : Object.entries(valor);
    for (const [clave, hijo] of hijos) pendientes.push([hijo, `${camino}.${clave}`]);
  }
  return vistos;
}

/** Hace lo que haría una prueba descuidada: cambia todos los textos y añade algo a todas las listas. */
function ensuciar(backend: MockBackend): void {
  for (const objeto of recorrer(backend).keys()) {
    if (
      Object.isFrozen(objeto) ||
      objeto instanceof Map ||
      objeto instanceof Set ||
      objeto instanceof Date
    )
      continue;
    if (Array.isArray(objeto)) {
      objeto.push(MARCA);
      continue;
    }
    for (const [clave, valor] of Object.entries(objeto)) {
      if (typeof valor === 'string') (objeto as Record<string, unknown>)[clave] = MARCA;
    }
  }
}

/** Caminos de un simulado nuevo donde se ve lo que cambió el anterior. */
function restos(backend: MockBackend): string[] {
  const caminos: string[] = [];
  for (const [objeto, camino] of recorrer(backend)) {
    if (objeto instanceof Map || objeto instanceof Set) continue;
    for (const [clave, valor] of Object.entries(objeto))
      if (valor === MARCA) caminos.push(`${camino}.${clave}`);
  }
  return caminos;
}

/**
 * QA · núcleo del frontend (T-FE-N06). Cada prueba crea su simulado (TestBed lo vuelve a crear) y no
 * debe ver lo que cambió la anterior: si dos simulados comparten objetos de los datos de partida, una
 * prueba que cambie un pedido o un usuario rompe otras según el orden en que se ejecuten.
 */
describe('simulado aislado entre pruebas (T-FE-N06)', () => {
  it('un simulado nuevo no ve nada de lo que cambió el anterior (T-FE-N06)', () => {
    ensuciar(new MockBackend());
    expect(restos(new MockBackend())).toEqual([]);
  });

  it('reset() deja el simulado como recién creado aunque la prueba lo haya cambiado todo (T-FE-N06)', () => {
    const backend = new MockBackend();
    ensuciar(backend);
    backend.reset();
    expect(restos(backend)).toEqual([]);
  });
});
