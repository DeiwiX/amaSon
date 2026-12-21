import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { provideApi } from '../api/provide-api';
import { MockBackend } from './mock-backend';
import { MOCK_SETUP } from './mock-setup';

const MARCA = '«cambiado por otra prueba»';
const NUMERO_MARCA = -424242.42;

/** Todos los objetos y listas que se alcanzan desde el simulado, con el camino para llegar a cada uno. */
function recorrer(raiz: object): Map<object, string> {
  const vistos = new Map<object, string>();
  const pendientes: [unknown, string][] = [[raiz, 'backend']];
  while (pendientes.length) {
    const [valor, camino] = pendientes.pop()!;
    if (valor === null || typeof valor !== 'object' || vistos.has(valor)) continue;
    vistos.set(valor, camino);
    const hijos: [string, unknown][] =
      valor instanceof Map || valor instanceof Set
        ? [...valor.entries()].map(([k, v]) => [String(k), v])
        : Object.entries(valor);
    for (const [clave, hijo] of hijos) pendientes.push([hijo, `${camino}.${clave}`]);
  }
  return vistos;
}

/**
 * Hace lo que haría una prueba descuidada con todo lo que alcanza: cambia textos, números y sí/no,
 * añade algo a las listas y a los mapas.
 */
function ensuciar(backend: MockBackend): void {
  for (const objeto of recorrer(backend).keys()) {
    if (Object.isFrozen(objeto) || objeto instanceof Date) continue;
    if (Array.isArray(objeto)) {
      objeto.push(MARCA);
      continue;
    }
    if (objeto instanceof Set) {
      objeto.add(MARCA);
      continue;
    }
    if (objeto instanceof Map) {
      objeto.set(MARCA, MARCA);
      continue;
    }
    const registro = objeto as Record<string, unknown>;
    for (const [clave, valor] of Object.entries(registro)) {
      if (typeof valor === 'string') registro[clave] = MARCA;
      else if (typeof valor === 'number') registro[clave] = NUMERO_MARCA;
      else if (typeof valor === 'boolean') registro[clave] = !valor;
    }
  }
}

/** Foto de los datos de un simulado: sin funciones y con mapas y conjuntos a la vista. */
function foto(backend: MockBackend): unknown {
  return JSON.parse(
    JSON.stringify(backend, (_clave, valor) => {
      if (typeof valor === 'function') return undefined;
      if (valor instanceof Map) return Object.fromEntries(valor);
      if (valor instanceof Set) return [...valor];
      return valor;
    }),
  );
}

/**
 * Lo que la comparación no mira, con su motivo:
 * - `latencyMs` es configuración, no datos: cada prueba la fija al crear su simulado.
 * - `reparto.seq` (contador de autorizaciones) no vuelve a 0 con reset(): observación del informe
 *   (§5.4), pendiente del responsable del simulado de reparto. No hace que una prueba vea datos de otra.
 */
const SIN_COMPARAR = new Set(['backend.latencyMs', 'backend.reparto.seq']);

/** Caminos donde dos fotos no coinciden (los 20 primeros, para que el fallo se pueda leer). */
function diferencias(a: unknown, b: unknown, camino = 'backend', salida: string[] = []): string[] {
  if (salida.length >= 20 || SIN_COMPARAR.has(camino)) return salida;
  if (a !== null && b !== null && typeof a === 'object' && typeof b === 'object') {
    const claves = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const k of claves)
      diferencias(
        (a as Record<string, unknown>)[k],
        (b as Record<string, unknown>)[k],
        `${camino}.${k}`,
        salida,
      );
  } else if (a !== b) salida.push(`${camino}: ${JSON.stringify(a)} → ${JSON.stringify(b)}`);
  return salida;
}

/**
 * QA · núcleo del frontend (T-FE-N06). Cada prueba crea su simulado (TestBed lo vuelve a crear) y no
 * debe ver lo que cambió la anterior: si dos simulados comparten objetos de los datos de partida, una
 * prueba que cambie un pedido o un usuario rompe otras según el orden en que se ejecuten. Con el reloj
 * parado, un simulado recién creado es siempre igual a otro, así que se compara dato a dato.
 */
describe('simulado aislado entre pruebas (T-FE-N06)', () => {
  const AHORA = new Date('2026-12-21T09:00:00Z');
  /**
   * Foto de referencia, tomada una sola vez antes de que ninguna prueba ensucie nada: si se tomara en
   * cada prueba, un fallo de aislamiento podría dejarla ya sucia y ocultarse en las pruebas siguientes.
   */
  let limpio: unknown;
  beforeAll(() => {
    vi.useFakeTimers();
    vi.setSystemTime(AHORA);
    limpio = foto(new MockBackend());
    vi.useRealTimers();
  });

  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(AHORA);
  });
  afterEach(() => vi.useRealTimers());

  it('dos simulados recién creados tienen los mismos datos (control de la comparación) (T-FE-N06)', () => {
    expect(diferencias(foto(new MockBackend()), foto(new MockBackend()))).toEqual([]);
  });

  it('un simulado nuevo no ve nada de lo que cambió el anterior (T-FE-N06)', () => {
    ensuciar(new MockBackend());
    expect(diferencias(limpio, foto(new MockBackend()))).toEqual([]);
  });

  it('reset() deja el simulado como recién creado aunque la prueba lo haya cambiado todo (T-FE-N06)', () => {
    const backend = new MockBackend();
    ensuciar(backend);
    backend.reset();
    expect(diferencias(limpio, foto(backend))).toEqual([]);
  });

  it('como en las pruebas de pantalla: tras ensuciar el de una prueba, la siguiente recibe uno limpio (T-FE-N06)', () => {
    const preparar = () =>
      TestBed.configureTestingModule({
        providers: [
          provideRouter([]),
          provideApi({ production: false, apiBaseUrl: '/api/v1', mockBackend: MOCK_SETUP }),
        ],
      });
    preparar();
    const dePrimera = TestBed.inject(MockBackend);
    ensuciar(dePrimera);
    TestBed.resetTestingModule(); // lo que hace Angular entre una prueba y la siguiente
    preparar();
    const deSegunda = TestBed.inject(MockBackend);
    expect(deSegunda).not.toBe(dePrimera);
    expect(diferencias(limpio, foto(deSegunda))).toEqual([]);
  });

  it('la prueba de verdad ensucia: sin reset() se ven los cambios (control de la comparación) (T-FE-N06)', () => {
    const backend = new MockBackend();
    ensuciar(backend);
    expect(diferencias(limpio, foto(backend)).length).toBeGreaterThan(0);
  });
});
