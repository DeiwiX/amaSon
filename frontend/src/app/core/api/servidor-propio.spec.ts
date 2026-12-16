import { TestBed } from '@angular/core/testing';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ServidorPropio, leerEstadoPropio } from './servidor-propio';

type Global = {
  __TAURI_INTERNALS__?: { invoke: (orden: string, args?: unknown) => Promise<unknown> };
};

describe('ServidorPropio (ADR-0021)', () => {
  afterEach(() => delete (globalThis as Global).__TAURI_INTERNALS__);

  it('lee el estado nativo y descarta lo inesperado', () => {
    expect(
      leerEstadoPropio({ directorio: 'C:\\amaSon\\backend', incluido: true, en_marcha: true }),
    ).toEqual({
      directorio: 'C:\\amaSon\\backend',
      incluido: true,
      enMarcha: true,
    });
    expect(
      leerEstadoPropio({ directorio: null, incluido: false, en_marcha: false })?.directorio,
    ).toBeNull();
    expect(leerEstadoPropio({})).toBeNull();
    expect(leerEstadoPropio('x')).toBeNull();
  });

  it('fuera de Tauri no hace nada', async () => {
    const s = TestBed.inject(ServidorPropio);
    await s.arrancar();
    await s.cargar();
    expect(s.estado()).toBeNull();
    expect(s.error()).toBeNull();
    expect(await s.marcar('C:\\x')).toContain('escritorio');
  });

  it('arranca el servidor propio y guarda el error si falla', async () => {
    const invoke = vi
      .fn()
      .mockRejectedValueOnce('El servidor no responde.')
      .mockResolvedValueOnce(true);
    (globalThis as Global).__TAURI_INTERNALS__ = { invoke };
    const s = TestBed.inject(ServidorPropio);
    await s.arrancar();
    expect(invoke).toHaveBeenCalledWith('arrancar_servidor_propio');
    expect(s.error()).toBe('El servidor no responde.');
    await s.arrancar();
    expect(s.error()).toBeNull();
  });

  it('en la app sin servidor dentro (Android) no es un error que falte la orden', async () => {
    (globalThis as Global).__TAURI_INTERNALS__ = {
      invoke: vi.fn().mockRejectedValue('Command arrancar_servidor_propio not found'),
    };
    const s = TestBed.inject(ServidorPropio);
    await s.arrancar();
    expect(s.error()).toBeNull();
  });

  it('marca el equipo con la carpeta y vuelve a leer el estado', async () => {
    const invoke = vi.fn(async (orden: string) =>
      orden === 'servidor_propio'
        ? { directorio: 'C:\\amaSon\\backend', incluido: true, en_marcha: true }
        : null,
    );
    (globalThis as Global).__TAURI_INTERNALS__ = { invoke };
    const s = TestBed.inject(ServidorPropio);
    expect(await s.marcar('C:\\amaSon\\backend')).toBeNull();
    expect(invoke).toHaveBeenCalledWith('marcar_servidor', { directorio: 'C:\\amaSon\\backend' });
    expect(s.estado()?.enMarcha).toBe(true);
  });
});
