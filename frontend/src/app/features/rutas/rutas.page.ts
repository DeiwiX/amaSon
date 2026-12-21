import { DatePipe, DecimalPipe } from '@angular/common';
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { forkJoin, of } from 'rxjs';
import { catchError, map } from 'rxjs/operators';
import { toApiError } from '../../core/api/api-error';
import { AuthService } from '../../core/auth/auth.service';
import { BarraSuperior } from '../../shared/barra-superior';
import { Icon } from '../../shared/icon';
import { SideNav } from '../../shared/side-nav';
import { Viewport } from '../../shared/viewport';
import { FlotaApi } from '../flota/flota.api';
import { PackageService } from '../package/package.service';
import { DecisionRuta, Planificacion, RutaDia, RutasApi, hoyLocal } from './rutas.api';
import { ClaveRutas, TEXTOS_RUTAS } from './rutas.textos';

/**
 * «Rutas» (ADR-0023, RN-25): las rutas de reparto de un día. Quien ve rutas (`reparto.rutas_ver`)
 * las consulta con sus paradas; quien las crea (`reparto.rutas_crear`) planifica el día, que es lo
 * que hace que cada repartidor vea la suya en «Mi reparto»; quien las modifica
 * (`reparto.rutas_modificar`) las inicia, las cierra y resuelve los envíos que llegan con las rutas
 * en marcha. La interfaz solo oculta: protege el servidor (RNF-05).
 */
@Component({
  selector: 'app-rutas-page',
  imports: [Icon, SideNav, BarraSuperior, RouterLink, DatePipe, DecimalPipe],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './rutas.page.html',
  styleUrls: ['../../shared/controles.css', '../pedidos/pedidos.css', '../logistica/logistica.css', './rutas.page.css'],
})
export class RutasPage {
  protected readonly viewport = inject(Viewport);
  private readonly auth = inject(AuthService);
  private readonly api = inject(RutasApi);
  private readonly flota = inject(FlotaApi);
  private readonly router = inject(Router);
  private readonly packages = inject(PackageService);

  protected readonly t = (k: ClaveRutas) => TEXTOS_RUTAS[k];
  protected readonly te = (k: string) => TEXTOS_RUTAS[k as ClaveRutas] ?? k;
  protected readonly puedeCrear = this.auth.hasPermission('reparto.rutas_crear');
  protected readonly puedeModificar = this.auth.hasPermission('reparto.rutas_modificar');

  protected readonly hoy = hoyLocal();
  protected readonly fecha = signal(this.hoy);
  protected readonly rutas = signal<RutaDia[] | null>(null);
  protected readonly decisiones = signal<DecisionRuta[]>([]);
  protected readonly plan = signal<Planificacion | null>(null);
  protected readonly abierta = signal<string | null>(null);
  protected readonly loading = signal(true);
  protected readonly ocupado = signal(false);
  protected readonly error = signal<string | null>(null);
  protected readonly aviso = signal<string | null>(null);
  private readonly repartidores = signal<Record<string, string>>({});
  private readonly vehiculos = signal<Record<string, string>>({});

  protected readonly pendientes = computed(() => this.decisiones().filter((d) => d.estado === 'pendiente'));

  constructor() {
    this.cargarNombres();
    this.load();
  }

  protected repartidor(id: string): string {
    return this.repartidores()[id] ?? `#${id}`;
  }

  protected vehiculo(id: string): string {
    return this.vehiculos()[id] ?? `#${id}`;
  }

  protected hechas(r: RutaDia): number {
    return r.paradas.filter((p) => p.estado !== 'pendiente').length;
  }

  protected paradas(r: RutaDia) {
    return [...r.paradas].sort((a, b) => a.orden - b.orden);
  }

  protected cambiarFecha(v: string): void {
    if (!v) return;
    this.fecha.set(v);
    this.plan.set(null);
    this.load();
  }

  protected alternar(id: string): void {
    this.abierta.update((a) => (a === id ? null : id));
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(null);
    forkJoin({
      rutas: this.api.rutas(this.fecha()),
      decisiones: this.api.decisiones().pipe(catchError(() => of([] as DecisionRuta[]))),
    }).subscribe({
      next: ({ rutas, decisiones }) => {
        this.rutas.set(rutas);
        this.decisiones.set(decisiones);
        this.loading.set(false);
      },
      error: (e) => {
        this.error.set(toApiError(e).title);
        this.loading.set(false);
      },
    });
  }

  protected planificar(): void {
    this.ocupar();
    this.api.planificar(this.fecha()).subscribe({
      next: (p) => {
        this.plan.set(p);
        this.ocupado.set(false);
        this.load();
      },
      error: (e) => this.fallo(e),
    });
  }

  protected cambiar(r: RutaDia, accion: 'iniciar' | 'cerrar'): void {
    this.ocupar();
    this.api.cambiar(r.id, accion).subscribe({
      next: (nueva) => {
        this.rutas.update((rs) => (rs ?? []).map((x) => (x.id === nueva.id ? nueva : x)));
        this.ocupado.set(false);
        this.aviso.set(this.t('rutas.cambiado'));
      },
      error: (e) => this.fallo(e),
    });
  }

  protected resolver(d: DecisionRuta, accion: 'aceptar' | 'posponer'): void {
    this.ocupar();
    this.api.resolver(d.id, accion).subscribe({
      next: () => {
        this.ocupado.set(false);
        this.aviso.set(this.t('rutas.resuelta'));
        this.load();
      },
      error: (e) => this.fallo(e),
    });
  }

  private ocupar(): void {
    this.ocupado.set(true);
    this.error.set(null);
    this.aviso.set(null);
  }

  private fallo(e: unknown): void {
    const err = toApiError(e);
    this.error.set(err.detail ? `${err.title}: ${err.detail}` : err.title);
    this.ocupado.set(false);
  }

  /** Nombres del repartidor y la matrícula, si la cuenta puede verlos en Flota; si no, el id. */
  private cargarNombres(): void {
    this.flota.repartidores().pipe(
      map((rs) => Object.fromEntries(rs.map((r) => [r.empleado_id, r.nombre]))),
      catchError(() => of({})),
    ).subscribe((m) => this.repartidores.set(m));
    this.flota.vehiculos({ tam: 200 }).pipe(
      map((p) => Object.fromEntries(p.datos.map((v) => [v.id, v.matricula]))),
      catchError(() => of({})),
    ).subscribe((m) => this.vehiculos.set(m));
  }

  protected logout(): void {
    this.auth.logout().subscribe(() => {
      this.packages.clear();
      this.router.navigate(['/paquete']);
    });
  }
}
