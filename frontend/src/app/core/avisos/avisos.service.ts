import { DestroyRef, Injectable, computed, effect, inject, signal } from '@angular/core';
import { leerToken, SESION_POR_TOKEN } from '../api/servidor-conectado';
import { AuthService } from '../auth/auth.service';
import { Aviso, AvisosApi, MensajeEvento, ResumenAvisos } from './avisos.api';

/** Consulta de respaldo cuando no hay canal (simulado o navegador sin WebSocket). */
const CONSULTA_MS = 30_000;
const ESPERA_MAX_MS = 30_000;
/** El servidor cierra con este código si la sesión deja de valer. */
const CIERRE_SESION = 4401;
const RECIENTES = 20;

export type ModoAvisos = 'apagado' | 'conectando' | 'en-directo' | 'consulta';

/**
 * Avisos en tiempo real del usuario (RNF-12, RF-88; ADR-0010): la campana y los avisos críticos.
 *
 * Abre un único canal WebSocket con `/api/v1/eventos` mientras haya sesión y el usuario pueda ver sus
 * avisos (`notif.mis_avisos_ver`, módulo notif activo). Por él llegan:
 *   - `notif/resumen` al abrir y cada vez que cambia: el globo de la campana;
 *   - `notif/aviso` por cada aviso nuevo: se añade a la lista, y si es crítico o pide confirmación
 *     se enseña al momento, esté donde esté el usuario.
 * Si el canal se cae, reconecta con espera creciente (1 s, 2 s, 4 s… hasta 30 s) y al volver pide los
 * no leídos para no perder nada. Si el servidor cierra con 4401 (sesión caducada), deja de
 * reconectar y una consulta normal hace que el interceptor lleve al inicio de sesión.
 *
 * Con el módulo simulado no hay WebSocket (el simulado responde dentro del navegador): se consulta
 * `GET /notif/avisos/resumen`, que es el respaldo que da el contrato.
 *
 * Los cambios de estado de la orden de envío llegan como `envios.estado_cambiado` (RF-144, HU-20):
 * [PROVISIONAL · PI-122] hasta que se cierre el esquema de eventos de retorno.
 */
@Injectable({ providedIn: 'root' })
export class AvisosService {
  private readonly api = inject(AvisosApi);
  private readonly auth = inject(AuthService);
  private readonly porToken = inject(SESION_POR_TOKEN);

  readonly modo = signal<ModoAvisos>('apagado');
  readonly resumen = signal<ResumenAvisos | null>(null);
  /** Últimos avisos, del más reciente al más antiguo. */
  readonly recientes = signal<Aviso[]>([]);
  /** Avisos que hay que enseñar ya: críticos o que piden confirmación (RNF-12, RF-55). */
  readonly emergentes = signal<Aviso[]>([]);
  readonly noLeidos = computed(() => this.resumen()?.no_leidos ?? 0);

  private socket: WebSocket | null = null;
  private espera = 1000;
  private reintento: ReturnType<typeof setTimeout> | undefined;
  private consulta: ReturnType<typeof setInterval> | undefined;
  private huboCorte = false;
  /** Usuario para el que está abierto el canal; si cambia, se cierra y se abre otro. */
  private usuario: string | null = null;

  constructor() {
    effect(() => {
      const u = this.auth.user();
      const puede = !!u && !u.mustChangePassword && this.auth.hasPermission('notif.mis_avisos_ver') && this.auth.isModuleActive('notif');
      const id = puede && u ? u.id : null;
      if (id === this.usuario) return;
      this.parar();
      this.usuario = id;
      if (id) this.empezar();
    });
    inject(DestroyRef).onDestroy(() => this.parar());
  }

  /** Carga los últimos avisos (al abrir la campana). */
  cargarRecientes(): void {
    this.api.list({ tam: RECIENTES }).subscribe({ next: (p) => this.recientes.set(p.datos), error: () => undefined });
  }

  marcarLeido(a: Aviso): void {
    if (a.leido_en) return;
    const ahora = new Date().toISOString();
    this.cambiar(a.id, { leido_en: ahora });
    this.restar({ no_leidos: 1, criticos_no_leidos: a.prioridad === 'critica' ? 1 : 0 });
    this.api.leer(a.id).subscribe({ error: () => this.refrescarResumen() });
  }

  marcarTodos(): void {
    const ahora = new Date().toISOString();
    this.recientes.update((l) => l.map((a) => (a.leido_en ? a : { ...a, leido_en: ahora })));
    this.resumen.update((r) => (r ? { ...r, no_leidos: 0, criticos_no_leidos: 0 } : r));
    this.api.leerTodos().subscribe({ error: () => this.refrescarResumen() });
  }

  confirmar(a: Aviso): void {
    const ahora = new Date().toISOString();
    this.cambiar(a.id, { confirmado_en: ahora, leido_en: a.leido_en ?? ahora });
    this.cerrarEmergente(a.id);
    this.api.confirmar(a.id).subscribe({ next: () => this.refrescarResumen(), error: () => this.refrescarResumen() });
  }

  cerrarEmergente(id: string): void {
    this.emergentes.update((l) => l.filter((a) => a.id !== id));
  }

  /** Pantalla a la que lleva un aviso, según el registro al que se refiere; null si no hay. */
  enlace(a: Aviso): string | null {
    const r = a.referencia;
    if (!r) return null;
    if (r.entidad === 'envios_orden') return this.auth.hasPermission('envios.ordenes_ver') ? `/logistica/ordenes/${r.id}` : '/pedidos';
    if (r.entidad === 'pedidos_pedido') return `/pedidos/${r.id}`;
    if (r.entidad.startsWith('almacen_')) return '/almacen';
    return null;
  }

  // ---- Canal ----

  private empezar(): void {
    if (this.auth.isModuleSimulated('notif') || typeof WebSocket === 'undefined') {
      this.modo.set('consulta');
      this.refrescarResumen(true);
      this.consulta = setInterval(() => this.refrescarResumen(true), CONSULTA_MS);
      return;
    }
    this.abrir();
  }

  private abrir(): void {
    this.modo.set('conectando');
    const token = this.porToken ? leerToken() : null;
    let ws: WebSocket;
    try {
      ws = token ? new WebSocket(this.api.urlEventos(), ['amason', `amason.token.${token}`]) : new WebSocket(this.api.urlEventos());
    } catch {
      this.programarReintento();
      return;
    }
    this.socket = ws;
    ws.onopen = () => {
      this.modo.set('en-directo');
      this.espera = 1000;
      // Tras un corte, lo que llegó mientras tanto no se reenvía: se piden los no leídos.
      if (this.huboCorte) this.recuperar();
      this.huboCorte = false;
    };
    ws.onmessage = (ev) => this.recibir(ev.data);
    ws.onclose = (ev) => {
      if (this.socket !== ws) return;
      this.socket = null;
      if (ev.code === CIERRE_SESION) {
        // Sesión caducada: la consulta responde 401 y el interceptor lleva al inicio de sesión.
        this.modo.set('apagado');
        this.refrescarResumen();
        return;
      }
      this.huboCorte = true;
      this.programarReintento();
    };
  }

  private programarReintento(): void {
    this.modo.set('conectando');
    // Mientras tanto, el globo sigue al día con la consulta de respaldo.
    this.refrescarResumen();
    this.reintento = setTimeout(() => this.abrir(), this.espera);
    this.espera = Math.min(this.espera * 2, ESPERA_MAX_MS);
  }

  private recibir(datos: unknown): void {
    let m: MensajeEvento;
    try {
      m = JSON.parse(String(datos)) as MensajeEvento;
    } catch {
      return;
    }
    if (m.modulo !== 'notif') return; // `nucleo/conectado` y lo que no se conozca se ignora.
    if (m.tipo === 'resumen') this.resumen.set(m.datos as ResumenAvisos);
    else if (m.tipo === 'aviso') this.nuevo(m.datos as Aviso);
  }

  private nuevo(a: Aviso): void {
    this.recientes.update((l) => [a, ...l.filter((x) => x.id !== a.id)].slice(0, RECIENTES));
    if ((a.prioridad === 'critica' || a.requiere_confirmacion) && !a.confirmado_en) {
      this.emergentes.update((l) => (l.some((x) => x.id === a.id) ? l : [...l, a]));
    }
  }

  private recuperar(): void {
    this.api.list({ no_leidos: true, tam: RECIENTES }).subscribe({
      next: (p) => [...p.datos].reverse().forEach((a) => this.nuevo(a)),
      error: () => undefined,
    });
  }

  /** Consulta el resumen; en modo consulta, si hay avisos nuevos los trae como si llegaran por el canal. */
  private refrescarResumen(traerNuevos = false): void {
    const antes = this.resumen()?.ultimo_id ?? null;
    this.api.resumen().subscribe({
      next: (r) => {
        this.resumen.set(r);
        if (traerNuevos && r.ultimo_id && r.ultimo_id !== antes) this.recuperar();
      },
      error: () => undefined,
    });
  }

  private parar(): void {
    clearTimeout(this.reintento);
    clearInterval(this.consulta);
    const ws = this.socket;
    this.socket = null;
    if (ws && ws.readyState <= WebSocket.OPEN) ws.close(1000);
    this.espera = 1000;
    this.huboCorte = false;
    this.modo.set('apagado');
    this.resumen.set(null);
    this.recientes.set([]);
    this.emergentes.set([]);
  }

  private cambiar(id: string, cambios: Partial<Aviso>): void {
    this.recientes.update((l) => l.map((a) => (a.id === id ? { ...a, ...cambios } : a)));
  }

  private restar(r: { no_leidos: number; criticos_no_leidos: number }): void {
    this.resumen.update((x) =>
      x ? { ...x, no_leidos: Math.max(0, x.no_leidos - r.no_leidos), criticos_no_leidos: Math.max(0, x.criticos_no_leidos - r.criticos_no_leidos) } : x,
    );
  }
}
