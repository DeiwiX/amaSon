import { DatePipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { BarraSuperior } from '../../shared/barra-superior';
import { Viewport } from '../../shared/viewport';
import { PackageService } from '../package/package.service';
import { EnviosApi, EstadoOrden, OrdenFicha, siguientesDe } from './envios.api';
import { PedidoPuntosForm } from './pedido-puntos.form';
import { ClaveLogistica, ESTADO_ORDEN_TEXTOS, ORIGEN_TEXTOS, TEXTOS_LOGISTICA, TIPO_ORDEN_TEXTOS, ORIGEN_DIRECTO_TEXTO } from './logistica.textos';

/**
 * Ficha de una orden de envío (RF-143, RF-144): datos, dónde recoger (vendedor o, en una devolución,
 * comprador; PI-119, PI-120), historial y cambio de estado con nota.
 * Ver exige envios.ordenes_ver; cambiar, envios.ordenes_gestionar (lo vuelve a comprobar el servidor, RNF-05).
 */
@Component({
  selector: 'app-orden-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, PedidoPuntosForm],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './orden.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', './logistica.css'],
  styles: '.botones-pedido { display: flex; gap: 8px; flex-wrap: wrap; }',
})
export class OrdenPage {
  /** /logistica/ordenes/:id (withComponentInputBinding). */
  readonly id = input.required<string>();

  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(EnviosApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveLogistica) => TEXTOS_LOGISTICA[k];
  protected readonly estadoTexto = ESTADO_ORDEN_TEXTOS;
  protected readonly origenTexto = ORIGEN_TEXTOS;
  protected readonly origenDirecto = ORIGEN_DIRECTO_TEXTO;
  protected readonly tipoTexto = TIPO_ORDEN_TEXTOS;
  protected readonly puedeGestionar = this.auth.hasPermission('envios.ordenes_gestionar');

  /** Pedido entre puntos (bloque 2 de la hoja): se modifica y se elimina con los permisos de envíos. */
  protected readonly puedeModificar = this.auth.hasPermission('envios.envios_modificar');
  protected readonly puedeEliminar = this.auth.hasPermission('envios.envios_eliminar');
  protected readonly editandoPedido = signal(false);
  protected readonly eliminando = signal(false);

  protected readonly orden = signal<OrdenFicha | null>(null);
  protected readonly error = signal<string | null>(null);
  protected readonly guardando = signal(false);
  protected readonly guardado = signal(false);
  protected readonly preparando = signal(false);
  protected readonly preparadaOk = signal(false);
  protected readonly nuevo = signal<EstadoOrden | ''>('');
  protected readonly nota = signal('');
  /** La nota es obligatoria al pasar a «incidencia». */
  protected readonly faltaNota = computed(() => this.nuevo() === 'incidencia' && !this.nota().trim());
  protected readonly esPedidoEntrePuntos = computed(() => {
    const o = this.orden();
    return !!o && o.tipo === 'directo' && !!o.punto_origen_id && !!o.punto_destino_id && ['recibida', 'en_preparacion', 'recogida_pendiente'].includes(o.estado);
  });
  protected readonly historial = computed(() => [...(this.orden()?.eventos ?? [])].reverse());
  protected readonly siguientes = computed(() => {
    const o = this.orden();
    // Los da el servidor según el recorrido de la orden; si faltan, la misma regla aquí.
    return o ? o.siguientes ?? siguientesDe(o.recorrido ?? 'desde_almacen', o.estado) : [];
  });

  constructor() {
    effect(() => this.load(this.id()));
  }

  private load(id: string): void {
    this.error.set(null);
    this.api.orden(id).subscribe({
      next: (o) => this.orden.set(o),
      error: (e) => this.error.set(toApiError(e).title),
    });
  }

  protected guardar(ev: Event): void {
    ev.preventDefault();
    const o = this.orden();
    const estado = this.nuevo();
    if (!o || !estado || this.faltaNota()) return;
    this.guardando.set(true);
    this.guardado.set(false);
    this.error.set(null);
    this.api.cambiarEstado(o.id, estado, this.nota().trim() || null).subscribe({
      next: (r) => {
        this.orden.set(r);
        this.nuevo.set('');
        this.nota.set('');
        this.guardando.set(false);
        this.guardado.set(true);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.guardando.set(false);
      },
    });
  }

  protected pedidoGuardado(o: OrdenFicha): void {
    this.orden.set(o);
    this.editandoPedido.set(false);
    this.guardado.set(true);
  }

  /** Solo se borra un pedido recién dado de alta; si ya se movió, el servidor responde 409 y se cancela. */
  protected eliminarPedido(): void {
    const o = this.orden();
    if (!o || this.eliminando()) return;
    this.eliminando.set(true);
    this.error.set(null);
    this.api.eliminarPedido(o.id).subscribe({
      next: () => this.router.navigate(['/logistica/ordenes']),
      error: (e) => {
        const err = toApiError(e);
        this.error.set(err.detail || err.title);
        this.eliminando.set(false);
      },
    });
  }

  /** Almacén deja listos los paquetes (RF-51, ADR-0023). */
  protected preparar(): void {
    const o = this.orden();
    if (!o) return;
    this.preparando.set(true);
    this.preparadaOk.set(false);
    this.guardado.set(false);
    this.error.set(null);
    this.api.marcarPreparada(o.id).subscribe({
      next: (r) => {
        this.orden.set(r);
        this.preparando.set(false);
        this.preparadaOk.set(true);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.preparando.set(false);
      },
    });
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
