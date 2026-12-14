import { MockRepartoEscaneo as MockReparto } from './mock-reparto-escaneo';

const REPARTIDOR = ['reparto.mis_rutas_ver', 'reparto.mis_entregas_registrar'];
/** Una firma con forma de PNG en base64, como la que saca el recuadro de firma. */
const FIRMA = 'data:image/png;base64,' + 'iVBORw0KGgo'.repeat(30);
/** Receptor completo: nombre, DNI válido (letra de control correcta) y firma. [PROVISIONAL, PI-112] */
const RECEPTOR = { nombre: 'Laura Prueba', es_destinatario: true, documento_tipo: 'dni', documento_numero: '12345678Z', documento_metodo: 'manual', firma: FIRMA };

function leer(m: MockReparto, body: unknown, perms = REPARTIDOR) {
  return m.handle('POST', '/reparto/lecturas', body, '4', perms)!;
}

describe('MockReparto (escaneo de bultos, simulado)', () => {
  it('devuelve la hoja de ruta con los bultos de cada parada', () => {
    const r = new MockReparto().handle('GET', '/reparto/mi-ruta', null, '4', REPARTIDOR)!;
    expect(r.status).toBe(200);
    expect((r.body as { paradas: unknown[] }).paradas.length).toBe(3);
  });

  it('sin permiso responde 403', () => {
    expect(leer(new MockReparto(), { codigo_qr: 'AMS-2038-01', accion: 'cargar' }, ['reparto.mis_rutas_ver']).status).toBe(403);
  });

  it('valida el formato del código (422) y que esté en la ruta (404)', () => {
    const m = new MockReparto();
    expect(leer(m, { codigo_qr: 'albaran-7', accion: 'cargar' }).status).toBe(422);
    expect(leer(m, { codigo_qr: 'AMS-9999-01', accion: 'cargar' }).status).toBe(404);
  });

  it('carga, entrega y apunta cada lectura en la trazabilidad', () => {
    const m = new MockReparto();
    expect(leer(m, { codigo_qr: ' ams-2038-01 ', accion: 'cargar' }).status).toBe(200);
    expect(leer(m, { codigo_qr: 'AMS-2038-01', accion: 'cargar' }).status).toBe(409);
    expect(leer(m, { codigo_qr: 'AMS-2038-01', accion: 'entregar' }).status).toBe(422);
    const r = leer(m, { codigo_qr: 'AMS-2038-01', accion: 'entregar', receptor: RECEPTOR });
    expect(r.status).toBe(200);
    expect((r.body as { estado: string }).estado).toBe('recibido');
    expect(m.eventos.map((e) => e.estado)).toEqual(['en_reparto', 'recibido']);
  });

  it('no deja entregar sin cargar antes', () => {
    const r = leer(new MockReparto(), { codigo_qr: 'AMS-2041-01', accion: 'entregar', receptor: RECEPTOR });
    expect(r.status).toBe(409);
  });

  it('otra persona solo recibe con autorización (PI-51)', () => {
    const m = new MockReparto();
    leer(m, { codigo_qr: 'AMS-2041-01', accion: 'cargar' });
    expect(leer(m, { codigo_qr: 'AMS-2041-01', accion: 'entregar', receptor: { ...RECEPTOR, nombre: 'Vecino', es_destinatario: false } }).status).toBe(422);
  });

  it('marca el segundo intento fallido como el último', () => {
    const m = new MockReparto();
    leer(m, { codigo_qr: 'AMS-2041-01', accion: 'cargar' });
    leer(m, { codigo_qr: 'AMS-2041-01', accion: 'no_entregado', resultado: 'ausente' });
    leer(m, { codigo_qr: 'AMS-2041-01', accion: 'devolver_almacen' });
    leer(m, { codigo_qr: 'AMS-2041-01', accion: 'cargar' });
    const segundo = leer(m, { codigo_qr: 'AMS-2041-01', accion: 'no_entregado', resultado: 'rechazado' });
    expect((segundo.body as { intento: number; aviso: string }).intento).toBe(2);
    expect((segundo.body as { aviso: string }).aviso).toContain('último');
    expect(leer(m, { codigo_qr: 'AMS-2041-01', accion: 'no_entregado', resultado: 'ausente' }).status).toBe(409);
  });

  it('recoge una devolución pero no la carga en el almacén', () => {
    const m = new MockReparto();
    expect(leer(m, { codigo_qr: 'AMS-2017-01', accion: 'cargar' }).status).toBe(409);
    expect(leer(m, { codigo_qr: 'AMS-2017-01', accion: 'recoger' }).status).toBe(200);
  });

  describe('prueba de entrega: documento y firma [PROVISIONAL, PI-112]', () => {
    function cargada() {
      const m = new MockReparto();
      leer(m, { codigo_qr: 'AMS-2041-01', accion: 'cargar' });
      return m;
    }
    const entregar = (m: MockReparto, receptor: object, extra: object = {}) =>
      leer(m, { codigo_qr: 'AMS-2041-01', accion: 'entregar', receptor: { ...RECEPTOR, ...receptor }, ...extra });

    it('un DNI con la letra mal o sin documento es 422', () => {
      const m = cargada();
      expect(entregar(m, { documento_numero: '12345678A' }).status).toBe(422);
      expect(entregar(m, { documento_numero: '' }).status).toBe(422);
      expect(entregar(m, { documento_tipo: 'carnet' }).status).toBe(422);
    });

    it('sin firma es 422 y el bulto sigue en reparto', () => {
      const m = cargada();
      const r = entregar(m, { firma: '' });
      expect(r.status).toBe(422);
      expect((r.body as { errors: Record<string, string[]> }).errors['receptor.firma']).toBeTruthy();
      expect(m.pruebas.size).toBe(0);
    });

    it('si no firma, queda como intento fallido sin_firma y pide observaciones (PI-53)', () => {
      const m = cargada();
      expect(leer(m, { codigo_qr: 'AMS-2041-01', accion: 'no_entregado', resultado: 'sin_firma' }).status).toBe(422);
      const r = leer(m, { codigo_qr: 'AMS-2041-01', accion: 'no_entregado', resultado: 'sin_firma', observaciones: 'No quiere firmar' });
      expect(r.status).toBe(200);
      expect((r.body as { estado: string; intento: number }).estado).toBe('problema');
      expect(m.eventos.at(-1)?.observaciones).toBe('No quiere firmar');
    });

    it('una entrega correcta guarda la prueba y solo devuelve el documento enmascarado', () => {
      const m = cargada();
      const r = entregar(m, { documento_numero: '12345678z' });
      expect(r.status).toBe(200);
      expect((r.body as { documento: string }).documento).toBe('DNI ****678Z');
      expect(JSON.stringify(r.body)).not.toContain('12345678');
      const ruta = m.handle('GET', '/reparto/mi-ruta', null, '4', REPARTIDOR)!;
      expect(JSON.stringify(ruta.body)).not.toContain('12345678');
      expect(JSON.stringify(ruta.body)).toContain('****678Z');
      expect(m.pruebas.get('AMS-2041-01')?.firma).toBe(FIRMA);
    });
  });
});
