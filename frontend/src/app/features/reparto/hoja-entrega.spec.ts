import { TestBed } from '@angular/core/testing';
import { HojaEntrega, ResultadoHoja } from './hoja-entrega';
import { FichaBulto } from './reparto.models';

const FICHA: FichaBulto = {
  bulto: { codigo_qr: 'AMS-2041-01', envio: 'AMS-2041', estado: 'en_reparto', accion: 'entregar', intentos: 0 },
  parada: { orden: 2, tipo: 'entrega', destinatario: 'Comercio Ejemplo S. L.', direccion: 'Av. de Prueba 45, Málaga', bultos: [] },
  hermanos: [],
};

interface Hoja {
  nombre: { set(v: string): void };
  docNumero: { set(v: string): void };
  firma: { set(v: string | null): void };
  niegaFirmar: { set(v: boolean): void };
  observaciones: { set(v: string): void };
  errores(): Record<string, string>;
  enviar(e: Event): void;
}

/** Hoja de entrega: no deja confirmar sin nombre, documento válido y firma. [PROVISIONAL, PI-112] */
describe('HojaEntrega', () => {
  let h: Hoja;
  let emitido: ResultadoHoja[];

  beforeEach(() => {
    const f = TestBed.createComponent(HojaEntrega);
    f.componentRef.setInput('ficha', FICHA);
    emitido = [];
    f.componentInstance.confirmar.subscribe((r) => emitido.push(r));
    h = f.componentInstance as unknown as Hoja;
  });

  it('sin datos no emite y marca nombre, documento y firma', () => {
    h.enviar(new Event('submit'));
    expect(emitido).toEqual([]);
    expect(Object.keys(h.errores()).sort()).toEqual(['documento', 'firma', 'nombre']);
  });

  it('con nombre, DNI con su letra y firma emite la entrega con el documento normalizado', () => {
    h.nombre.set(' Ana Ejemplo ');
    h.docNumero.set('12345678-z');
    h.firma.set('data:image/png;base64,AAAA');
    h.enviar(new Event('submit'));
    expect(emitido).toHaveLength(1);
    const r = emitido[0];
    expect(r.tipo).toBe('entregar');
    if (r.tipo === 'entregar') {
      expect(r.receptor.nombre).toBe('Ana Ejemplo');
      expect(r.receptor.documento_numero).toBe('12345678Z');
      expect(r.receptor.documento_metodo).toBe('manual');
    }
  });

  it('si no firma, pide observaciones y emite un intento fallido', () => {
    h.nombre.set('Ana Ejemplo');
    h.niegaFirmar.set(true);
    h.enviar(new Event('submit'));
    expect(emitido).toEqual([]);
    h.observaciones.set('No quiere firmar');
    h.enviar(new Event('submit'));
    expect(emitido).toEqual([{ tipo: 'sin_firma', observaciones: 'No quiere firmar' }]);
  });
});
