import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { of } from 'rxjs';
import { SESION_POR_TOKEN } from '../api/servidor-conectado';
import { AuthService } from '../auth/auth.service';
import { Aviso, AvisosApi } from './avisos.api';
import { AvisosService } from './avisos.service';

/** WebSocket de mentira: guarda cada conexión para mandarle mensajes y cerrarla desde la prueba. */
class FalsoSocket {
  static abiertos: FalsoSocket[] = [];
  static readonly OPEN = 1;
  readyState = 0;
  onopen: (() => void) | null = null;
  onmessage: ((ev: { data: string }) => void) | null = null;
  onclose: ((ev: { code: number }) => void) | null = null;
  constructor(readonly url: string, readonly protocolos?: string[]) {
    FalsoSocket.abiertos.push(this);
  }
  close(): void {
    this.readyState = 3;
  }
  abrir(): void {
    this.readyState = 1;
    this.onopen?.();
  }
  recibir(modulo: string, tipo: string, datos: unknown): void {
    this.onmessage?.({ data: JSON.stringify({ modulo, tipo, datos, momento: '2026-12-16T10:00:00Z' }) });
  }
}

const aviso = (id: string, extra: Partial<Aviso> = {}): Aviso => ({
  id, evento: 'envios.estado_cambiado', titulo: `Tu pedido PED-${id}: en reparto`, prioridad: 'normal', requiere_confirmacion: false,
  creado_en: '2026-12-16T10:00:00Z', referencia: { entidad: 'envios_orden', id }, ...extra,
});

/** La campana recibe los avisos por el canal /api/v1/eventos (RNF-12, ADR-0010; HU-20 [PROVISIONAL · PI-122]). */
describe('AvisosService', () => {
  const original = globalThis.WebSocket;
  let porToken = false;
  let simulado = false;
  const api = {
    urlEventos: () => 'wss://servidor.test/api/v1/eventos',
    resumen: vi.fn(() => of({ no_leidos: 0, criticos_no_leidos: 0, sin_confirmar: 0, ultimo_id: null })),
    list: vi.fn(() => of({ datos: [aviso('9')], pagina: 1, tam: 20, total: 1 })),
    leer: vi.fn(() => of(undefined)),
    leerTodos: vi.fn(() => of({ marcados: 1 })),
    confirmar: vi.fn(() => of(undefined)),
  };

  function arrancar(): AvisosService {
    TestBed.configureTestingModule({
      providers: [
        { provide: AvisosApi, useValue: api },
        { provide: SESION_POR_TOKEN, useValue: porToken },
        { provide: AuthService, useValue: {
          user: signal({ id: '7', mustChangePassword: false }),
          hasPermission: (p: string) => p === 'notif.mis_avisos_ver',
          isModuleActive: () => true,
          isModuleSimulated: () => simulado,
        } },
      ],
    });
    const s = TestBed.inject(AvisosService);
    TestBed.tick();
    return s;
  }

  beforeEach(() => {
    FalsoSocket.abiertos = [];
    porToken = false;
    simulado = false;
    vi.clearAllMocks();
    globalThis.WebSocket = FalsoSocket as unknown as typeof WebSocket;
  });
  afterEach(() => {
    globalThis.WebSocket = original;
    vi.useRealTimers();
  });

  it('abre el canal con la sesión y pone el globo con el resumen que manda el servidor', () => {
    const s = arrancar();
    expect(FalsoSocket.abiertos.length).toBe(1);
    const ws = FalsoSocket.abiertos[0];
    expect(ws.url).toBe('wss://servidor.test/api/v1/eventos');
    expect(ws.protocolos).toBeUndefined(); // en la web, la cookie
    ws.abrir();
    expect(s.modo()).toBe('en-directo');
    ws.recibir('nucleo', 'conectado', {});
    ws.recibir('notif', 'resumen', { no_leidos: 3, criticos_no_leidos: 1, sin_confirmar: 0, ultimo_id: '9' });
    expect(s.noLeidos()).toBe(3);
  });

  it('en los ejecutables conectados manda el token como subprotocolo', () => {
    porToken = true;
    localStorage.setItem('amason.token', 'abc');
    try {
      arrancar();
      const p = FalsoSocket.abiertos[0].protocolos ?? [];
      expect(p[0]).toBe('amason');
      expect(p[1]?.startsWith('amason.token.')).toBe(true);
    } finally {
      localStorage.removeItem('amason.token');
    }
  });

  it('un aviso nuevo entra en la lista y, si es crítico, se enseña al momento', () => {
    const s = arrancar();
    const ws = FalsoSocket.abiertos[0];
    ws.abrir();
    ws.recibir('notif', 'aviso', aviso('1'));
    ws.recibir('notif', 'aviso', aviso('2', { prioridad: 'critica', requiere_confirmacion: true }));
    ws.recibir('otro', 'cosa', {}); // lo que no conoce, lo ignora
    expect(s.recientes().map((a) => a.id)).toEqual(['2', '1']);
    expect(s.emergentes().map((a) => a.id)).toEqual(['2']);
    s.confirmar(s.emergentes()[0]);
    expect(api.confirmar).toHaveBeenCalledWith('2');
    expect(s.emergentes()).toEqual([]);
  });

  it('si se corta, reconecta con espera creciente y recupera los no leídos', () => {
    vi.useFakeTimers();
    const s = arrancar();
    FalsoSocket.abiertos[0].abrir();
    FalsoSocket.abiertos[0].onclose?.({ code: 1006 });
    expect(s.modo()).toBe('conectando');
    vi.advanceTimersByTime(1000);
    expect(FalsoSocket.abiertos.length).toBe(2);
    FalsoSocket.abiertos[1].onclose?.({ code: 1006 });
    vi.advanceTimersByTime(1000);
    expect(FalsoSocket.abiertos.length).toBe(2); // la segunda espera es de 2 s
    vi.advanceTimersByTime(1000);
    expect(FalsoSocket.abiertos.length).toBe(3);
    FalsoSocket.abiertos[2].abrir();
    expect(api.list).toHaveBeenCalledWith({ no_leidos: true, tam: 20 });
    expect(s.recientes().map((a) => a.id)).toEqual(['9']);
  });

  it('con el cierre 4401 (sesión caducada) no vuelve a intentarlo', () => {
    vi.useFakeTimers();
    const s = arrancar();
    FalsoSocket.abiertos[0].abrir();
    FalsoSocket.abiertos[0].onclose?.({ code: 4401 });
    vi.advanceTimersByTime(60_000);
    expect(FalsoSocket.abiertos.length).toBe(1);
    expect(s.modo()).toBe('apagado');
  });

  it('con el módulo simulado no abre canal: consulta el resumen', () => {
    simulado = true;
    const s = arrancar();
    expect(FalsoSocket.abiertos.length).toBe(0);
    expect(s.modo()).toBe('consulta');
    expect(api.resumen).toHaveBeenCalled();
  });

  it('lleva cada aviso a su pantalla: el cliente, a sus pedidos', () => {
    const s = arrancar();
    expect(s.enlace(aviso('5'))).toBe('/pedidos');
    expect(s.enlace(aviso('5', { referencia: null }))).toBeNull();
  });
});
