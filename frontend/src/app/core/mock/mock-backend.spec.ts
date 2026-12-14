import { vanOnRoute } from './mock-backend';

describe('vanOnRoute (furgoneta simulada)', () => {
  it('avanza a 30 km/h reales: unos 33 m cada 4 s', () => {
    const a = vanOnRoute(0);
    const b = vanOnRoute(4_000);
    expect(a.metersLeft - b.metersLeft).toBeCloseTo(33.3, 0);
  });

  it('la ruta pendiente empieza en la posición de la furgoneta y acaba en el destino', () => {
    const r = vanOnRoute(60_000);
    expect(r.rest[r.rest.length - 1]).toEqual([37.3842, -6.004]);
    expect(r.metersLeft).toBeGreaterThan(0);
  });
});
