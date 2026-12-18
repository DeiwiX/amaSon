import { desdeRutaApi, rutaDelDia } from './reparto.api';

const ruta = (id: string, fecha: string, estado: 'planificada' | 'en_curso' | 'finalizada' | 'cancelada') =>
  ({ id, fecha, estado, paradas: [] });

describe('Mi reparto con el servidor real', () => {
  it('elige la ruta en curso, luego la de hoy y luego la próxima planificada', () => {
    const hoy = '2026-12-18';
    expect(rutaDelDia([ruta('a', '2026-12-17', 'finalizada'), ruta('b', '2026-12-16', 'en_curso')], hoy)?.id).toBe('b');
    expect(rutaDelDia([ruta('a', '2026-12-17', 'finalizada'), ruta('c', hoy, 'planificada')], hoy)?.id).toBe('c');
    expect(rutaDelDia([ruta('d', '2026-12-20', 'planificada'), ruta('e', '2026-12-19', 'planificada')], hoy)?.id).toBe('e');
    expect(rutaDelDia([ruta('f', hoy, 'cancelada')], hoy)).toBeNull();
  });

  it('convierte las paradas del servidor y las ordena', () => {
    const r = desdeRutaApi({
      id: '1', fecha: '2026-12-18', estado: 'en_curso',
      paradas: [
        { id: '2', orden: 2, tipo: 'entrega', estado: 'pendiente', direccion: 'Calle B 2', destinatario: 'Ana', orden_codigo: 'ENV-2' },
        { id: '1', orden: 1, tipo: 'recogida', estado: 'completada', direccion: null },
      ],
    });
    expect(r.vehicle).toBeNull();
    expect(r.stops.map((s) => s.id)).toEqual(['1', '2']);
    expect(r.stops[1].recipient.name).toBe('Ana');
    expect(r.stops[1].packages[0].tracking).toBe('ENV-2');
    expect(r.stops[0].packages).toEqual([]);
  });
});
