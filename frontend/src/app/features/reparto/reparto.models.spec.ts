import { BultoRuta, MiRuta, accionesPosibles, fichaDeBulto } from './reparto.models';

const RUTA: MiRuta = {
  id: 'R-1',
  fecha: '2026-12-14',
  vehiculo: '1234-ABC',
  paradas: [
    {
      orden: 1,
      tipo: 'entrega',
      destinatario: 'Ana Pérez',
      direccion: 'Calle Mayor 1',
      bultos: [
        { codigo_qr: 'AMS-2038-01', envio: 'ENV-2038', estado: 'en_reparto', accion: 'entregar', intentos: 0 },
        { codigo_qr: 'AMS-2038-02', envio: 'ENV-2038', estado: 'preparado', accion: 'entregar', intentos: 0 },
      ],
    },
    {
      orden: 2,
      tipo: 'recogida_devolucion',
      destinatario: 'Luis Gómez',
      direccion: 'Avenida Sol 5',
      bultos: [{ codigo_qr: 'AMS-2040-01', envio: 'ENV-2040', estado: 'en_reparto', accion: 'recoger', intentos: 1 }],
    },
  ],
};

describe('fichaDeBulto', () => {
  it('encuentra el bulto con su parada y los otros bultos del envío', () => {
    const f = fichaDeBulto(RUTA, ' ams-2038-01 ')!;
    expect(f.parada.orden).toBe(1);
    expect(f.bulto.envio).toBe('ENV-2038');
    expect(f.hermanos.map((b) => b.codigo_qr)).toEqual(['AMS-2038-02']);
  });

  it('una recogida sin más bultos no tiene hermanos', () => {
    const f = fichaDeBulto(RUTA, 'AMS-2040-01')!;
    expect(f.parada.tipo).toBe('recogida_devolucion');
    expect(f.hermanos).toEqual([]);
  });

  it('devuelve null si el bulto no está en la ruta o no hay ruta', () => {
    expect(fichaDeBulto(RUTA, 'AMS-9999-01')).toBeNull();
    expect(fichaDeBulto(null, 'AMS-2038-01')).toBeNull();
  });
});

describe('accionesPosibles', () => {
  const b = (p: Partial<BultoRuta>): BultoRuta => ({ codigo_qr: 'AMS-1000-01', envio: 'AMS-1000', estado: 'preparado', accion: 'entregar', intentos: 0, ...p });

  it('una entrega sin cargar solo se puede cargar (no entregar)', () => {
    expect(accionesPosibles(b({ estado: 'preparado' }))).toEqual(['cargar']);
  });

  it('una entrega cargada se entrega, se marca como no entregada o vuelve al almacén', () => {
    expect(accionesPosibles(b({ estado: 'en_reparto' }))).toEqual(['entregar', 'no_entregado', 'devolver_almacen']);
  });

  it('tras dos intentos fallidos solo queda volver al almacén (PI-50)', () => {
    expect(accionesPosibles(b({ estado: 'problema', intentos: 2 }))).toEqual(['devolver_almacen']);
  });

  it('una devolución se recoge y después vuelve al almacén', () => {
    expect(accionesPosibles(b({ accion: 'recoger', estado: 'registrado' }))[0]).toBe('recoger');
    expect(accionesPosibles(b({ accion: 'recoger', estado: 'en_reparto' }))).toEqual(['devolver_almacen']);
  });

  it('un bulto entregado no tiene nada más que hacer', () => {
    expect(accionesPosibles(b({ estado: 'recibido' }))).toEqual([]);
  });
});
