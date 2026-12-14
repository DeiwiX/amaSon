import { MockBackend } from './mock-backend';
import { MockReparto } from './mock-reparto';

const REPARTIDOR = ['reparto.mis_rutas_ver', 'reparto.mis_entregas_registrar'];
/** PNG ficticio con suficiente longitud para pasar la validación de la firma. */
const FIRMA = 'data:image/png;base64,' + 'A'.repeat(300);

/** Entrega a otra persona con autorización del destinatario (PI-51), en el simulado. */
describe('MockReparto', () => {
  let r: MockReparto;
  beforeEach(() => (r = new MockReparto()));

  const autorizar = (body: Record<string, unknown>) =>
    r.handlePublic('POST', '/seguimiento/pedidos/PED-2038/autorizacion', body, (n) => (n === 'PED-2038' ? 'AMS-2038' : undefined));
  const entregar = (body: Record<string, unknown>) => r.handle('POST', '/reparto/paradas/p1/entrega', body, REPARTIDOR);
  const vecino = { verificationCode: 'V2038', name: 'Juan Vecino Pérez', relation: 'vecino', docType: 'dni', docNumber: '11111111H', consent: true };
  const porTercero = { result: 'entregado', receiverIsRecipient: false, receiverName: 'Juan Vecino Pérez', docType: 'dni', signature: FIRMA };

  it('sin el permiso del repartidor no da la ruta', () => {
    expect(r.handle('GET', '/reparto/ruta', null, [])?.status).toBe(403);
    expect(r.handle('GET', '/reparto/ruta', null, REPARTIDOR)?.status).toBe(200);
  });

  it('exige el código de verificación y una letra de DNI correcta', () => {
    expect(autorizar({ ...vecino, verificationCode: 'X' })?.status).toBe(422);
    const mal = autorizar({ ...vecino, docNumber: '11111111A' });
    expect((mal?.body as { errors: Record<string, string[]> }).errors['docNumber']).toBeTruthy();
  });

  it('en público solo se ven las iniciales y el final del documento', () => {
    const ok = autorizar(vecino);
    expect(ok?.status).toBe(201);
    expect(r.trackingInfo('AMS-2038').current).toMatchObject({ name: 'Juan V. P.', docMasked: '••••••11H' });
  });

  it('a otra persona solo se le entrega con autorización y ese mismo documento', () => {
    expect((entregar({ ...porTercero, docNumber: '11111111H' })?.body as { errors: object }).errors).toHaveProperty('receiverIsRecipient');
    autorizar(vecino);
    expect((entregar({ ...porTercero, docNumber: '12345678Z' })?.body as { errors: object }).errors).toHaveProperty('docNumber');
    expect(entregar({ ...porTercero, docNumber: '11111111H' })?.status).toBe(201);
    expect(r.outcome('AMS-2038')).toMatchObject({ delivered: true, note: 'Recibido por la persona autorizada' });
    expect(r.trackingInfo('AMS-2038').canAuthorize).toBe(false);
  });

  it('el seguimiento público refleja la entrega', () => {
    const backend = new MockBackend();
    backend.reparto.handle('POST', '/reparto/paradas/p1/entrega',
      { result: 'entregado', receiverName: 'Rocío Ejemplo Vidal', docType: 'dni', docNumber: '12345678Z', signature: FIRMA }, REPARTIDOR);
    const t = backend.handlePublic('GET', '/seguimiento/pedidos/PED-2038')?.body as { status: { code: string }; authorization: { canAuthorize: boolean } };
    expect(t.status.code).toBe('entregado');
    expect(t.authorization.canAuthorize).toBe(false);
  });
});
