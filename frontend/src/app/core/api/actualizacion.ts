import { Injectable, effect, inject, signal } from '@angular/core';
import { ServidorConectado } from './servidor-conectado';

/**
 * Actualización del ejecutable de escritorio conectado (ADR-0019) [PROVISIONAL · PI-72].
 *
 * Como cualquier otro programa: cada vez que se abre, en cuanto encuentra el servidor de la red
 * local, le pregunta si hay una versión más nueva (orden nativa `buscar_actualizacion`). Si la hay,
 * la instala en ese momento, sin preguntar: el actualizador de Tauri la descarga del propio
 * servidor, comprueba la firma, la instala y vuelve a abrir la app ya actualizada. Solo al abrirla:
 * mientras se usa no se vuelve a comprobar. Sin servicios en la nube (RNF-18).
 *
 * Solo el escritorio conectado lleva esas órdenes (`--features conectado`): en la web, en Android
 * y en la demostración la llamada falla y no se hace nada.
 */

export type EstadoActualizacion =
  | { tipo: 'nada' }
  | { tipo: 'disponible'; version: string; actual: string }
  | { tipo: 'instalando'; version: string }
  | { tipo: 'error'; mensaje: string };

interface VersionNueva {
  version: string;
  actual: string;
}

type Invocar = (orden: string, args?: Record<string, unknown>) => Promise<unknown>;

/** La orden nativa de Tauri, o null fuera de Tauri. */
export function invocarTauri(): Invocar | null {
  const tauri = (globalThis as { __TAURI_INTERNALS__?: { invoke?: Invocar } }).__TAURI_INTERNALS__;
  return typeof tauri?.invoke === 'function' ? tauri.invoke.bind(tauri) : null;
}

/** Acepta solo la respuesta esperada de `buscar_actualizacion`. */
export function leerVersionNueva(valor: unknown): VersionNueva | null {
  if (!valor || typeof valor !== 'object') return null;
  const { version, actual } = valor as Partial<VersionNueva>;
  return typeof version === 'string' && typeof actual === 'string' ? { version, actual } : null;
}

@Injectable({ providedIn: 'root' })
export class Actualizacion {
  private readonly servidor = inject(ServidorConectado);
  readonly estado = signal<EstadoActualizacion>({ tipo: 'nada' });
  private comprobada = false;

  constructor() {
    // Una sola vez, al abrir la app: con el primer servidor que se encuentra (al arrancar o, si
    // no se encontró solo, al escribir su dirección en «Servidor»).
    effect(() => {
      const direccion = this.servidor.direccion();
      if (this.comprobada || this.servidor.estado() !== 'conectado' || !direccion) return;
      this.comprobada = true;
      void this.buscar(direccion).then(() => this.instalar());
    });
  }

  async buscar(direccion: string): Promise<void> {
    const invocar = invocarTauri();
    if (!invocar) return;
    try {
      const nueva = leerVersionNueva(
        await invocar('buscar_actualizacion', { servidor: direccion }),
      );
      if (nueva) this.estado.set({ tipo: 'disponible', ...nueva });
    } catch {
      // Sin actualizador (web, Android, demo) o el servidor no publica versiones: se sigue igual.
    }
  }

  async instalar(): Promise<void> {
    const actual = this.estado();
    const direccion = this.servidor.direccion();
    const invocar = invocarTauri();
    if (actual.tipo !== 'disponible' || !direccion || !invocar) return;
    this.estado.set({ tipo: 'instalando', version: actual.version });
    try {
      // Si va bien, la app se cierra y se vuelve a abrir ya actualizada.
      await invocar('instalar_actualizacion', { servidor: direccion });
    } catch (e) {
      this.estado.set({ tipo: 'error', mensaje: typeof e === 'string' ? e : String(e) });
    }
  }

  /** Tras un error al actualizar, se sigue con la versión instalada. */
  descartar(): void {
    this.estado.set({ tipo: 'nada' });
  }
}
