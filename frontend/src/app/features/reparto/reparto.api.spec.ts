import { desdeRutaApi, intentoReal, rutaDelDia } from './reparto.api';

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

  it('manda la prueba de entrega o el intento sin firma al servidor', () => {
    const base = { result: 'entregado' as const, receiverName: 'Ana', receiverIsRecipient: true, docType: 'dni' as const,
      docNumber: '12345678Z', signature: 'data:image/png;base64,AAA' };
    expect(intentoReal(base)).toEqual({
      resultado: 'entregado', observaciones: null,
      prueba: { nombre: 'Ana', es_destinatario: true, autorizacion: null, documento_tipo: 'dni', documento_numero: '12345678Z', firma: 'data:image/png;base64,AAA' },
    });
    expect(intentoReal({ ...base, receiverIsRecipient: false, authorization: 'Por teléfono' })['prueba'])
      .toEqual(expect.objectContaining({ es_destinatario: false, autorizacion: 'Por teléfono' }));
    expect(intentoReal({ ...base, refusedToSign: true, notes: 'No quiere' })).toEqual({ resultado: 'sin_firma', observaciones: 'No quiere' });
    expect(intentoReal({ result: 'ausente' })).toEqual({ resultado: 'ausente', observaciones: null });
  });
});
