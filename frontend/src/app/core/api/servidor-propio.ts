import { Injectable, signal } from '@angular/core';
import { invocarTauri } from './actualizacion';

/**
 * Servidor dentro de la app de escritorio conectada (ADR-0021) [PROVISIONAL · PI-72].
 *
 * El instalador de escritorio lleva el servidor de amaSón. En el equipo marcado como servidor
 * (uno solo en la red local), la app lo arranca al abrirse, antes de buscarlo, y espera a que
 * responda; en los demás no hace nada. Se marca una vez desde la pantalla «Servidor», con la
 * carpeta que tiene su `.env` y sus `datos/`. Sin scripts ni servicios en la nube (RNF-18).
 *
 * Solo el escritorio conectado lleva estas órdenes (`--features conectado`): en la web y en
 * Android la llamada falla y no se hace nada.
 */

export interface EstadoServidorPropio {
  /** Carpeta del servidor si este equipo es el servidor. */
  directorio: string | null;
  /** true si la app lleva el servidor dentro (solo el escritorio conectado). */
  incluido: boolean;
  enMarcha: boolean;
}

/** Acepta solo la respuesta esperada de `servidor_propio`. */
export function leerEstadoPropio(valor: unknown): EstadoServidorPropio | null {
  if (!valor || typeof valor !== 'object') return null;
  const v = valor as { directorio?: unknown; incluido?: unknown; en_marcha?: unknown };
  if (typeof v.incluido !== 'boolean') return null;
  return {
    directorio: typeof v.directorio === 'string' ? v.directorio : null,
    incluido: v.incluido,
    enMarcha: v.en_marcha === true,
  };
}

@Injectable({ providedIn: 'root' })
export class ServidorPropio {
  /** null fuera del escritorio conectado o hasta que se lee. */
  readonly estado = signal<EstadoServidorPropio | null>(null);
  /** Lo que ha fallado al arrancarlo, para enseñarlo en «Servidor». */
  readonly error = signal<string | null>(null);

  /** Lee si este equipo es el servidor. */
  async cargar(): Promise<void> {
    const invocar = invocarTauri();
    if (!invocar) return;
    try {
      this.estado.set(leerEstadoPropio(await invocar('servidor_propio')));
    } catch {
      this.estado.set(null);
    }
  }

  /** Si este equipo es el servidor, lo arranca y espera a que responda. Nunca falla. */
  async arrancar(): Promise<void> {
    const invocar = invocarTauri();
    if (!invocar) return;
    try {
      await invocar('arrancar_servidor_propio');
      this.error.set(null);
    } catch (e) {
      // Fuera del escritorio conectado la orden no existe: no es un error del servidor.
      const texto = mensaje(e);
      this.error.set(/not found|no encontrad|unknown command/i.test(texto) ? null : texto);
    }
  }

  /** Marca este equipo como servidor (o deja de serlo con null). Devuelve el error, si lo hay. */
  async marcar(directorio: string | null): Promise<string | null> {
    const invocar = invocarTauri();
    if (!invocar) return 'Solo la aplicación de escritorio puede ser el servidor.';
    try {
      await invocar('marcar_servidor', { directorio });
      this.error.set(null);
      return null;
    } catch (e) {
      return mensaje(e);
    } finally {
      await this.cargar();
    }
  }
}

function mensaje(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
}
