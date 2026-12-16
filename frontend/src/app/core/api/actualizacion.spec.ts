import { TestBed } from '@angular/core/testing';
import { Actualizacion, leerVersionNueva } from './actualizacion';
import { ServidorConectado } from './servidor-conectado';
import { API_CONFIG } from './api-config';

describe('actualización del escritorio conectado (ADR-0019)', () => {
  afterEach(() => {
    delete (globalThis as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  });

  function preparar(invoke: (orden: string, args?: Record<string, unknown>) => Promise<unknown>) {
    (globalThis as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = { invoke };
    TestBed.configureTestingModule({
      providers: [{ provide: API_CONFIG, useValue: { baseUrl: 'http://127.0.0.1:8080/api/v1' } }],
    });
    return TestBed.inject(Actualizacion);
  }

  it('acepta solo la respuesta esperada del actualizador', () => {
    expect(leerVersionNueva({ version: '0.1.600', actual: '0.1.512' })).toEqual({
      version: '0.1.600',
      actual: '0.1.512',
    });
    expect(leerVersionNueva(null)).toBeNull();
    expect(leerVersionNueva({ version: 3 })).toBeNull();
  });

  it('avisa si el servidor ofrece una versión nueva y la instala con la misma dirección', async () => {
    const invoke = vi.fn(async (orden: string) =>
      orden === 'buscar_actualizacion' ? { version: '0.1.600', actual: '0.1.512' } : null,
    );
    const act = preparar(invoke);
    await act.buscar('http://10.91.254.139:8080');
    expect(invoke).toHaveBeenCalledWith('buscar_actualizacion', {
      servidor: 'http://10.91.254.139:8080',
    });
    expect(act.estado()).toEqual({ tipo: 'disponible', version: '0.1.600', actual: '0.1.512' });

    const servidor = TestBed.inject(ServidorConectado);
    servidor.direccion.set('http://10.91.254.139:8080');
    await act.instalar();
    expect(invoke).toHaveBeenLastCalledWith('instalar_actualizacion', {
      servidor: 'http://10.91.254.139:8080',
    });
    expect(act.estado()).toEqual({ tipo: 'instalando', version: '0.1.600' });
  });

  it('no hace nada sin actualizador (web, Android o demostración)', async () => {
    const act = preparar(vi.fn(async () => Promise.reject('orden desconocida')));
    await act.buscar('http://10.91.254.139:8080');
    expect(act.estado()).toEqual({ tipo: 'nada' });
  });

  it('muestra el error si la instalación falla (por ejemplo, firma no válida)', async () => {
    const invoke = vi.fn(async (orden: string) => {
      if (orden === 'buscar_actualizacion') return { version: '0.1.600', actual: '0.1.512' };
      throw 'la firma no es válida';
    });
    const act = preparar(invoke);
    TestBed.inject(ServidorConectado).direccion.set('http://10.91.254.139:8080');
    await act.buscar('http://10.91.254.139:8080');
    await act.instalar();
    expect(act.estado()).toEqual({ tipo: 'error', mensaje: 'la firma no es válida' });
  });

  it('al abrir la app, con el primer servidor encontrado, instala sola la versión nueva y solo una vez', async () => {
    const invoke = vi.fn(async (orden: string) =>
      orden === 'buscar_actualizacion' ? { version: '0.1.600', actual: '0.1.512' } : null,
    );
    const act = preparar(invoke);
    const servidor = TestBed.inject(ServidorConectado);
    servidor.direccion.set('http://10.91.254.139:8080');
    servidor.estado.set('conectado');
    TestBed.tick();
    await vi.waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('instalar_actualizacion', {
        servidor: 'http://10.91.254.139:8080',
      }),
    );
    expect(act.estado()).toEqual({ tipo: 'instalando', version: '0.1.600' });

    // Cambiar de servidor después ya no vuelve a comprobar: solo al abrir.
    servidor.direccion.set('http://10.91.254.20:8080');
    TestBed.tick();
    await Promise.resolve();
    expect(invoke.mock.calls.filter(([o]) => o === 'buscar_actualizacion')).toHaveLength(1);
  });
});
