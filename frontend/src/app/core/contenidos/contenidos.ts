import { HttpClient } from '@angular/common/http';
import { Injectable, inject, signal } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { API_CONFIG, apiUrl } from '../api/api-config';

type Textos = Record<string, string>;

interface FalloContenidos {
  pantalla: string;
  claves: string[];
  motivo: 'falta';
}

const CLAVE_CACHE = 'amason.contenidos';
const DEMORA_FALLOS_MS = 3_000;
const MAX_CLAVES_POR_AVISO = 50;
const textosServidor = signal<Textos>({});
const clavesAvisadas = new Set<string>();
const fallosPendientes = new Map<string, string[]>();
let temporizador: ReturnType<typeof setTimeout> | undefined;
let enviarFallo: ((fallo: FalloContenidos) => void) | undefined;

/** Lee el texto vigente sin cambiar las claves ni los tipos del respaldo. */
export function conContenidos<T extends Textos>(respaldo: T): T {
  return new Proxy(respaldo, {
    get(objeto, clave, receptor) {
      if (typeof clave === 'string' && clave.includes('.')) {
        const textos = textosServidor();
        if (Object.hasOwn(textos, clave)) return textos[clave];
        anotarFallo(clave);
      }
      return Reflect.get(objeto, clave, receptor);
    },
  });
}

function anotarFallo(clave: string): void {
  if (!enviarFallo || clavesAvisadas.has(clave)) return;
  clavesAvisadas.add(clave);

  const pantalla = clave.slice(0, clave.lastIndexOf('.'));
  const claves = fallosPendientes.get(pantalla) ?? [];
  claves.push(clave);
  fallosPendientes.set(pantalla, claves);
  temporizador ??= setTimeout(enviarFallos, DEMORA_FALLOS_MS);
}

function enviarFallos(): void {
  temporizador = undefined;
  for (const [pantalla, claves] of fallosPendientes) {
    for (let i = 0; i < claves.length; i += MAX_CLAVES_POR_AVISO) {
      enviarFallo?.({ pantalla, claves: claves.slice(i, i + MAX_CLAVES_POR_AVISO), motivo: 'falta' });
    }
  }
  fallosPendientes.clear();
}

/** Aísla las pruebas que comparten los proxies de los módulos. */
export function reiniciarContenidos(): void {
  textosServidor.set({});
  enviarFallo = undefined;
  clavesAvisadas.clear();
  fallosPendientes.clear();
  clearTimeout(temporizador);
  temporizador = undefined;
}

@Injectable({ providedIn: 'root' })
export class ContenidosService {
  private readonly http = inject(HttpClient);
  private readonly config = inject(API_CONFIG);
  private carga: Promise<void> | undefined;

  cargar(): Promise<void> {
    return this.carga ??= this.cargarDelServidor();
  }

  private async cargarDelServidor(): Promise<void> {
    try {
      const cache = localStorage.getItem(CLAVE_CACHE);
      const textos = cache === null ? undefined : leerTextos(JSON.parse(cache));
      if (textos) textosServidor.set(textos);
    } catch {
      // El almacenamiento puede estar bloqueado o contener una respuesta ilegible.
    }

    const url = apiUrl(this.config, '/contenidos');
    let respuesta: unknown;
    try {
      respuesta = await firstValueFrom(this.http.get<unknown>(url));
    } catch {
      return;
    }
    const textos = leerTextos(respuesta);
    if (!textos) return;

    enviarFallo = (fallo) => {
      this.http.post<void>(`${url}/fallos`, fallo).subscribe({
        error: () => undefined,
      });
    };
    textosServidor.set(textos);
    try {
      localStorage.setItem(CLAVE_CACHE, JSON.stringify(respuesta));
    } catch {
      // Los textos vigentes ya están disponibles en memoria.
    }
  }
}

function leerTextos(respuesta: unknown): Textos | undefined {
  if (!respuesta || typeof respuesta !== 'object' || !('textos' in respuesta)) return undefined;
  const { textos } = respuesta;
  if (!textos || typeof textos !== 'object' || Array.isArray(textos)) return undefined;
  if (!Object.values(textos).every((valor) => typeof valor === 'string')) return undefined;
  return textos as Textos;
}
